Commit: 602ce2877f548b7b06669def4821a78887a19eb5
Verdict: capped

# Test-adversary review, slice SQ1, round 3 (confirm pass)

Round 2 reviewed b8aeba4693cfc941c7efbabfc7376221d326e7cd (verdict
`capped`); its report, and round 1's, are kept below. This pass reviews
602ce2877f548b7b06669def4821a78887a19eb5 and is kept to the changes since
b8aeba4: the tests for R2-1, R2-2 and R2-3, and the new arm of
`sql::counter` that refuses a counter whose highest sequence is below its
seed. Each attempt was made in a scratch worktree with its own
`CARGO_TARGET_DIR` and run with `cargo nextest run -p gotoes-sqlite
--no-fail-fast` (227 tests; all pass on the commit as reviewed). Paths in
the diffs are under `crates/gotoes-sqlite/src/`.

R2-1, R2-2 and R2-3 are each refused. Of the new attempts, one class (b)
variant passed: the change to
`open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused`
now creates every file with `seeded_after(seq(5))`, so no test opens a
file created without a seed whose counter is below 0, which the test at
b8aeba4 did. The adversary rounds are capped at two, so the verdict is
`capped`. The entry for `TIDY.md` is at the end of this file, after the
earlier rounds.

## Round-2 variants applied again

| Round-2 variant | Refused by |
|---|---|
| R2-1. busy timeout turned off after the open's transaction | `open::tests::lock_tests::given_another_connection_holding_the_write_lock_when_opened_then_storage_at_once` (the open waited about 5 s) |
| R2-2. counter checks applied only when a seed is asked for (written as the checks moved into `check_seed` after its early return) | `open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` (the cases opened without a seed) |
| R2-3. (c) busy timeout of 500 ms in place of 0 | `open::tests::lock_tests::given_an_opened_store_then_its_connection_does_not_wait_for_a_lock` |

## Wrong implementations that passed

### R3-1. A counter below 0 refused only when the counter has a seed (class b)

```diff
--- a/sql.rs
+++ b/sql.rs
@@ pub(crate) fn counter(connection: &Connection) -> Result<Option<Counter>, Error>
     match counter {
-        Some(Counter { last, .. }) if last < 0 => Err(storage(format!(
-            "the sequence counter holds {last}, below 0"
-        ))),
-        Some(Counter {
-            seed: Some(seed), ..
-        }) if seed < 1 => Err(storage(format!(
-            "the sequence counter's seed is {seed}, below 1"
-        ))),
-        Some(Counter {
-            last,
-            seed: Some(seed),
-        }) if seed > last => Err(storage(format!(
-            "the sequence counter holds {last}, below its seed {seed}"
-        ))),
+        Some(Counter {
+            last,
+            seed: Some(seed),
+        }) => {
+            if last < 0 {
+                Err(storage(format!("the sequence counter holds {last}, below 0")))
+            } else if seed < 1 {
+                Err(storage(format!("the sequence counter's seed is {seed}, below 1")))
+            } else if seed > last {
+                Err(storage(format!(
+                    "the sequence counter holds {last}, below its seed {seed}"
+                )))
+            } else {
+                Ok(counter)
+            }
+        }
         counter => Ok(counter),
     }
```

Caught by: none. The one-line form, `Some(Counter { last, seed: Some(_) })
if last < 0` in the first arm, passes too. Gathering the checks that read
the seed into one arm for a seeded counter is an easy refactor once the
third check is added, and it drops the check of `last` for a counter
created without a seed. A file created without a seed whose `last_seq` is
-1 is then taken at open; `highest` reads -1 as "nothing given", and the
next append is given sequence 1 again (cold-review finding 6, the case the
`last < 0` check exists for). At b8aeba4 the case table created each file
with `SqliteStore::open`, so this case was tested; 602ce28 creates each
with `seeded_after(seq(5))` so that the new below-seed case can be
expressed, and every case now has a seed in the counter. The input is a
counter changed by hand, so (b), as R2-2 was. I checked that the test
below fails on this variant (`left: None`) and passes on the commit:

```rust
#[test]
fn given_a_file_created_without_a_seed_and_its_counter_below_0_when_opened_then_it_is_refused() {
    let path = TempPath::new("counter-unseeded");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch("UPDATE sequence_counter SET last_seq = -1")
        .expect("changed");

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the sequence counter holds -1, below 0".to_owned()
        })
    );
}
```

Test needed: that one in `open/tests.rs`, or the `last_seq = -1` case of
the existing table run also on a file created without a seed.

## Attempts that passed and are not faults against the rows

### R3-2. The below-seed check made at open only, not on every read of the counter

```diff
--- a/sql.rs
+++ b/sql.rs
-        Some(Counter {
-            last,
-            seed: Some(seed),
-        }) if seed > last => Err(storage(format!(
-            "the sequence counter holds {last}, below its seed {seed}"
-        ))),
--- a/open.rs
+++ b/open.rs
     match sql::counter(&transaction).map_err(failed)? {
+        Some(sql::Counter { last, seed: Some(stored) }) if stored > last => {
+            return Err(OpenError::Storage { detail: format!("the sequence counter holds {last}, below its seed {stored}") });
+        }
         Some(counter) => check_seed(seed, counter.seed)?,
```

Caught by: none. The open behaves the same; only `sql::highest`, read by
each append, no longer refuses such a counter. A counter can fall below
its seed after the open only if something else writes the file while the
store has it open, which the `SqliteStore` row says the store does not
support, and the rows (and `TIDY.md` "2026-12-30, slice SQ1" item 14)
place the refusal at `open`. I do not count it. The doc comment of
`sql::counter` would then be wrong, which a reader would see.

## Class (c) variants that passed

None in this pass.

## Attempts that were caught

| Attempt | Caught by |
|---|---|
| below-seed arm with `seed >= last` | 9 tests, among them `open::tests::given_a_store_seeded_after_s_then_its_first_event_is_s_plus_1` |
| below-seed arm with `seed > last + 1` | `open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` (`last_seq = 4` against seed 5) |
| below-seed arm placed before the `last < 0` arm | the same test (the -1 case gives the below-seed text) |
| below-seed arm removed | the same test |

---

# Round 2

The round-2 report, as committed at 602ce28. Its entries for `TIDY.md`
are kept at the end of this file, before this pass's entry.

# Test-adversary review, slice SQ1, round 2

Round 1 reviewed 6bc26f545ffdccef4df25d98666e63936c7c9c69 (verdict fail);
its report is kept below. This round reviews
b8aeba4693cfc941c7efbabfc7376221d326e7cd. Each attempt was made in a
scratch worktree with its own `CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-sqlite --no-fail-fast` (225 tests; all pass on
the commit as reviewed). Paths in the diffs are under
`crates/gotoes-sqlite/src/`.

Every round-1 survivor, and the round-1 class (c) variant, is now refused.
Of the new attempts, one class (a) and one class (b) variant passed, and
one class (c) variant passed. This is round two, so the verdict is
`capped`. The entries for `TIDY.md` are at the end of this file, after
the round-1 report.

## Round-1 variants applied again

| Round-1 variant | Refused by |
|---|---|
| 1. `failed` keeps the `sqlite: ` prefix | `open::tests::given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused`, `open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` |
| 2. column check leaves out `owner` (and, run on its own, `id`) | `open::tests::given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused` |
| 3. `window` does not retry | `storage_tests::given_an_unresolved_latest_n_query_when_mended_then_its_window_is_reported_first` |
| 4. `start_time` does not retry | `storage_tests::given_an_unresolved_time_query_when_mended_then_its_start_time_is_reported_first` |
| 5. a live query whose reads fail when made is refused for good | `storage_tests::given_an_unreadable_row_when_a_live_query_is_made_then_storage_until_it_is_mended`, `storage_tests::given_an_unresolved_live_query_when_the_store_is_closed_then_the_stream_is_closed` |
| 6. snapshot drops unreadable rows | `storage_tests::given_an_unreadable_row_when_a_snapshot_is_taken_then_storage_before_the_build` |
| 7. erasure skips unreadable rows | `storage_tests::given_an_unreadable_expiring_row_when_expired_events_are_erased_then_none_are_and_the_run_fails` |
| 8. append without a transaction | `storage_tests::given_an_insert_refused_part_way_through_a_batch_then_nothing_is_stored` |
| 9. "no counter" read as "no counter table" | `open::tests::given_events_and_a_counter_table_without_its_row_when_opened_then_it_is_refused` |
| 10. (c) live limit counts storage errors | `storage_tests::given_a_live_read_with_a_limit_then_a_storage_error_is_not_counted_against_it` |

## Wrong implementations that passed

### R2-1. The busy timeout is turned off after the open's transaction, not before (class a)

```diff
--- a/open.rs
+++ b/open.rs
-        connection
-            .busy_timeout(std::time::Duration::ZERO)
-            .map_err(open_storage)?;
         prepare(&mut connection, self.seed)?;
+        connection
+            .busy_timeout(std::time::Duration::ZERO)
+            .map_err(open_storage)?;
```

Caught by: none. Appends then fail at once, as
`open::tests::given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once`
checks, but the open itself keeps rusqlite's 5 s busy timeout: its
`BEGIN IMMEDIATE` in `prepare` waits up to 5 s for another connection's
write lock, and opens if the lock is released within that time. The
`SqliteStore` row says a statement that meets such a lock fails at once
"(`OpenError::Storage` while opening)". Opening a file that another process
is writing to is ordinary use, and "set the connection up once the store is
prepared" is an easy order to write, so (a). I checked that the test below
fails on this variant (`the open waited 5.015889035s`) and passes on the
commit:

```rust
#[test]
fn given_another_connection_holding_the_write_lock_when_opened_then_storage_at_once() {
    let path = TempPath::new("locked-open");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let started = std::time::Instant::now();

    let opened = SqliteStore::open(&path.0);

    assert!(matches!(opened, Err(OpenError::Storage { .. })), "{opened:?}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "the open waited {:?}",
        started.elapsed()
    );
}
```

Test needed: that one, in `open/tests.rs`.

### R2-2. A counter the store did not write is refused only when a seed is asked for (class b)

```diff
--- a/sql.rs
+++ b/sql.rs
@@ pub(crate) fn counter(connection: &Connection) -> Result<Option<Counter>, Error>
-    match counter {
-        Some(Counter { last, .. }) if last < 0 => Err(storage(format!(
+    Ok(counter)
+}
+
+pub(crate) fn check_counter(counter: Counter) -> Result<(), Error> {
+    match counter {
+        Counter { last, .. } if last < 0 => Err(storage(format!(
             "the sequence counter holds {last}, below 0"
         ))),
-        Some(Counter {
+        Counter {
             seed: Some(seed), ..
-        }) if seed < 1 => Err(storage(format!(
+        } if seed < 1 => Err(storage(format!(
             "the sequence counter's seed is {seed}, below 1"
         ))),
-        counter => Ok(counter),
+        _ => Ok(()),
     }
--- a/open.rs
+++ b/open.rs
-        Some(counter) => check_seed(seed, counter.seed)?,
+        Some(counter) => {
+            if seed.is_some() {
+                sql::check_counter(counter).map_err(failed)?;
+            }
+            check_seed(seed, counter.seed)?;
+        }
```

Caught by: none. The same mistake is written more naturally by moving the
two checks into `check_seed`, after its `let Some(seed) = seed else {
return Ok(()) }`. A file whose `last_seq` is -1, opened without a seed, is
then taken, `highest` reads -1 as "nothing given", and the next append is
given sequence 1 again: the case cold-review finding 6 asked the open to
refuse. `open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused`
opens every case with `seeded_after(seq(5))`, so the path without a seed is
never taken. The input is a counter changed by hand, so (b). I checked that
the test below fails on this variant (`left: None`) and passes on the
commit:

```rust
#[test]
fn given_a_counter_below_0_when_opened_without_a_seed_then_it_is_refused() {
    let path = TempPath::new("counter-no-seed");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch("UPDATE sequence_counter SET last_seq = -1")
        .expect("changed");

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the sequence counter holds -1, below 0".to_owned()
        })
    );
}
```

Test needed: that one, or the existing case table run once with
`SqliteStore::open` and once with `seeded_after`.

## Class (c) variants that passed

### R2-3. A busy timeout below 1 s in place of none (class c)

```diff
--- a/open.rs
+++ b/open.rs
         connection
-            .busy_timeout(std::time::Duration::ZERO)
+            .busy_timeout(std::time::Duration::from_millis(500))
             .map_err(open_storage)?;
```

Caught by: none. The lock test accepts any refusal within 1 s. Writing a
number other than zero beside a comment that says the wait is turned off
takes intent, so (c).
Test that would refuse it: read the setting back and assert it is 0, e.g.
`store.database().pragma_query_value(None, "busy_timeout", |row| row.get::<_, i64>(0))`
equals `Ok(0)`.

## Attempts that were caught

| Attempt | Caught by |
|---|---|
| a closed store refuses a live query with `StreamClosed` (in `live_refusal`) in place of the mapping in `resolve` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold`, `lifecycle::tests::given_an_unstarted_or_a_closed_store_when_a_live_read_is_made_with_each_start_then_every_read_is_refused`, `contracts::given_the_store_lifecycle_contract_then_the_store_keeps_it` |
| `DELETE_AGGREGATE` without `aggregate_type` | `erasure::aggregate_tests::given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go` and one other |
| `OLDEST_AFTER` with `seq >= ?1` | 20 tests, among them `live::tests::given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come` |

Read without a variant, because a test named covers it: the busy-timeout
call removed (`open::tests::given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once`,
which times the append); the counter bounds moved by one (`last < -1`,
`seed < 0` are refused by the -1 and 0 cases of
`given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused`;
`seed <= 1` by `given_a_file_seeded_after_1_when_opened_again_with_that_seed_then_it_is_taken`;
`last <= 0` by every test that opens a new file); the `StreamClosed`
mapping made only on a poll and not on a `QueryStart` call
(`given_an_unresolved_live_query_when_the_store_is_closed_then_the_stream_is_closed`
asserts `start_after` too). Mapping every refusal of the remade query, not
only `StoreClosed`, to `StreamClosed` changes nothing: a query that was
made once can be refused again only because the store has closed.

---

# Round 1

The round-1 report, as committed at 6bc26f5. The entries for `TIDY.md` from round 2 follow it, at the end of this file.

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

## Entries for TIDY.md from round 2 (refused at 602ce28)

- `reviews/SQ1/adversary.md`, R2-1, class (a): the busy timeout turned off
  after the open's transaction leaves the open waiting up to 5 s for
  another connection's write lock. Test that would refuse it:
  `open::tests::given_another_connection_holding_the_write_lock_when_opened_then_storage_at_once`
  (text in R2-1).
- `reviews/SQ1/adversary.md`, R2-2, class (b): a counter below 0 (or a
  seed below 1) refused only when the open asks for a seed. Test that would
  refuse it:
  `open::tests::given_a_counter_below_0_when_opened_without_a_seed_then_it_is_refused`
  (text in R2-2).
- `reviews/SQ1/adversary.md`, R2-3, class (c), listed for the founder: a
  busy timeout below 1 s in place of 0. Test that would refuse it: assert
  `PRAGMA busy_timeout` reads 0 on an opened store.

# Entries for TIDY.md

From round 3 (confirm pass at 602ce2877f548b7b06669def4821a78887a19eb5).

- `reviews/SQ1/adversary.md`, R3-1, class (b): a counter below 0 refused
  only when the counter has a seed, so a file created without a seed whose
  counter is -1 is taken and gives sequence 1 again. Test that would refuse
  it:
  `open::tests::given_a_file_created_without_a_seed_and_its_counter_below_0_when_opened_then_it_is_refused`
  (text in R3-1), or the `last_seq = -1` case of
  `given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused`
  run also on a file created without a seed.
