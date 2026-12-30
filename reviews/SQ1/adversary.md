Commit: 6bc26f545ffdccef4df25d98666e63936c7c9c69
Verdict: fail

# Test-adversary review, slice SQ1, round 1

Base f85d753bdbe1e6351c2c1a0ee06205895ab8bb55. Each attempt was made in a
scratch worktree with its own `CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-sqlite --no-fail-fast` (212 tests; all pass on
the commit as reviewed). Paths in the diffs are under
`crates/gotoes-sqlite/src/`.

Nine wrong implementations of class (a) or (b) passed. One class (c)
variant passed. Eight attempts were caught.

## Wrong implementations that passed

### 1. A refused open's detail keeps the store's `sqlite: ` prefix (class a)

```diff
--- a/open.rs
+++ b/open.rs
 fn failed(error: Error) -> OpenError {
-    let detail = match error {
-        Error::Storage { detail } => detail,
-        other => other.to_string(),
-    };
-    OpenError::Storage { detail }
+    open_storage(error)
 }
```

Caught by: none. The text of an open refused while the tables are created
or checked becomes `sqlite: open: sqlite: no such column: data`, and the
same holds for a disk-full or I/O failure there. `MAPPING.md` says
`detail` is SQLite's message. The test
`open::tests::given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused`
checks only `detail.contains(missing)`. An author could easily write this
helper; applications show or log the text.
Test needed: assert the exact `detail` (or the text) of one refusal that
passes through `failed`, e.g. `detail == "no such column: data"`, or
`!detail.starts_with("sqlite: ")`.

### 2. The open's column check leaves out a column (class b)

```diff
--- a/sql.rs
+++ b/sql.rs
-const EVENT_COLUMNS: &str = "SELECT seq, owner, namespace, aggregate_type, aggregate_id, id, \
+const EVENT_COLUMNS: &str = "SELECT seq, namespace, aggregate_type, aggregate_id, id, \
      schema_type, has_expiry, metadata, data FROM events LIMIT 0";
```

Caught by: none. A database whose `events` table lacks `owner` is taken at
`open`, and its first append then fails with `Error::Storage`. The column
test removes only `has_expiry` and `data`, so any other column can be left
out of the list. The input (a same-named table without one of the columns)
is outside ordinary use.
Test needed: the same test, looping over every column of `events` (and
`last_seq` and `seed` of `sequence_counter`), each removed in turn.

### 3. `QueryStart::window` does not retry an unresolved query (class a)

```diff
--- a/stream/start.rs
+++ b/stream/start.rs
     async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
-        self.resolve();
         self.started().map(|started| started.window)
     }
```

Caught by: none. After a failed read, `window()` returns the old
`Error::Storage` every time, after the database has recovered, until
something polls the stream or calls `start_after`. `MAPPING.md` says
"each poll or `QueryStart` call tries to resolve it again". Only
`start_after` is tested on an unresolved stream
(`storage_tests::given_an_unreadable_row_when_a_query_is_resolved_then_its_start_is_reported_after_mending`).
Test needed: on an unresolved `LatestN` query, mend the row, and assert
that `window()`, called first, returns the window.

### 4. `QueryStart::start_time` does not retry an unresolved query (class a)

```diff
--- a/stream/start.rs
+++ b/stream/start.rs
     async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
-        self.resolve();
         self.started().map(|started| started.time)
     }
```

Caught by: none. As 3.
Test needed: on an unresolved `Time` (or `Interval`) query, mend the row,
and assert that `start_time()`, called first, returns the time.

### 5. A live query whose reads fail when it is made is refused for good (class a)

```diff
--- a/query.rs
+++ b/query.rs
         match opened {
             Ok(stream) => stream,
-            Err(failure @ Error::Storage { .. }) => {
+            Err(failure @ Error::Storage { .. })
+                if matches!(options.delivery, Delivery::Historical(_)) =>
+            {
                 QueryStream::unresolved(self.clone(), filters, options, failure)
             }
```

Caught by: none. The guard is how I wrote it with fewest lines. An author
is more likely to write the same mistake by keeping the unresolved state
in the historical arm and ending the live arm with
`.unwrap_or_else(QueryStream::refused)`. A live stream opened while a read
fails then yields the same `Error::Storage` on every poll, never retries,
and never delivers an event. A consumer reading through `ErrorBackoff`
spins on it. Every unresolved-query test is historical.
Test needed: on a started store, spoil a row, open a live `LatestN` query,
assert `Error::Storage` on a poll, mend the row, and assert that the next
poll delivers the event.

### 6. The snapshot drops rows it cannot read (class b)

```diff
--- a/traits.rs
+++ b/traits.rs
                 .filter(|event| {
                     event
                         .as_ref()
-                        .map_or(true, |event| selection.accepts(&event.metadata, now))
+                        .map_or(false, |event| selection.accepts(&event.metadata, now))
                 })
```

Caught by: none. The commoner way to write this mistake is
`.filter_map(Result::ok)`. `append_event_from_snapshot` then gives the
builder a snapshot with the unreadable event missing and appends what it
builds, where the row says it returns `SnapshotError::Store(Error::Storage)`
before `build` is called. Unreadable rows (corruption, a row written
outside the store, an I/O error part way through the rows) are outside
ordinary use, so (b).
Test needed: spoil a row that the snapshot's filters accept, call
`append_event_from_snapshot`, and assert `SnapshotError::Store` with
`Error::Storage`, the builder not called, and nothing appended.

### 7. The erasure of expired events skips rows it cannot read (class b)

```diff
--- a/erasure.rs
+++ b/erasure.rs
             .filter_map(|event| match event {
                 Ok(event) => erasable(&event, before).then_some(Ok(event.metadata.seq)),
-                Err(error) => Some(Err(error)),
+                Err(_) => None::<Result<Seq, Error>>,
             })
```

Caught by: none. A run that meets an unreadable expiring row erases the
others and reports success, where the row says a failed run is rolled
back (and slice SQ3 will report it through health). The input is an
unreadable row, so (b).
Test needed: three expired events, the metadata of the second spoiled;
assert that `erase_expired_at` returns `Error::Storage` and all three rows
are still stored.

### 8. An append without a transaction (class a)

```diff
--- a/append.rs
+++ b/append.rs
-        let mut connection = shared.database();
-        let transaction = connection
-            .transaction_with_behavior(TransactionBehavior::Immediate)
-            .map_err(storage)?;
+        let connection = shared.database();
+        let transaction: &Connection = &connection;
 ...
-        sql::insert(&transaction, &accepted)?;
-        transaction.commit().map_err(storage)?;
+        sql::insert(transaction, &accepted)?;
```

(plus the unused imports removed). Caught by: none. Every refusal comes
before the first insert, so no test makes an insert fail part way through
a batch. With this variant, an insert that fails at the batch's second
event (disk full, I/O error) leaves the first row stored and the counter
not moved. The batch is then partly stored, and every later append fails
with `UNIQUE constraint failed: events.seq` because the counter gives
that sequence again. The store stops taking appends. Forgetting the
transaction is an easy mistake. I checked that the test below fails on
this variant (`left: ["quote-1"], right: []`) and passes on the commit:

```rust
#[test]
fn given_an_insert_refused_mid_batch_then_nothing_is_stored() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .database()
        .execute_batch(
            "CREATE TRIGGER held BEFORE INSERT ON events WHEN new.id = 'quote-2' \
             BEGIN SELECT RAISE(ABORT, 'held'); END",
        )
        .expect("a trigger");
    let added = store.add_batch_now([quote("quote-1", "acme"), quote("quote-2", "swift")]);
    assert!(added.as_ref().is_err_and(is_storage), "{added:?}");
    assert_eq!(stored_ids(&store), Vec::<String>::new());
    store.database().execute_batch("DROP TRIGGER held").expect("dropped");
    assert_eq!(store.add_event_now(quote("quote-3", "rapid")), Ok(seq(1)));
}
```

Test needed: that one, in `storage_tests.rs`.

### 9. "No counter" read as "no counter table" (class b)

```diff
--- a/open.rs
+++ b/open.rs
+    let had_counter: bool = transaction
+        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'sequence_counter')", [], |row| row.get(0))
+        .map_err(open_storage)?;
     sql::create_tables(&transaction).map_err(failed)?;
     match sql::counter(&transaction).map_err(failed)? {
         Some(counter) => check_seed(seed, counter.seed)?,
-        None if sql::holds_events(&transaction).map_err(failed)? => {
+        None if !had_counter && sql::holds_events(&transaction).map_err(failed)? => {
```

Caught by: none. This reads the rule "events and no counter" as a missing
table, which an author could do without intent. A database whose counter
table is there but whose row is gone, with events stored, is then given a
new counter at 0 (or the seed), and every append fails on a sequence
that is already stored. The only test drops the whole table. The input is
outside ordinary use, so (b).
Test needed: the same test as
`open::tests::given_events_and_no_counter_when_opened_then_it_is_refused_and_nothing_is_changed`,
with `DELETE FROM sequence_counter` in place of `DROP TABLE`, asserting the
refusal and that no counter row was written.

## Class (c) variants that passed

### 10. A live stream's limit counts storage errors (class c)

```diff
--- a/live.rs
+++ b/live.rs
         self.poll_event(context).map(|item| {
-            if item.is_ok() {
+            if !matches!(item, Err(Error::StreamClosed)) {
                 self.remaining = self.remaining.map(|remaining| remaining.saturating_sub(1));
             }
```

Caught by: none. A live stream with a limit that meets a failed read
counts the error as one of its events and ends early, without the last
event. The plain mistake, counting every item, is caught by
`limit_tests::given_a_live_read_with_a_limit_when_closed_then_every_poll_is_closed`.
This form leaves out `StreamClosed` by name to pass that test, so I class
it (c).
Test that would refuse it: a live read with `limit` 2, the second row
spoiled: assert `Ok`, `Err(Storage)`, mend the row, assert `Ok` with the
second event, then `None`.

## Attempts that were caught

| Attempt | Caught by |
|---|---|
| `selected` (historical read) skips unreadable rows (`map_or(false, ..)` in `query.rs`) | `storage_tests::given_an_unreadable_row_when_read_historically_then_storage_until_it_is_mended` |
| `BY_KEY` ignores the namespace | `append::idempotency_tests::given_a_key_with_another_owner_namespace_aggregate_or_id_when_appended_then_it_is_a_new_event` |
| `has_expiry` always stored as false | 7 tests, among them `erasure::expired_tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go` and `lifecycle::tests::given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` |
| `highest` from `MAX(seq)`, falling back to the seed, in place of the counter | 13 tests, among them `sequences::given_the_newest_event_erased_when_the_file_is_opened_again_then_its_sequence_is_not_given_again` and `open::tests::given_a_file_when_opened_again_then_its_events_are_kept_and_sequences_go_on` |
| counter moved to the batch's first sequence, not its last | `append::seq_ref_tests::given_a_stored_referencing_event_when_retried_with_another_target_then_it_conflicts_at_its_sequence`, `public_api`, `contracts` (behind consumer) |
| live limit decremented for every item | `limit_tests::given_a_live_read_with_a_limit_when_closed_then_every_poll_is_closed` |

I also read the following without running a variant, because the tests
named cover them. Seed mismatch, both directions and none:
`open::tests::given_a_seeded_file_when_opened_again_then_the_seed_is_checked_not_applied`
and `..._created_without_a_seed_...`. The seed lost by `clock`:
`given_options_then_new_and_default_are_the_same_and_the_clock_is_the_stores`.
The open without a transaction: the no-counter test checks that no table
was created. Retrying only on `QueryStart` and not on a poll, or only
once: `given_an_unreadable_row_when_read_historically_...` polls twice
before mending. The live read skipping a failed row:
`given_a_live_read_when_its_next_row_is_unreadable_...`. The erasure run
without a transaction:
`given_a_delete_refused_when_expired_events_are_erased_...`. The
`StartError`, `OpenError` and `Error::Storage` texts are each asserted.

One variant I left out because it changes nothing: `has_expiry` set from
`erasure.is_some()`. The append sets an erasure only when it has an
expiry, so the column is the same.

## Note

In one run (variant `BY_KEY`), with other reviewers building on the host,
`live::tests::given_eight_readers_at_different_speeds_then_each_sees_every_event_once_in_order`
reached nextest's 10 s timeout. It passed in every other run. I note it
only as a timing observation under load.
