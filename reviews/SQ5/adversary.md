Commit: 98a305f4cac649d2624c6ac952301aa2807a9bff
Verdict: fail

# Adversary review, slice SQ5, round 1

Base 1a7382a54adb475fbca77c8f2aa499d368efa545. This slice adds one test,
`crates/gotoes-sqlite/tests/served/locked.rs`, and changes only doc comments
in library code (`lib.rs`, "Runtimes"; `open.rs`; `traits.rs`). Each attempt
below was made in a scratch worktree with its own `CARGO_TARGET_DIR`, then
`cargo nextest run -p gotoes-sqlite --no-fail-fast` was run (baseline: 327
tests, all pass). `connection.rs`, `open.rs` and `error.rs` are used only by
this crate, so its suite is the whole set of tests that can refuse them.

## Attempts

### 1. Busy timeout 500 ms: caught

```diff
-const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);
+const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(500);
```

Caught by `open::tests::lock_tests::given_a_file_then_its_connection_waits_1_s_for_a_lock_and_one_in_memory_waits_for_none`,
`..._holding_the_write_lock_when_appended_then_storage_after_the_timeout`,
`..._holding_the_write_lock_when_opened_then_storage_after_the_timeout` and
`served locked::given_another_connections_write_lock_when_appended_through_the_server_then_refused_after_the_busy_timeout`.

### 2. Busy timeout 100 ms: caught

The same edit with `from_millis(100)`. Caught by the four tests above and by
`..._releasing_its_lock_within_the_timeout_when_appended_then_it_waits_and_stores`.

### 3. Busy timeout 2 s: caught

The same edit with `from_secs(2)`. Caught only by
`lock_tests::given_a_file_then_its_connection_waits_1_s_for_a_lock_and_one_in_memory_waits_for_none`
(`PRAGMA busy_timeout` is 1000). The new served test and the two timed lock
tests accept a 2 s wait, because their upper bound is 5 s.

### 4. No busy timeout on a file, so rusqlite's default of 5 s: caught

```diff
         let connection = Connection::open(path).map_err(open_storage)?;
-        connection
-            .busy_timeout(BUSY_TIMEOUT)
-            .map_err(open_storage)?;
         self.open_connection(connection, Arc::new(random_seq_ref_marker), into_wal)
```

Caught by the pragma test, the two timed lock tests (5.04 s is not below
5 s) and the new served test.

### 5. Busy timeout 0 on a file, so an append fails at once on a lock: caught

```diff
-            .busy_timeout(BUSY_TIMEOUT)
+            .busy_timeout(std::time::Duration::ZERO)
```

Caught by all five lock tests and the new served test.

### 6. `BEGIN DEFERRED` in place of `BEGIN IMMEDIATE`: caught

```diff
-        Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?;
+        Transaction::new_unchecked(connection, TransactionBehavior::Deferred).map_err(storage)?;
```

In WAL mode the upgrade from a read to a write transaction does not call
the busy handler, so the append fails at once. Caught by the three timed
lock tests and the new served test.

### 7. An append that tries `BEGIN IMMEDIATE` again once after `SQLITE_BUSY`: PASSED

```diff
--- a/crates/gotoes-sqlite/src/connection.rs
+++ b/crates/gotoes-sqlite/src/connection.rs
@@ -95,8 +95,12 @@ fn in_transaction<S, T>(
     database: &S,
     body: impl FnOnce(&S) -> Result<T, Error>,
 ) -> Result<T, Error> {
-    let transaction =
-        Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?;
+    let transaction = match Transaction::new_unchecked(connection, TransactionBehavior::Immediate) {
+        Err(rusqlite::Error::SqliteFailure(failure, _)) if failure.code == rusqlite::ErrorCode::DatabaseBusy => {
+            Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?
+        }
+        other => other.map_err(storage)?,
+    };
     let done = body(database)?;
     transaction.commit().map_err(storage)?;
     Ok(done)
```

All 327 tests pass. The store now waits about 2 s for another connection's
lock, not 1 s. An append, or an open, behind a lock held for 1 s to 2 s is
stored when it should be refused, and a refusal holds the calling thread (a
Tokio worker, as the new "Runtimes" section says) for twice the time that
decision 115 (a) and the `open` documentation state. `PRAGMA busy_timeout`
still reads 1000, so the pragma test does not see it. The timed tests accept
any wait from 900 ms up to 5 s. The slice's own test
(`served/locked.rs`) has the same 5 s upper bound and also accepts it.

Class (a). A retry on `SQLITE_BUSY` is a common pattern that an author could
add in good faith to make the store "more robust". It does not single out a
tested input and it is not hidden behind a check that no test can reach. It
changes results for the case the busy timeout exists for: an operator's
`sqlite3` shell or a backup holding the lock.

Test needed: hold the write lock on another connection, release it on a
thread after about 1.5 s (after the 1 s timeout, before two timeouts), and
assert that the append is refused with `Error::Storage`. I wrote this as a
probe in the scratch tree (it is not in the commit). It passes against the
commit (1.51 s) and fails against this variant (the append was stored):

```rust
#[test]
fn adversary_probe_lock_released_after_the_timeout_then_still_refused() {
    let path = TempPath::new("released-late");
    let store = SqliteStore::open(&path.0).expect("a new file");
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        other.execute_batch("ROLLBACK").expect("released");
    });
    let added = store.add_event_now(quote("quote-1", "acme"));
    release.join().expect("the other connection");
    assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
}
```

The test belongs in `open/tests/lock_tests.rs`, with a served counterpart in
`served/locked.rs` if the route is to be pinned too. Another option is to
tighten the upper bound of the timed tests from 5 s to below 2 s. SQLite's
default busy handler sleeps for exactly the timeout in total, so one retry
takes at least about 2 s. That bound relies on timing, and the
released-lock test does not.

### 8. Storage message carrying extra text: caught

```diff
 pub(crate) fn storage(error: impl Display) -> Error {
     Error::Storage {
-        detail: error.to_string(),
+        detail: format!("{error} (code 5)"),
     }
 }
```

Caught by the new served test (message `sqlite: database is locked`) and by
seven other tests that check storage text (`row_tests`,
`common::database::tests`, `health::tests`, `version_tests`).

### 9. An append that leaves its transaction open on failure (manual `BEGIN`, no rollback): caught

```diff
-    let transaction =
-        Transaction::new_unchecked(connection, TransactionBehavior::Immediate).map_err(storage)?;
-    let done = body(database)?;
-    transaction.commit().map_err(storage)?;
+    connection.execute_batch("BEGIN IMMEDIATE").map_err(storage)?;
+    let done = body(database)?;
+    connection.execute_batch("COMMIT").map_err(storage)?;
```

A lock refusal fails at `BEGIN`, which leaves no transaction, so this
variant does not break the store after the lock in the slice's test. It is
caught by 17 tests whose body fails inside the transaction (`storage_tests`,
`append::*`, `health::tests`, `public_api`). Any variant that left the store
unusable after a refused append is refused by the final append
(`seq == 2`) in the new served test and by the final append in
`lock_tests::..._when_appended_then_storage_after_the_timeout`.

### 10. Storage classed as `PrimaryUnavailable` (a 503 on the wire, not 500 `internal`): caught

```diff
             Self::StreamClosed => StoreErrorKind::StreamClosed,
-            Self::PatchedData { .. }
-            | Self::Storage { .. }
+            Self::Storage { .. } => StoreErrorKind::PrimaryUnavailable,
+            Self::PatchedData { .. }
```

Caught by the new served test (status 500, kind `internal`) and by 18
`storage_tests`.

### 11. Storage text without the `sqlite: ` prefix: caught

```diff
-            Self::Storage { detail } => write!(formatter, "sqlite: {detail}"),
+            Self::Storage { detail } => write!(formatter, "{detail}"),
```

Caught by the new served test,
`storage_tests::given_storage_then_its_text_and_kind` and
`storage_tests::given_an_unreadable_row_when_read_by_sequence_then_storage`.

## Survivors

| Variant | Class | Test needed |
| --- | --- | --- |
| 7. retry `BEGIN IMMEDIATE` once after `SQLITE_BUSY` (effective wait about 2 s) | (a) | an append (and, for the open path, an open) behind a lock released after about 1.5 s is refused with `Error::Storage`; or the timed tests' upper bound below 2 s |

## Class (c) variants that passed

None.
