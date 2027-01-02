Commit: 2df74e17a6a6dc95cff819d2095bb4dbdf678f3c
Verdict: capped

# Adversary review, slice SQ5, round 2

Base 1a7382a54adb475fbca77c8f2aa499d368efa545. Round 1 (at 98a305f4)
failed on one class (a) survivor: an append that began its transaction
again after `SQLITE_BUSY`, which waited about 2 s. Commit 2df74e17 adds
two tests to `crates/gotoes-sqlite/src/open/tests/lock_tests.rs`, in
which the other connection releases its lock 1.5 s after taking it and the
append, or the open, must still be refused.

Method: a scratch worktree with its own `CARGO_TARGET_DIR`. For each
attempt I applied the diff and ran `cargo nextest run -p gotoes-sqlite
--no-fail-fast`. The baseline is 329 tests, all passing; the run includes
the served tests in `tests/served`. For each survivor I then wrote a probe
test, which is not in the commit (listed at the end). Each probe passes
against the commit and fails against its variant.

## Attempts

### 1. Round 1's survivor: retry `BEGIN IMMEDIATE` once after `SQLITE_BUSY` (in `in_transaction`): caught

The diff is round 1's attempt 7. Caught by
`lock_tests::given_another_connection_releasing_its_lock_after_the_timeout_when_appended_then_storage`
and `..._when_opened_then_storage`.

### 2. Retry `BEGIN IMMEDIATE` after `SQLITE_BUSY` until 2 s have passed: caught

```diff
-    let transaction =
-        Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?;
+    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
+    let transaction = loop {
+        match Transaction::new_unchecked(connection, TransactionBehavior::Immediate) {
+            Err(rusqlite::Error::SqliteFailure(failure, _))
+                if failure.code == rusqlite::ErrorCode::DatabaseBusy
+                    && std::time::Instant::now() < deadline => {}
+            other => break other.map_err(storage)?,
+        }
+    };
```

Caught by the same two tests.

### 3. Retry only in the open (`open_connection` runs `prepare` again on "locked"): caught

```diff
-        prepare(&mut connection, self.seed)?;
+        match prepare(&mut connection, self.seed) {
+            Err(OpenError::Storage { detail }) if detail.contains("locked") => {
+                prepare(&mut connection, self.seed)?;
+            }
+            other => other?,
+        }
```

Caught by `..._releasing_its_lock_after_the_timeout_when_opened_then_storage`.

### 4. Retry only in the append's path (`StoreConnection::transaction`): caught

```diff
     fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
-        in_transaction(&self.connection, self, body)
+        let transaction = match Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate) {
+            Err(rusqlite::Error::SqliteFailure(failure, _)) if failure.code == rusqlite::ErrorCode::DatabaseBusy => {
+                Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate).map_err(storage)?
+            }
+            other => other.map_err(storage)?,
+        };
+        let done = body(self)?;
+        transaction.commit().map_err(storage)?;
+        Ok(done)
```

Caught by `..._releasing_its_lock_after_the_timeout_when_appended_then_storage`.

### 5. Retry a statement outside a transaction (`Database::query` for `Connection`): PASSED

```diff
     fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
-        let mut statement = self.prepare_cached(sql).map_err(storage)?;
+        match query_once(self, sql, parameters) {
+            Err(Error::Storage { detail }) if detail == "database is locked" => {
+                query_once(self, sql, parameters)
+            }
+            other => other,
+        }
+    }
+    ...
+}
+
+fn query_once(this: &Connection, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
+    {
+        let mut statement = this.prepare_cached(sql).map_err(storage)?;
```

(The rest of the diff moves the unchanged body into `query_once`.) All
329 tests pass. Inside a transaction the store already holds the write
lock, so the retry has no effect there. Outside one, the only statement
that writes is `erase_aggregate_events` (`sql::delete_aggregate`, a
`DELETE ... RETURNING` run through `query`). It now waits about 2 s for
another connection's lock, and when the lock is released between 1 s and
2 s the events are erased where they should be refused. It holds the
calling thread, and every call queued behind the store's lock, for twice
the 1 s that `OpenOptions::open`, the new "Runtimes" section and the
slice's note in `MAPPING.md` state ("a statement on a file that meets
another connection's lock waits up to 1 s"). No test takes a lock on the
file while an aggregate is being erased.

Class (a). This is the round 1 retry, put in the statement helper instead
of the transaction. It changes a public method's result for the case the
busy timeout exists for: an operator's `sqlite3` shell or a backup holding
the lock.

Test needed: erase an aggregate while another connection holds the write
lock and releases it after 1.5 s (as `released_late` does), and require
`Err(Error::Storage { .. })`. Probe `probe_erase_aggregate_behind_a_lock_released_late_is_refused`
(below) passes against the commit and fails against this variant.

### 6. Retry the erasure run of expired events after "database is locked": PASSED

```diff
 pub(crate) fn erase_expired_at<D: Database>(
     database: &mut D,
     now: OffsetDateTime,
 ) -> Result<u64, Error> {
     let before = erasable_before(now);
+    match erase_expired_once(database, before, now) {
+        Err(Error::Storage { detail }) if detail == "database is locked" => {
+            erase_expired_once(database, before, now)
+        }
+        other => other,
+    }
+}
+
+fn erase_expired_once<D: Database>(
+    database: &mut D,
+    before: OffsetDateTime,
+    now: OffsetDateTime,
+) -> Result<u64, Error> {
     database.transaction(|database| {
```

All 329 tests pass. An erasure run behind another connection's lock waits
about 2 s, and `lifecycle.rs` holds the store's lock for the whole run.
An append that arrives during the run waits up to about 3 s, not 2 s,
holding a Tokio worker for that time. A run behind a lock released between
1 s and 2 s succeeds where it should fail. The health tests that lock the
file (`health::tests::nothing_due_and_locked`) set the store's busy
timeout to zero first, so the retry also fails at once and they do not see
it.

Class (a). A retry that keeps a passing lock from failing a background
run is as plausible as the round 1 retry. It contradicts the 1 s that the
slice documents for every statement, and it lengthens the wait of the
appends behind the run.

Test needed: run `erase_expired_at` (or `shared().erase_expired`) while
another connection holds the write lock and releases it after 1.5 s, and
require the run to fail. Probe `probe_erasure_run_behind_a_lock_released_late_is_refused`.

### 7. A busy handler in place of the busy timeout (10 ms x 100 tries): caught

```diff
-        let connection = Connection::open(path).map_err(open_storage)?;
+        let mut connection = Connection::open(path).map_err(open_storage)?;
         connection
-            .busy_timeout(BUSY_TIMEOUT)
+            .busy_handler(Some(|tries: i32| {
+                std::thread::sleep(std::time::Duration::from_millis(10));
+                tries < 100
+            }))
             .map_err(open_storage)?;
```

Caught by `lock_tests::given_a_file_then_its_connection_waits_1_s_for_a_lock_and_one_in_memory_waits_for_none`:
a busy handler clears `PRAGMA busy_timeout` to 0.

### 8. `BEGIN DEFERRED` only in the open's and the erasure's path (`Database::transaction` for `Connection`): caught

```diff
     fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
-        in_transaction(self, self, body)
+        let transaction =
+            Transaction::new_unchecked(self, TransactionBehavior::Deferred).map_err(storage)?;
+        let done = body(self)?;
+        transaction.commit().map_err(storage)?;
+        Ok(done)
```

Caught by `..._holding_the_write_lock_when_opened_then_storage_after_the_timeout`
(the open is refused in 32 ms) and `..._releasing_its_lock_after_the_timeout_when_opened_then_storage`.

### 9. After one refusal, the connection waits for no lock ("fail at once next time"): PASSED

```diff
-    let transaction =
-        Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?;
+    let transaction = match Transaction::new_unchecked(connection, TransactionBehavior::Immediate) {
+        Err(error) => {
+            let _ = connection.busy_timeout(std::time::Duration::ZERO);
+            return Err(storage(error));
+        }
+        Ok(transaction) => transaction,
+    };
```

All 329 tests pass. After the first refused append the store appends
again once the lock is released, which every test checks. From then on,
though, it refuses every append behind a lock at once instead of waiting
1 s: a checkpoint by an operator's shell that takes a few milliseconds,
which the 1 s timeout exists to absorb, now fails appends. No test takes a
lock a second time on one store, or reads `PRAGMA busy_timeout` after a
refusal.

Class (a). It does not single out a tested input, it is not hidden behind
an unreachable check and it does not rely on a test's values. An author
could write it to keep a Tokio worker from being held twice. The store is
left unable to wait after the release, which the brief names.

Test needed: after a refused append and the release of the lock, take the
lock again and require the next append to wait at least `SHORTEST_WAIT`
before `Error::Storage` (or read `PRAGMA busy_timeout` as 1000). Probe
`probe_after_a_refusal_and_release_the_store_waits_again`.

### 10. The open's statements run before the busy timeout is set (rusqlite's 5 s during `prepare`): caught

```diff
         let connection = Connection::open(path).map_err(open_storage)?;
-        connection
-            .busy_timeout(BUSY_TIMEOUT)
-            .map_err(open_storage)?;
-        self.open_connection(connection, Arc::new(random_seq_ref_marker), into_wal)
+        self.open_connection(connection, Arc::new(random_seq_ref_marker), |connection| {
+            connection.busy_timeout(BUSY_TIMEOUT).map_err(open_storage)?;
+            into_wal(connection)
+        })
```

Caught by `..._releasing_its_lock_after_the_timeout_when_opened_then_storage`
and `..._holding_the_write_lock_when_opened_then_storage_after_the_timeout`
(5.04 s).

### 11. Open refusal text with a prefix (`failed` writes `prepare: {detail}`): caught

```diff
-        Error::Storage { detail } => OpenError::Storage { detail },
+        Error::Storage { detail } => OpenError::Storage { detail: format!("prepare: {detail}") },
```

Caught by `open::tests::version_tests::given_a_version_other_than_1_when_opened_then_it_is_refused`.

### 12. The erasure run sets the connection to wait for no lock and does not restore it: PASSED

```diff
     fn erase_expired(&self, now: OffsetDateTime) {
         let mut database = self.database();
+        let _ = database.connection.busy_timeout(std::time::Duration::ZERO);
         let run = crate::erasure::erase_expired_at(&mut database.connection, now);
```

All 329 tests pass. This is what the health tests' helper
`nothing_due_and_locked` does to the store's connection (slice T27), moved
into the erasure run so that a background run "never holds the store".
After the first run of a started store (at the first whole minute), every
append and `erase_aggregate_events` behind another connection's lock fails
at once instead of waiting 1 s. No timed lock test starts the erasure loop
or runs `erase_expired` first.

Class (a). Setting the timeout to zero for the run may be a deliberate
choice, but leaving it at zero afterwards is a careless omission. It
changes every later append on a started store, which is how the server and
the development binary run it (`MAPPING.md`, slice H4's row, step 4).

Test needed: a store on a file with one erasure run made
(`shared().erase_expired(..)`), then another connection's write lock, and
the append must wait at least `SHORTEST_WAIT` before `Error::Storage` (or
`PRAGMA busy_timeout` still reads 1000). Probe
`probe_after_an_erasure_run_the_store_waits_for_a_lock`.

### Carried over from round 1, not repeated

The status, kind and message through the server (round 1 attempts 8, 10
and 11), busy timeouts of 100 ms, 500 ms, 2 s, zero and rusqlite's default
(attempts 1 to 5), `BEGIN DEFERRED` in every path (6) and the manual
`BEGIN` with no rollback (9) were caught at 98a305f4. The tests that
caught them are unchanged at 2df74e17. I did not attempt reads that take
the write lock. In WAL mode a read takes no write lock, and making reads do
so would mean restructuring them, not making a slip.

## Probes (in the scratch tree only, appended to `lock_tests.rs`)

```rust
mod adversary_probes {
    use std::time::{Duration, Instant};

    use gotoes::{Clock, EraserStore};
    use gotoes_localstore::EraseExpired;
    use gotoes_testkit::{ManualClock, ready_now};
    use rusqlite::Connection;

    use super::super::TempPath;
    use super::{SHORTEST_WAIT, released_late};
    use crate::fixture_tests::{Blocking, quote, scope, seq};
    use crate::{Error, OpenOptions, SqliteStore};

    #[test]
    fn probe_erase_aggregate_behind_a_lock_released_late_is_refused() {
        let path = TempPath::new("probe-erase");
        let store = SqliteStore::open(&path.0).expect("a new file");
        store.add_event_now(quote("quote-1", "acme")).expect("appended");
        let other = Connection::open(&path.0).expect("the file");
        other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
        let release = released_late(other);
        let erased = ready_now(store.erase_aggregate_events(&scope("default", "quotes", "delivery", "delivery-1")));
        release.join().expect("joined");
        assert!(matches!(erased, Err(Error::Storage { .. })), "{erased:?}");
    }

    #[test]
    fn probe_erasure_run_behind_a_lock_released_late_is_refused() {
        let path = TempPath::new("probe-run");
        let store = SqliteStore::open(&path.0).expect("a new file");
        let other = Connection::open(&path.0).expect("the file");
        other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
        let release = released_late(other);
        let run = crate::erasure::erase_expired_at(&mut store.database(), time::OffsetDateTime::now_utc());
        release.join().expect("joined");
        assert!(matches!(run, Err(Error::Storage { .. })), "{run:?}");
    }

    fn waits_again(store: &SqliteStore<impl gotoes::Clock + 'static>, path: &TempPath) {
        let other = Connection::open(&path.0).expect("the file");
        other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
        let started = Instant::now();
        let added = store.add_event_now(quote("quote-9", "acme"));
        let waited = started.elapsed();
        assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
        assert!(waited >= SHORTEST_WAIT, "waited {waited:?}");
        assert!(waited < Duration::from_millis(1500), "waited {waited:?}");
    }

    #[test]
    fn probe_after_a_refusal_and_release_the_store_waits_again() {
        let path = TempPath::new("probe-again");
        let store = SqliteStore::open(&path.0).expect("a new file");
        let other = Connection::open(&path.0).expect("the file");
        other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
        assert!(store.add_event_now(quote("quote-1", "acme")).is_err());
        other.execute_batch("ROLLBACK").expect("released");
        assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
        waits_again(&store, &path);
    }

    #[test]
    fn probe_after_an_erasure_run_the_store_waits_for_a_lock() {
        let path = TempPath::new("probe-after-run");
        let clock = ManualClock::default();
        let store = OpenOptions::new().clock(clock.clone()).open(&path.0).expect("a new file");
        store.shared().erase_expired(clock.now());
        waits_again(&store, &path);
    }
}
```

Against the commit all four pass, along with the 11 lock tests. Against
variants 5, 6, 9 and 12 exactly one probe fails each:
`probe_erase_aggregate_...`, `probe_erasure_run_...`,
`probe_after_a_refusal_...` and `probe_after_an_erasure_run_...`, in that
order.

## Survivors

| Variant | Class | Test needed |
| --- | --- | --- |
| 5. retry a statement outside a transaction on "database is locked" (`erase_aggregate_events` waits about 2 s) | (a) | `erase_aggregate_events` behind a lock released after 1.5 s is refused with `Error::Storage` |
| 6. retry the erasure run of expired events on "database is locked" (a run waits about 2 s, appends behind it up to 3 s) | (a) | an erasure run behind a lock released after 1.5 s fails |
| 9. after one refusal the connection's busy timeout is zero | (a) | after a refused append and the release, a second lock makes the next append wait at least `SHORTEST_WAIT`, or `PRAGMA busy_timeout` still reads 1000 |
| 12. the erasure run sets the busy timeout to zero and leaves it | (a) | after an erasure run, an append behind a lock waits at least `SHORTEST_WAIT`, or `PRAGMA busy_timeout` still reads 1000 |

Round 1's survivor is now refused. Four class (a) variants still pass in
this second and last round, so the verdict is `capped`.

## Class (c) variants that passed

None.

## Entries for TIDY.md

1. `reviews/SQ5/adversary.md`, variant 5, class (a): a retry of a statement
   outside a transaction on "database is locked" (in `Database::query` for
   `Connection`) makes `erase_aggregate_events` wait about 2 s for another
   connection's lock, not 1 s, and all tests pass. Test that would refuse
   it: in `open/tests/lock_tests.rs`, erase an aggregate while another
   connection holds the write lock and releases it after
   `RELEASED_AFTER_TIMEOUT`, and require `Err(Error::Storage { .. })`.
2. `reviews/SQ5/adversary.md`, variant 6, class (a): a retry of the
   erasure run of expired events on "database is locked" makes a run wait
   about 2 s under the store's lock, so an append behind it waits up to
   about 3 s, and all tests pass (the health tests set the busy timeout to
   zero first). Test that would refuse it: run `erase_expired_at` while
   another connection holds the write lock and releases it after
   `RELEASED_AFTER_TIMEOUT`, and require the run to fail.
3. `reviews/SQ5/adversary.md`, variant 9, class (a): setting the busy
   timeout to zero after the first refusal leaves the store unable to wait
   for any later lock, and all tests pass. Test that would refuse it: after
   a refused append and the release, take the lock again and require the
   next append to wait at least `SHORTEST_WAIT` before `Error::Storage` (or
   `PRAGMA busy_timeout` to read 1000).
4. `reviews/SQ5/adversary.md`, variant 12, class (a): the erasure run
   setting the busy timeout to zero and not restoring it makes every
   append on a started store, after its first run, fail at once behind a
   lock, and all tests pass. Test that would refuse it: after
   `shared().erase_expired(..)` on a file, require an append behind
   another connection's lock to wait at least `SHORTEST_WAIT` (or
   `PRAGMA busy_timeout` to read 1000).
