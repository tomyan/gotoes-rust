Commit: 35867c732d658dcdebdb04f1844e34513c56621b
Verdict: fail

# Slice SQ3, test adversary, round 1

Base f07c0e339003938c29fbf78a42afe34efa77addd. Each variant was applied
alone in a scratch worktree with its own `CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-sqlite -p gotoes-durableobject` (402 tests,
all passing on the commit as reviewed).

The findings already known (a refused open leaves the file in WAL mode;
no test of a measured age of zero with a problem over an hour long, of
both ages exactly one hour, or of a failed run finding nothing due) are
not repeated here.

## Surviving wrong implementations

### 1. The age measured is the newest due event's, not the oldest's (class a)

```diff
--- a/crates/gotoes-sqlite/src/health.rs
+++ b/crates/gotoes-sqlite/src/health.rs
@@ -35,7 +35,7 @@ const OLDEST_DUE: &str = concat!(
     "SELECT expires_seconds, expires_nanos FROM ",
     table!(events),
     " WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2)
-     ORDER BY expires_seconds, expires_nanos LIMIT 1"
+     ORDER BY expires_seconds DESC, expires_nanos DESC LIMIT 1"
 );
```

All 402 tests pass. Every test that measures the age has exactly one event
due: in `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`,
`quote-2` expires 30 minutes after `quote-1` and is not yet due when the
age is measured. An author who writes `DESC` by mistake, or `max` where Go
has `min(erasure_expires_at)`, gets the same result. With a quote due for
two hours and another due for 30 minutes, the store then measures 30
minutes, and `erasure_overdue` is never set while the erasure keeps
failing. An application with more than one expiring quote meets this.

Test needed: measure the age with two events due at different times (for
example, measure at `clock.now() + MARGIN + Duration::from_mins(40)` in
the existing test, where `quote-2` has been due 10 minutes), and assert
the older one's age (40 minutes). A store-level variant would check that
two failed runs set the condition when only the older of two due quotes
is over an hour.

### 2. A cloned handle has its own, empty erasure report (class a)

```diff
--- a/crates/gotoes-sqlite/src/store.rs
+++ b/crates/gotoes-sqlite/src/store.rs
@@ -115,7 +115,7 @@ impl<C> Clone for SqliteStore<C> {
     fn clone(&self) -> Self {
         Self {
             inner: self.inner.clone(),
-            erasure: Arc::clone(&self.erasure),
+            erasure: Arc::new(Mutex::new(ErasureReport::default())),
             now: self.now,
         }
     }
```

All 402 tests pass. No test calls `health` or `close` on a clone. With
this variant, the report on a clone does not track the erasure loop's
report: `health` on a clone is always `Ok`, and `close` through a clone
does not clear the original's condition. Applications clone the store
handle to give to a health endpoint, so the condition would never reach
them. Writing `Default::default()` or a fresh `Arc` in a hand-written
`Clone` is a mistake an author can make without meaning to.

Test needed: set `erasure_overdue` through two failed runs, then assert
that `store.clone().health()` is `Degraded` with the same reason. Also
assert that a handle cloned before the runs reports it, and that `close`
on a clone clears it for the original.

### 3. `open` ignores SQLite's answer to `PRAGMA journal_mode = WAL` (class a)

```diff
--- a/crates/gotoes-sqlite/src/open.rs
+++ b/crates/gotoes-sqlite/src/open.rs
@@ -164,7 +164,7 @@ impl<C: Clock> OpenOptions<C> {
         let mode: String = connection
             .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
             .map_err(open_storage)?;
-        journal_mode_taken(&mode)?;
+        let _ = &mode;
         self.open_connection(connection, Arc::new(random_seq_ref_marker))
     }
```

All 402 tests pass. `journal_mode_taken` is tested alone
(`given_sqlites_answer_to_the_journal_mode_then_only_wal_is_taken`), but
no test sends `open` a path whose answer is not `wal`. So dropping the
call, or never adding it, goes unseen. This is the usual careless mistake
with this pragma, which reports a refusal in its answer and raises no
error. The difference can be observed through the public API. I added a
probe test that asserts `SqliteStore::open(":memory:")` is
`Err(OpenError::Storage { .. })`, because SQLite answers `memory` there.
The probe passes on the commit and fails with this variant, which opens
a store in memory. A path of `:memory:` in an application's
configuration, or a file on a file system where WAL is unavailable, gets
a store that does not meet the row.

Test needed: `SqliteStore::open(":memory:")` (or `OpenOptions::open`) is
refused with `OpenError::Storage` whose detail names the journal mode
(`"the journal mode is memory, not wal"`).

## Variants refused by the tests

| Variant | Caught by |
| --- | --- |
| `COUNTER_COLUMNS` without `seed` | `open::tests::given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused` |
| `succeeded` keeps the problem (only clears the condition) | `health::tests::given_a_run_that_succeeds_between_failed_runs_then_the_next_failed_run_starts_a_new_problem` |
| an unmeasured run keeps the previous age (`unwrap_or(previous)`) | `health::tests::rule_tests::given_an_unmeasured_run_between_two_over_an_hour_then_the_next_run_does_not_alert` |
| a failed run under the rule no longer clears the condition | `health::tests::rule_tests::given_erasure_overdue_when_a_failed_run_measures_under_an_hour_then_it_clears_at_that_run` |

I also read through the following without building them, because the
tests listed already pin them: `>=` in place of `>` in `alerting` (the
`HOUR` cases and the store test "at exactly one hour"), the reason's
`since` or the state's `since` taken from the wrong run (the exact
`Health` comparisons), the previous age and this run's age swapped in the
detail, a measure failure reported as age zero (the detail of the
unmeasured test), `eq` in place of `eq_ignore_ascii_case` (the capitals
test), the version table checked after the version is read, or not at
all (the version-column tests), the `< 1` version bound dropped (the
versions 0 and -1), `Unusable` mapped to `Storage` by `failed` or left
out of the query's retry (the open tests and
`counter_tests::given_the_counter_s_row_deleted_when_queried_then_the_query_is_tried_again_at_each_poll`),
and the in-memory busy timeout left at rusqlite's 5 s (the `busy_timeout`
pragma test).

## Variants with no observable difference

- The busy timeout set after the WAL pragma in place of before it (diff
  below). All tests pass. A probe found no input where it matters: with
  another connection holding `BEGIN IMMEDIATE` on a file still in
  rollback mode, the pragma fails at once with "database is locked" both
  with and without the variant (about 0.2 ms), so SQLite does not call
  the busy handler there.

  ```diff
  -        connection
  -            .busy_timeout(BUSY_TIMEOUT)
  -            .map_err(open_storage)?;
           let mode: String = connection
               .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
               .map_err(open_storage)?;
  +        connection
  +            .busy_timeout(BUSY_TIMEOUT)
  +            .map_err(open_storage)?;
  ```

  The probe also shows something outside the adversary's brief that the
  founder may want to see: opening a file that is not yet in WAL mode
  while another connection holds its write lock fails at once with
  `OpenError::Storage`. It does not wait the 1 s the doc of
  `OpenOptions::open` describes for "a statement that meets another
  connection's lock". A file of slice SQ2's store, which did not set WAL,
  is such a file at its first open after this slice.

- The age's `WHERE` clause compares the seconds alone
  (`expires_seconds < ?1`). All tests pass. This changes the age only when
  the sole due event became erasable within the last second, and then by
  under a second. An age under one hour neither sets the condition nor
  appears in a detail, so nothing that `health` returns differs.

## Class (c) variants that passed

None.
