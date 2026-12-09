Commit: d6a64479ac1f834736e671af6927b6d86438f469
Verdict: capped

# Slice E7: test adversary

## Confirm at the merge (commit d6a64479ac1f834736e671af6927b6d86438f469)

d6a6447 merges origin/main (cac7642) into slice-E7 at 5cb6e52. `git diff 5cb6e52 d6a6447` changes only `PLAN.md` (founder decision 73, one line) and one line of `TIDY.md` (item 6 of the factoring review 043d866). Between d3441d7, the commit of round 2, and d6a6447, nothing under `crates/`, `scripts/` or `.config/` changes, nor `Cargo.toml`, `Cargo.lock` or `clippy.toml` (`git diff --quiet` exits 0). Only `PLAN.md`, `TIDY.md` and the files in `reviews/E7/` differ.

The code and tests are byte for byte those of round 2, so its results stand, and I did not run them again. Six variants still pass: m39 (class (b)) and n2, n3, n4, n5 and n6 (class (a)), each with the test that would refuse it. `TIDY.md` "2026-12-08, slice E7" item 10 lists the same six with the same classes and tests. The verdict stays `capped`.

## Round 2 (commit d3441d70a874b1c3d15fdb5fbadd979f1fb7c419)

Method as in round 1: a separate worktree at d3441d7 with its own `CARGO_TARGET_DIR`, CARGO_BUILD_JOBS=4, and `timeout 300 cargo nextest run -p gotoes-postgres --all-targets --no-fail-fast` for each variant (888 tests, about 10 s; the unchanged commit passes). I re-applied every round-1 survivor, and tried new variants on the handler's ordering (`handler.rs`), on the new BEGIN refusal, and on the contexts of the expired erasure's errors, which round 1 did not try.

Result: the new tests refuse every round-1 survivor of class (a). m39, a class (b) variant with no new test, still passes. Five new class (a) variants pass: the contexts written before the expired erasure's errors (n2 to n6), which no test reads. This is round two, so the verdict is `capped`.

### Round-1 survivors refused at d3441d7


- m01_drop_before_commit: refused by `failure_tests::given_a_commit_the_server_refuses_then_the_call_fails_and_the_row_and_its_buffer_entry_stay`.
- m04_commit_error_ignored: refused by the same test.
- m05_no_rollback_disarm: refused by `failure_tests::given_a_refused_delete_on_a_pool_of_one_then_the_next_call_on_its_connection_succeeds`.
- m06_no_begin (rewritten for the new BEGIN block): refused by `buffer_tests::given_an_erasure_whose_delete_has_run_when_its_future_is_dropped_before_the_reply_then_the_row_stays, and the refused-commit test`.
- m16_tick_from_started: refused by `loop_tests::given_a_role_without_delete_then_one_failed_run_is_reported_each_minute_with_the_readers_watermark`.
- m18_no_watermark: refused by the same test.
- m20_previous_after_set, m20b_previous_only_when_by, m21_success_keeps_previous: refused by `overdue_tests::given_runs_that_find_nothing_due_and_a_success_between_failures_then_each_carries_the_previous_its_problem_measured`.
- m26_rfc3339_utc_only, m27_rfc_no_offset_conv: refused by `health::tests::erasure_tests::given_a_since_in_another_offset_then_the_detail_writes_that_offset`.
- m28_previous_unknown, m29_swap_runs: refused by `health::tests::erasure_tests::given_two_runs_of_different_ages_then_the_detail_names_each_in_its_place`.
- m37_display_source: refused by `erase_api::database_tests::given_a_dropped_table_when_an_aggregate_is_erased_then_the_error_is_an_erase_error, and two failure_tests`.
- m38_watermark_source: refused by `error::erase::tests::given_a_failed_watermark_load_then_the_text_and_source_are_gos_with_and_without_context`.
- m40_connection_no_context: refused by `failure_tests::given_a_pool_that_cannot_connect_then_the_call_fails_naming_the_start_of_the_transaction`.
- h1_no_turn (no turn lock in `Handler::call`): refused by `handler::tests::given_a_call_running_when_a_second_caller_is_dropped_while_it_waits_then_it_makes_no_call`.
- h3_let_underscore (`let _ = self.turn.lock().await`, which drops the lock at once): refused by the same test.
- h6_try_lock (a call skipped while another runs): refused by the same test.
- h7_turn_released_before_await (the turn released once the call is handed to the pool): refused by the same test.

### Round-1 survivors still passing

#### m39_no_discard_on_timeout: class (b)

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -135,7 +135,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         let committing = async move {
             let commit = S::client(&connection).batch_execute("COMMIT");
             let Ok(committed) = tokio::time::timeout(COMMIT_DEADLINE, commit).await else {
-                discard::<S>(connection);
+                drop(connection);
                 return Err(EraseError::new(EraseFailure::NoCommitReply {
                     deadline: COMMIT_DEADLINE,
                 }));
```

No test, as the brief says. Only a commit whose reply has not come within `COMMIT_DEADLINE` (10 s) reaches this path. The connection then goes back to the pool with a COMMIT in flight, where it should be discarded. Test that would refuse it: run `commit_and_drop` on a paused Tokio clock (`tokio::time::pause`) with the COMMIT's reply held (`PausingRelay::pause_after("COMMIT")`), advance past 10 s, and check that the call fails with `no reply within 10s` and that the pool's size drops by one.

#### m08_batches_stop_on_zero: no wrong result

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -218,7 +218,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         loop {
             let erased = self.erase_expired_events(bound, batch_size).await?;
             total = total.saturating_add(erased);
-            if i64::try_from(erased).map_or(true, |erased| erased < batch_size) {
+            if erased == 0 {
                 return Ok(total);
             }
         }
```

No returned value, row or buffer entry changes; each run makes one extra empty DELETE. As in round 1, this is not classed as a wrong result. A test that counts the DELETEs a run sends would refuse it.

### New variants in round 2

#### n4_expired_statement_context: passed, class (a)

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -181,7 +181,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         );
         let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
         let connection = connection;
-        let deleted = delete_returning(S::client(&connection), &statement, EXPIRED).await;
+        let deleted = delete_returning(S::client(&connection), &statement, AGGREGATE).await;
         guard.disarm();
         let deleted = deleted?;
         self.parts.shared.live.drop_erased(&deleted);
```

A run's refused DELETE reaches the handler and the default log as `erase aggregate events: permission denied ...` where Go writes `failed to erase expired events: ...`. Every run on a standby or by a role without DELETE carries this text. Copying the wrong context constant is a plain slip. Test that would refuse it: in `run_failure_tests::given_a_role_without_delete_then_each_failed_run_is_one_attempt_of_one_problem_until_a_run_succeeds` (or the overdue tests), check that the cause's text starts with `failed to erase expired events: ` and holds the server's `permission denied`.

#### n3_expired_context_aggregate: passed, class (a)

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -177,7 +177,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                 .source
                 .connection()
                 .await
-                .map_err(|error| EraseError::connection(EXPIRED, error))?,
+                .map_err(|error| EraseError::connection(START, error))?,
         );
         let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
         let connection = connection;
```

When the pool gives no connection to the expired erasure, the text reads `start erase transaction: ...` where it should read `failed to erase expired events: ...`. A database that is down makes this happen. Test that would refuse it: `erase_expired_events` on a store whose pool cannot connect (the pool of `failure_tests::given_a_pool_that_cannot_connect_...`) fails with text starting `failed to erase expired events: `.

#### n2_run_watermark_no_context: passed, class (a)

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -197,7 +197,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             .await
             .map_err(|source| {
                 EraseError::new(EraseFailure::Watermark {
-                    context: Some(RUN),
+                    context: None,
                     source,
                 })
             })?;
```

When a run cannot load the persisted watermark, its error is written without Go's `erase expired events: ` prefix. A database that is down when the cache must be read again makes this happen. Test that would refuse it: `erase_expired_run` on a store whose pool cannot connect fails with text starting `erase expired events: `. The test in `error/erase/tests.rs` builds the error by hand, so it does not check which context `erase_expired_run` passes.

#### n5_overdue_statement_context, n6_overdue_connection_context: passed, class (a)

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -250,7 +250,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             .map_err(|error| EraseError::connection(OVERDUE, error))?;
         let rows = query_typed(S::client(&connection), &statement.sql, &statement.args())
             .await
-            .map_err(|source| EraseError::statement(OVERDUE, source))?;
+            .map_err(|source| EraseError::statement(EXPIRED, source))?;
         let oldest = match rows.first() {
             Some(row) => row
                 .try_get::<_, Option<PgTimestamp>>(0)
```

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -247,7 +247,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             .source
             .connection()
             .await
-            .map_err(|error| EraseError::connection(OVERDUE, error))?;
+            .map_err(|error| EraseError::connection(EXPIRED, error))?;
         let rows = query_typed(S::client(&connection), &statement.sql, &statement.args())
             .await
             .map_err(|source| EraseError::statement(OVERDUE, source))?;
```

The measurement's failure, joined after the run's, reads `measure the oldest row due for erasure: failed to erase expired events: ...` where it should read `... read the oldest expiry due for erasure: ...`. `run_failure_tests::given_the_reader_stopped_on_a_dropped_table_when_a_run_fails_then_it_is_still_reported` checks only `\nmeasure the oldest row due for erasure: `. Test that would refuse both: the same test checks that the text holds `\nmeasure the oldest row due for erasure: read the oldest expiry due for erasure: ` (refuses n5); `erasure_overdue` on a store whose pool cannot connect fails with text starting `read the oldest expiry due for erasure: ` (refuses n6).

#### h2_turn_after_clone: passed, not a wrong result

```diff
diff --git a/crates/gotoes-postgres/src/handler.rs b/crates/gotoes-postgres/src/handler.rs
--- a/crates/gotoes-postgres/src/handler.rs
+++ b/crates/gotoes-postgres/src/handler.rs
@@ -61,12 +61,12 @@ impl<T: Send + 'static> Handler<T> {
     /// a call that has begun, or one already handed to the pool; one
     /// dropped while it waits for its turn makes no call.
     pub(crate) async fn call(&self, value: T) {
-        let _turn = self.turn.lock().await;
         let callback = self
             .callback
             .lock()
             .unwrap_or_else(PoisonError::into_inner)
             .clone();
+        let _turn = self.turn.lock().await;
         let Some(callback) = callback else {
             return;
         };
```

The callback is read before the turn is taken, so a call that waits for its turn runs the handler that was set when it was asked for. Handlers are set only through the builders (`with_reader_failure_handler`, `with_health_change_handler`), which take the store by value. The two orders differ only when a handler is replaced while a call waits, and the slot's documentation allows either. Not classed.

#### n1_begin_fail_keep_guard: passed, not a wrong result

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -101,7 +101,6 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         if let Err(source) = client.batch_execute("BEGIN").await {
             // A refused BEGIN runs nothing, and Go returns its error: the
             // connection goes back to the pool, which drops it if closed.
-            guard.disarm();
             return Err(EraseError::statement(START, source));
         }
         let deleted = match delete_returning(client, &statement, AGGREGATE).await {
```

On a refused BEGIN the guard is not disarmed, so the store sends a cancel request and closes the connection instead of returning it to the pool. The caller gets the same error. BEGIN fails in practice only on a connection that is already broken, which the pool drops anyway. Not classed.

### Class (c) variants that passed

None.

### Other observations

The round-1 flaky candidate (`erasure_tests::health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears`, its wait after `lift`) did not fail in any round-2 run.

## Round 1 (commit e7ae6a75b8afd721e3a12ca43028c1b5a0536810, verdict: fail)

Reviewed `git diff ee37aa2 e7ae6a7` in a separate worktree, with its own `CARGO_TARGET_DIR`. Each variant below was applied alone, and then `timeout 300 cargo nextest run -p gotoes-postgres --all-targets --no-fail-fast` was run (876 tests, about 10 s; the unchanged commit passed all 7 times it was run). The worktree was then reset. Where a variant passed, I wrote a probe test of the shape named as needed, checked that it passes on e7ae6a7 and fails with the variant, and then deleted it. No probe test is committed. Go reference: `postgresstore/shared_reader_erasure.go`, `health_inputs.go`, at d9c89c7.

### Summary

41 variants are listed. Three more did not compile and were rewritten as m12, m24 and m34b.

- 23 were refused by the tests.
- 12 passed as class (a): m01, m04, m05, m16, m18, m20, m20b, m21, m28, m29, m37, m40. Several share one missing test.
- 5 passed as class (b): m06, m26, m27, m38, m39.
- 1 passed with no wrong result (m08: one extra empty DELETE per run).
- No variant needed class (c).

Tests needed, one for each group of survivors:

1. **A commit that fails** (m01, m04): an erasure whose COMMIT fails (a deferred constraint trigger that raises) gives `commit erase transaction: ...`, and both the row and the buffer entry stay.
2. **A failed DELETE leaves the connection usable** (m05): on a pool of one, a refused erasure is followed by an append that succeeds.
3. **A drop after the DELETE ran on the server rolls back** (m06): `PausingRelay::pause_after("DELETE FROM")`, drop, release; the row is still stored.
4. **One run per minute** (m16): one failure after one minute, still one after `WINDOW`, and two after the second minute.
5. **The watermark of a failed run** (m18): it equals the buffer's watermark.
6. **`previous` across a success and across a NotDue run** (m20, m20b, m21).
7. **A detail with two different ages** (m28, m29).
8. **The error texts carry the server's message and the context** (m37, m40).
9. **The `rfc3339` offsets** (m26, m27), the watermark error's `source()` (m38), and the 10 s commit deadline's discard (m39); all class (b).

### Attempts

#### m01_drop_before_commit: Removal from the buffer before the commit

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -131,6 +131,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
     ) -> Result<u64, EraseError> {
         let shared = Arc::clone(&self.parts.shared);
         let committing = async move {
+            shared.live.drop_erased(&deleted);
             let commit = S::client(&connection).batch_execute("COMMIT");
             let Ok(committed) = tokio::time::timeout(COMMIT_DEADLINE, commit).await else {
                 discard::<S>(connection);
```

Passed. Class (a). A commit that fails (failover, a deferred constraint, a serialisation failure) leaves the rows in the table but gone from the buffer, so a live stream skips events that still exist. Needed test: an erasure whose COMMIT fails (a `DEFERRABLE INITIALLY DEFERRED` constraint trigger that raises on DELETE) returns `commit erase transaction: ...`, the row is still stored and the buffer still holds it. A probe test of that shape refused it.

#### m04_commit_error_ignored: The commit's failure ignored

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -138,7 +138,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                     deadline: COMMIT_DEADLINE,
                 }));
             };
-            committed.map_err(|source| EraseError::statement(COMMIT, source))?;
+            let _ = committed;
             shared.live.drop_erased(&deleted);
             Ok(count(&deleted))
         };
```

Passed. Class (a). The call reports a count of erased events when the commit failed and nothing was erased: an application told that personal data was erased when it was not. Needed test: the same failing-COMMIT test as m01 (it refused this variant: `expect_err` got `1`).

#### m05_no_rollback_disarm: No ROLLBACK after a failed DELETE; the guard disarmed

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -107,9 +107,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             Err(error) => {
                 // Go's deferred `Rollback`. A connection the rollback
                 // fails on stays with the guard, which closes it.
-                if client.batch_execute("ROLLBACK").await.is_ok() {
-                    guard.disarm();
-                }
+                guard.disarm();
                 return Err(error);
             }
         };
```

Passed. Class (a). The connection goes back to the pool inside an aborted transaction (deadpool's default `Fast` recycling does not check it), and the next call on it fails with SQLSTATE 25P02. Needed test: on a pool of one connection, as a role with SELECT and INSERT but no DELETE, a refused `erase_aggregate_events` is followed by an `add_event` that succeeds. A probe test of that shape refused it (`current transaction is aborted`).

#### m06_no_begin: No BEGIN: the DELETE runs in autocommit

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -98,10 +98,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         // Bound again after the guard, so that this `Arc` drops first.
         let connection = connection;
         let client = S::client(&connection);
-        client
-            .batch_execute("BEGIN")
-            .await
-            .map_err(|source| EraseError::statement(START, source))?;
+
         let deleted = match delete_returning(client, &statement, AGGREGATE).await {
             Ok(deleted) => deleted,
             Err(error) => {
```

Passed. Class (b). The documented promise is that a future dropped before the DELETE has returned rolls back. Without BEGIN, a DELETE that has run on the server but whose reply has not arrived is committed, and the buffer is not cleared. Only a drop in that window differs. Needed test: with `PausingRelay::pause_after("DELETE FROM")`, drop the call once the reply is held, release, and check that the row is still stored. A probe test of that shape refused it.

#### m03_no_task: The commit runs on the caller's future, not a task

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -142,7 +142,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             shared.live.drop_erased(&deleted);
             Ok(count(&deleted))
         };
-        match tokio::runtime::Handle::try_current() {
+        match Err::<tokio::runtime::Handle, ()>(()) {
             Ok(runtime) => runtime
                 .spawn(committing)
                 .await
```

Refused by `buffer_tests::given_an_erasure_whose_commit_was_sent_when_its_future_is_dropped_then_the_rows_go_and_the_buffer_drops_them`.

#### m02_no_drop_aggregate: No removal from the buffer after an aggregate erasure

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -139,7 +139,6 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                 }));
             };
             committed.map_err(|source| EraseError::statement(COMMIT, source))?;
-            shared.live.drop_erased(&deleted);
             Ok(count(&deleted))
         };
         match tokio::runtime::Handle::try_current() {
```

Refused by `aggregate_tests::given_a_live_stream_behind_the_erasure_...` and three `buffer_tests`.

#### m07_disarm_early: The cancel guard disarmed before the DELETE

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -95,6 +95,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                 .map_err(|error| EraseError::connection(START, error))?,
         );
         let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
+        guard.disarm();
         // Bound again after the guard, so that this `Arc` drops first.
         let connection = connection;
         let client = S::client(&connection);
```

Refused by `aggregate_tests::given_an_erasure_waiting_on_a_lock_when_its_future_is_dropped_...`.

#### m39_no_discard_on_timeout: No discard of the connection when the commit's reply does not come within 10 s

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -133,7 +133,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         let committing = async move {
             let commit = S::client(&connection).batch_execute("COMMIT");
             let Ok(committed) = tokio::time::timeout(COMMIT_DEADLINE, commit).await else {
-                discard::<S>(connection);
+                drop(connection);
                 return Err(EraseError::new(EraseFailure::NoCommitReply {
                     deadline: COMMIT_DEADLINE,
                 }));
```

Passed. Class (b). The connection goes back to the pool with a COMMIT in flight; the next user waits behind it. Only a server silent for 10 s reaches it. The test needed is a commit whose reply is held past `COMMIT_DEADLINE` that checks that the pool's size drops. That test would wait 10 s, which is more than a test may take; `COMMIT_DEADLINE` would have to be tested at the level of `commit_and_drop` with a paused Tokio clock.

#### m09_expired_no_cancel: The expired erasure's guard disarmed before its DELETE

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -179,8 +179,8 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         );
         let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
         let connection = connection;
-        let deleted = delete_returning(S::client(&connection), &statement, EXPIRED).await;
         guard.disarm();
+        let deleted = delete_returning(S::client(&connection), &statement, EXPIRED).await;
         let deleted = deleted?;
         self.parts.shared.live.drop_erased(&deleted);
         Ok(count(&deleted))
```

Refused by `run_failure_tests::given_runs_waiting_on_a_locked_row_when_they_are_dropped_then_nothing_is_reported`.

#### m10_expired_no_drop: No removal from the buffer after an expired erasure

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -182,7 +182,6 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         let deleted = delete_returning(S::client(&connection), &statement, EXPIRED).await;
         guard.disarm();
         let deleted = deleted?;
-        self.parts.shared.live.drop_erased(&deleted);
         Ok(count(&deleted))
     }
```

Refused by `expired_tests::given_an_expired_event_in_the_buffer_when_it_is_erased_then_it_is_dropped_from_the_buffer`.

#### m08_batches_stop_on_zero: Batches stop at an empty batch, not a short one

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -216,7 +216,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         loop {
             let erased = self.erase_expired_events(bound, batch_size).await?;
             total = total.saturating_add(erased);
-            if i64::try_from(erased).map_or(true, |erased| erased < batch_size) {
+            if erased == 0 {
                 return Ok(total);
             }
         }
```

Passed. Class none (no result changes). Every count, row and buffer is the same; each run makes one extra DELETE that finds nothing, where Go stops at a short batch. The rule does not class this as a wrong result, so the slice does not fail on it. A test would need to count the statements sent (through `PausingRelay` or `pg_stat_statements`), for example two expired rows erased in batches of three in one DELETE.

#### m11_overdue_from_now: Overdue age measured from now, not from `erasable_before(now)`

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -256,7 +256,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             None => None,
         };
         Ok(oldest.map_or(ErasureOverdue::NotDue, |oldest| {
-            let age = erasable_before(now) - oldest.0;
+            let age = now - oldest.0;
             ErasureOverdue::By(Duration::try_from(age).unwrap_or(Duration::ZERO))
         }))
     }
```

Refused by four `overdue_tests` and `health_tests`.

#### m12_overdue_no_bound: Overdue measurement ignores the persisted watermark

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -239,7 +239,8 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                     source,
                 })
             })?;
-        let statement = erasure_overdue_statement(&self.parts.table_name, now, bound);
+        let _ = bound;
+        let statement = erasure_overdue_statement(&self.parts.table_name, now, Seq::try_from(i64::MAX).ok());
         let connection = self
             .parts
             .source
```

Refused by `overdue_tests::given_a_read_only_store_whose_rows_another_store_erased_...` and two more.

#### m14_overdue_buffer_bound: Overdue measurement bounded by the buffer's watermark

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -239,6 +239,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                     source,
                 })
             })?;
+        let bound = self.buffer_stats().and_then(|stats| stats.watermark).or(bound);
         let statement = erasure_overdue_statement(&self.parts.table_name, now, bound);
         let connection = self
             .parts
```

Refused by the same three tests as m12.

#### m13_run_buffer_watermark: A run bounded by the buffer's watermark

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -199,6 +199,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
                     source,
                 })
             })?;
+        let bound = self.buffer_stats().and_then(|stats| stats.watermark).or(bound);
         self.erase_expired_in_batches(bound, ERASURE_BATCH_SIZE)
             .await
     }
```

Refused by `loop_tests::given_an_expired_event_below_the_persisted_watermark_...`.

#### m15_overdue_query_fail_notdue: A failed overdue query read as NotDue

```diff
diff --git a/crates/gotoes-postgres/src/store/erase.rs b/crates/gotoes-postgres/src/store/erase.rs
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -246,9 +246,8 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             .connection()
             .await
             .map_err(|error| EraseError::connection(OVERDUE, error))?;
-        let rows = query_typed(S::client(&connection), &statement.sql, &statement.args())
-            .await
-            .map_err(|source| EraseError::statement(OVERDUE, source))?;
+        let Ok(rows) = query_typed(S::client(&connection), &statement.sql, &statement.args())
+            .await else { return Ok(ErasureOverdue::NotDue) };
         let oldest = match rows.first() {
             Some(row) => row
                 .try_get::<_, Option<PgTimestamp>>(0)
```

Refused by `run_failure_tests::given_the_reader_stopped_on_a_dropped_table_when_a_run_fails_then_it_is_still_reported`.

#### m16_tick_from_started: The loop never moves its tick on from `started`

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -62,8 +62,7 @@ where
         let mut problem = ErasureProblem::default();
         let mut tick = started;
         loop {
-            let (wait, next) = next_tick(tick, clock.instant(), interval());
-            tick = next;
+            let (wait, _next) = next_tick(tick, clock.instant(), interval());
             if !wait.is_zero() {
                 clock.sleep(wait).await;
             }
```

Passed. Class (a). After the first minute every wait is zero, so runs follow one another with no pause: DELETEs back to back on the database, and, while runs fail, a failure to the handler for each run instead of one a minute. Forgetting `tick = next` is a plain slip. Needed test: as a role without DELETE, advance the clock one minute, wait `WINDOW`, and check that the handler has exactly one failure; another minute gives exactly two. A probe test of that shape refused it.

#### m17_sleep_after_run: The loop sleeps a whole interval after each run

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -62,11 +62,9 @@ where
         let mut problem = ErasureProblem::default();
         let mut tick = started;
         loop {
-            let (wait, next) = next_tick(tick, clock.instant(), interval());
-            tick = next;
-            if !wait.is_zero() {
-                clock.sleep(wait).await;
-            }
+            let _ = (tick, next_tick);
+            clock.sleep(interval()).await;
+            tick = started;
             self.erase_expired_and_report(&mut problem).await;
         }
     }
```

Refused by two `loop_tests`.

#### m18_no_watermark: The failure of a run carries no watermark

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -99,7 +99,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         let attempt = FailedAttempt {
             table_name: self.parts.table_name.clone(),
             cause,
-            watermark: self.buffer_stats().and_then(|stats| stats.watermark),
+            watermark: None,
             step: ReaderStep::Erase(ErasureReport {
                 overdue,
                 previous: problem.last_overdue,
```

Passed. Class (a). `ReaderFailure::watermark` is None for every erasure failure, where Go's `problem.record` fills it from the reader. A handler that logs or alerts on it loses it. One of the two full runs failed `health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears`; its message (an erase refused with 25006 after `lift`) shows the test's own timing, not this variant, and the second run passed. Needed test: a failed run of a started store whose reader has reached its tip reports `watermark == buffer_stats().watermark`.

#### m19_no_problem_reset: A successful run does not end the problem

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -82,7 +82,6 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
     /// Go: `eraseExpiredAndReport`.
     pub(crate) async fn erase_expired_and_report(&self, problem: &mut ErasureProblem) {
         let Err(error) = self.erase_expired_run().await else {
-            *problem = ErasureProblem::default();
             self.health()
                 .problem_ended(ProblemKind::Erasure, self.timestamp());
             return;
```

Refused by `run_failure_tests::given_a_role_without_delete_then_each_failed_run_is_one_attempt_of_one_problem_until_a_run_succeeds`.

#### m20_previous_after_set: A NotDue measurement stored as no previous measurement

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -107,7 +107,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             retry: Retry::Then(Next::RetryIn(interval())),
         };
         let report = problem.problem.record(attempt, self.timestamp(), false);
-        problem.last_overdue = Some(overdue);
+        problem.last_overdue = Some(overdue).filter(|o| *o != ErasureOverdue::NotDue);
         self.health().problem_failed(&report, self.timestamp());
         self.report(report).await;
     }
```

Passed. Class (a). `ErasureReport::previous` after a NotDue run is `None` where it should be `Some(NotDue)`. Needed test: the m20b test (it asserts `Some(ErasureOverdue::NotDue)`).

#### m20b_previous_only_when_by: `last_overdue` updated only when a run measured an age

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -107,7 +107,9 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
             retry: Retry::Then(Next::RetryIn(interval())),
         };
         let report = problem.problem.record(attempt, self.timestamp(), false);
-        problem.last_overdue = Some(overdue);
+        if let ErasureOverdue::By(_) = overdue {
+            problem.last_overdue = Some(overdue);
+        }
         self.health().problem_failed(&report, self.timestamp());
         self.report(report).await;
     }
```

Passed. Class (a). After By(2h), NotDue, By(2h) the third run carries the first run's 2h as its previous, so it is logged at Error and sets `erasure_overdue` when Go logs Warn. Needed test: a read-only store's failed run at 1h55m, then another store's run erases the row, then a second failed run (NotDue), then a new row two hours expired below a new checkpoint and a third failed run: its previous is `Some(NotDue)` and its level is Warn. A probe test of that shape refused it.

#### m21_success_keeps_previous: A successful run resets the problem but keeps `last_overdue`

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -82,7 +82,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
     /// Go: `eraseExpiredAndReport`.
     pub(crate) async fn erase_expired_and_report(&self, problem: &mut ErasureProblem) {
         let Err(error) = self.erase_expired_run().await else {
-            *problem = ErasureProblem::default();
+            problem.problem = ReaderProblem::default();
             self.health()
                 .problem_ended(ProblemKind::Erasure, self.timestamp());
             return;
```

Passed. Class (a). A failure after a success carries the measurement from before the success, so a run over an hour overdue after a success can be logged at Error at once. Go resets the whole `erasureProblem`. Needed test: a failed run at 1h55m, a successful run, a failed run: the last failure's previous is `None`. A probe test of that shape refused it.

#### m41_no_problem_failed: A failed run not given to the health

```diff
diff --git a/crates/gotoes-postgres/src/store/erasure_loop.rs b/crates/gotoes-postgres/src/store/erasure_loop.rs
--- a/crates/gotoes-postgres/src/store/erasure_loop.rs
+++ b/crates/gotoes-postgres/src/store/erasure_loop.rs
@@ -108,7 +108,7 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         };
         let report = problem.problem.record(attempt, self.timestamp(), false);
         problem.last_overdue = Some(overdue);
-        self.health().problem_failed(&report, self.timestamp());
+
         self.report(report).await;
     }
 }
```

Refused by three `erasure_tests::health_tests`.

#### m36_loop_not_stopped: The loop's task not kept, so `close` does not stop it

```diff
diff --git a/crates/gotoes-postgres/src/store/lifecycle.rs b/crates/gotoes-postgres/src/store/lifecycle.rs
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -256,7 +256,7 @@ where
                 .map(|started| self.spawn_health(&runtime, started))
                 .unwrap_or_default();
             tasks.extend(self.spawn_reader(&runtime, reader, waking, start_failure));
-            tasks.push(self.spawn_erasure(&runtime));
+            std::mem::forget(self.spawn_erasure(&runtime));
             tasks
         })?;
         tracking.keep();
```

Refused by `loop_tests::given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_deleted`.

#### m32_never_untrack: A failed start's reader never untracked

```diff
diff --git a/crates/gotoes-postgres/src/store/lifecycle.rs b/crates/gotoes-postgres/src/store/lifecycle.rs
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -70,7 +70,7 @@ impl Tracking<'_> {
 impl Drop for Tracking<'_> {
     fn drop(&mut self) {
         if let Some(reader) = self.reader.take() {
-            locked(&self.live.tracked).retain(|tracked| !Arc::ptr_eq(tracked, &reader));
+            let _ = reader;
         }
     }
 }
```

Refused by `store::lifecycle::tests::given_two_tracked_readers_when_one_starts_guard_drops_then_only_that_one_is_untracked`.

#### m33_track_after_prefill: The reader tracked after its prefill

```diff
diff --git a/crates/gotoes-postgres/src/store/lifecycle.rs b/crates/gotoes-postgres/src/store/lifecycle.rs
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -245,8 +245,8 @@ where
         let runtime = tokio::runtime::Handle::try_current().map_err(|_| StartError::NoRuntime)?;
         let refused_at_start = self.check_at_start().await?;
         let reader = Arc::new(SharedReader::new(self.parts.buffer_bytes.get()));
-        let tracking = live.track(&reader);
         let start_failure = self.start_reader(&reader).await?;
+        let tracking = live.track(&reader);
         let waking = self.open_listener_at_start().await;
         live.install(Arc::clone(&reader), || {
             // The health is started before the reader runs, so that its
```

Refused by `buffer_tests::given_the_prefill_has_run_when_the_erasure_commits_before_start_takes_the_rows_...`.

#### m34b_no_keep: The start's tracking guard dropped without `keep`

```diff
diff --git a/crates/gotoes-postgres/src/store/lifecycle.rs b/crates/gotoes-postgres/src/store/lifecycle.rs
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -259,7 +259,7 @@ where
             tasks.push(self.spawn_erasure(&runtime));
             tasks
         })?;
-        tracking.keep();
+        drop(tracking);
         Ok(())
     }
 }
```

Refused by four erasure buffer tests.

#### m22_erasure_no_clear: `erasure_overdue` not cleared by a run that is not alerting

```diff
diff --git a/crates/gotoes-postgres/src/health/inputs.rs b/crates/gotoes-postgres/src/health/inputs.rs
--- a/crates/gotoes-postgres/src/health/inputs.rs
+++ b/crates/gotoes-postgres/src/health/inputs.rs
@@ -201,10 +201,7 @@ impl HealthInputs {
                 });
                 true
             }
-            (false, true) => {
-                self.erasure_overdue = None;
-                true
-            }
+            (false, true) => false,
             _ => false,
         }
     }
```

Refused by `health::tests::erasure_tests::given_alerting_runs_then_a_run_that_is_not_...` and a live health test.

#### m23_erasure_detail_replaced: `erasure_overdue` replaced by each alerting run

```diff
diff --git a/crates/gotoes-postgres/src/health/inputs.rs b/crates/gotoes-postgres/src/health/inputs.rs
--- a/crates/gotoes-postgres/src/health/inputs.rs
+++ b/crates/gotoes-postgres/src/health/inputs.rs
@@ -194,7 +194,7 @@ impl HealthInputs {
     fn record_erasure_run(&mut self, failure: &ReaderFailure) -> bool {
         let alerting = erasure_overdue_alerting(failure);
         match (alerting, self.erasure_overdue.is_some()) {
-            (true, false) => {
+            (true, _) => {
                 self.erasure_overdue = Some(Tracked {
                     since: since_of(failure),
                     detail: erasure_overdue(failure),
```

Refused by `health::tests::erasure_tests::given_alerting_runs_then_a_run_that_is_not_...`.

#### m24_since_at: `erasure_overdue` since the run, not the problem's start

```diff
diff --git a/crates/gotoes-postgres/src/health/inputs.rs b/crates/gotoes-postgres/src/health/inputs.rs
--- a/crates/gotoes-postgres/src/health/inputs.rs
+++ b/crates/gotoes-postgres/src/health/inputs.rs
@@ -196,7 +196,7 @@ impl HealthInputs {
         match (alerting, self.erasure_overdue.is_some()) {
             (true, false) => {
                 self.erasure_overdue = Some(Tracked {
-                    since: since_of(failure),
+                    since: at_of(failure),
                     detail: erasure_overdue(failure),
                 });
                 true
```

Refused by `health::tests::erasure_tests::given_both_reader_problems_and_erasure_overdue_...`.

#### m25_round_half_down: `go_seconds` rounds a half down

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -71,7 +71,7 @@ const fn age(measured: Option<ErasureOverdue>) -> Duration {
 /// Go writes a `time.Duration`: `0s`, `45s`, `1m5s`, `1h55m0s`. Go:
 /// `d.Round(time.Second).String()`.
 pub(crate) fn go_seconds(duration: Duration) -> String {
-    let seconds = duration.as_secs() + u64::from(duration.subsec_nanos() >= 500_000_000);
+    let seconds = duration.as_secs() + u64::from(duration.subsec_nanos() > 500_000_000);
     let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
     match (hours, minutes) {
         (0, 0) => format!("{seconds}s"),
```

Refused by `health::tests::erasure_tests::given_durations_then_they_are_written_as_go_writes_them_...`.

#### m31_go_seconds_no_hours_zero_minutes: `go_seconds` leaves out zero minutes under an hour count

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -76,6 +76,7 @@ pub(crate) fn go_seconds(duration: Duration) -> String {
     match (hours, minutes) {
         (0, 0) => format!("{seconds}s"),
         (0, _) => format!("{minutes}m{seconds}s"),
+        (_, 0) => format!("{hours}h{seconds}s"),
         _ => format!("{hours}h{minutes}m{seconds}s"),
     }
 }
```

Refused by the same test, and the detail test.

#### m28_previous_unknown: The detail repeats this run's age for the run before it

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -49,7 +49,7 @@ pub(crate) fn erasure_overdue(failure: &ReaderFailure) -> String {
                 rfc3339(failure.since)
             );
         }
-        ReaderStep::Erase(report) => (report.overdue, report.previous),
+        ReaderStep::Erase(report) => (report.overdue, Some(report.overdue)),
         _ => (ErasureOverdue::NotDue, None),
     };
     format!(
```

Passed. Class (a). Every test gives both runs the same age (2h/2h, 1h55m/1h55m). In real use the age grows by about a minute a run, so the detail shows wrong figures. Needed test: `details::erasure_overdue` of a run with overdue `By(2h)` and previous `By(1h30m)` gives `... overdue by 2h0m0s at a failed run, and by 1h30m0s at the failed run before it`.

#### m29_swap_runs: The two ages in the detail swapped

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -54,8 +54,8 @@ pub(crate) fn erasure_overdue(failure: &ReaderFailure) -> String {
     };
     format!(
         "the oldest row due for erasure was overdue by {} at a failed run, and by {} at the failed run before it",
-        go_seconds(age(Some(overdue))),
         go_seconds(age(previous)),
+        go_seconds(age(Some(overdue))),
     )
 }
```

Passed. Class (a). The same cause and the same test as m28: the tests cannot tell the order because the two ages are always equal.

#### m30_unknown_since_at: The unknown-age detail names the run's time, not the problem's start

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -46,7 +46,7 @@ pub(crate) fn erasure_overdue(failure: &ReaderFailure) -> String {
         }) => {
             return format!(
                 "the oldest row due for erasure could not be measured, and erasure runs have failed since {}",
-                rfc3339(failure.since)
+                rfc3339(failure.at)
             );
         }
         ReaderStep::Erase(report) => (report.overdue, report.previous),
```

Refused by `health::tests::erasure_tests::given_an_unknown_age_then_the_detail_names_since_when_runs_have_failed`.

#### m26_rfc3339_utc_only: `rfc3339` converts to UTC before writing

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -84,6 +84,7 @@ pub(crate) fn go_seconds(duration: Duration) -> String {
 /// `Z` for UTC and the offset otherwise.
 fn rfc3339(time: OffsetDateTime) -> String {
     let offset = time.offset();
+    let time = time.to_offset(time::UtcOffset::UTC); let offset = time.offset();
     let zone = if offset.is_utc() {
         "Z".to_owned()
     } else {
```

Passed. Class (b). Gives the same instant in UTC where Go writes the clock's own offset. Only a `Clock` whose `now` is not UTC reaches it; `SystemClock` and `ManualClock` give UTC. Needed test: `details::erasure_overdue` of an Unknown run whose `since` is at +09:00 (and one at -05:30) checks the offset text, for example `2026-10-16T21:00:00+09:00`.

#### m27_rfc_no_offset_conv: `rfc3339` always writes `+` for the offset

```diff
diff --git a/crates/gotoes-postgres/src/health/details.rs b/crates/gotoes-postgres/src/health/details.rs
--- a/crates/gotoes-postgres/src/health/details.rs
+++ b/crates/gotoes-postgres/src/health/details.rs
@@ -87,7 +87,7 @@ fn rfc3339(time: OffsetDateTime) -> String {
     let zone = if offset.is_utc() {
         "Z".to_owned()
     } else {
-        let sign = if offset.is_negative() { '-' } else { '+' };
+        let sign = '+';
         format!(
             "{sign}{:02}:{:02}",
             offset.whole_hours().unsigned_abs(),
```

Passed. Class (b). A negative offset is written as positive, which names another instant. Reached only through a non-UTC `Clock`, as m26. Needed test: the -05:30 case of the m26 test.

#### m37_display_source: The statement failure written with the driver's `Display`, not `cause_text`

```diff
diff --git a/crates/gotoes-postgres/src/error/erase.rs b/crates/gotoes-postgres/src/error/erase.rs
--- a/crates/gotoes-postgres/src/error/erase.rs
+++ b/crates/gotoes-postgres/src/error/erase.rs
@@ -88,7 +88,7 @@ impl fmt::Display for EraseError {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
         match &*self.0 {
             EraseFailure::Statement { context, source } => {
-                write!(formatter, "{context}: {}", cause_text(source))
+                let _ = cause_text; write!(formatter, "{context}: {source}")
             }
             EraseFailure::Connection { context, source } => {
                 write!(formatter, "{context}: {source}")
```

Passed. Class (a). The error text becomes `erase aggregate events: db error`, which drops the server's message (`relation "..." does not exist`, `permission denied for table ...`). Go's text carries it. The only text check is `starts_with("erase aggregate events: ")` in `tests/erase_api.rs`. Needed test: that test also checks the server's message, for example that the text contains `does not exist`, or a refused run's cause contains `permission denied`.

#### m40_connection_no_context: A connection failure written without its context

```diff
diff --git a/crates/gotoes-postgres/src/error/erase.rs b/crates/gotoes-postgres/src/error/erase.rs
--- a/crates/gotoes-postgres/src/error/erase.rs
+++ b/crates/gotoes-postgres/src/error/erase.rs
@@ -91,7 +91,7 @@ impl fmt::Display for EraseError {
                 write!(formatter, "{context}: {}", cause_text(source))
             }
             EraseFailure::Connection { context, source } => {
-                write!(formatter, "{context}: {source}")
+                let _ = context; write!(formatter, "{source}")
             }
             EraseFailure::Watermark {
                 context: Some(context),
```

Passed. Class (a). `start erase transaction: ` (and `failed to erase expired events: `, `read the oldest expiry due for erasure: `) is dropped from the text when the pool gives no connection, which happens whenever the database is down. Needed test: a store whose pool cannot connect (a closed port, or a pool of one held elsewhere until its wait times out) fails `erase_aggregate_events` with text starting `start erase transaction: `, and `source()` is the pool's error.

#### m38_watermark_source: `source()` of a watermark failure without context is the failure itself

```diff
diff --git a/crates/gotoes-postgres/src/error/erase.rs b/crates/gotoes-postgres/src/error/erase.rs
--- a/crates/gotoes-postgres/src/error/erase.rs
+++ b/crates/gotoes-postgres/src/error/erase.rs
@@ -130,7 +130,7 @@ impl StdError for EraseError {
             EraseFailure::Watermark {
                 context: None,
                 source,
-            } => source.source(),
+            } => Some(source),
             EraseFailure::BatchSize(_)
             | EraseFailure::Sequence { .. }
             | EraseFailure::TaskEnded
```

Passed. Class (b). The source chain repeats the watermark error once. This is reached only when the overdue measurement's watermark load fails after the run failed, and only through `source()`, not through the text. Needed test: an `EraseError` for `Watermark { context: None, .. }` whose `source()` is the load error's own source (a unit test in `error/erase.rs`).


### Class (c) variants that passed

None. No variant needed a deliberate edit to get past the tests. m08 (batches that stop at an empty batch) changes no returned value, row or buffer, only the number of statements, so it is not classed as a wrong result. A statement-counting test would refuse it (see m08 above).

### Other observations

- In one of two full runs with m18, `erasure_tests::health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears` failed. After `lift`, the run was still refused with 25006, so the variant had nothing to do with it. On the unchanged commit it passed 7 runs out of 7. `lift` waits a fixed `WINDOW` for the pool to see its sessions end, and a pooled connection may outlast that wait. The test may be flaky under load.

## Entries for TIDY.md

From round 2, the last round; one entry for each variant that survived.

1. `reviews/E7/adversary.md`, m39 (class (b)): the commit task returns the connection to the pool, not discarding it, when the COMMIT has no reply within `COMMIT_DEADLINE`; no test refuses it. Test: `commit_and_drop` on a paused Tokio clock with the COMMIT's reply held past 10 s fails with `no reply within 10s`, and the pool's size drops by one.
2. `reviews/E7/adversary.md`, n4 (class (a)): the expired erasure's DELETE failure written with `erase aggregate events` in place of `failed to erase expired events`. Test: a refused run's cause text starts with `failed to erase expired events: ` and holds the server's message.
3. `reviews/E7/adversary.md`, n3 (class (a)): the expired erasure's connection failure written with `start erase transaction`. Test: `erase_expired_events` on a pool that cannot connect fails with text starting `failed to erase expired events: `.
4. `reviews/E7/adversary.md`, n2 (class (a)): a run's watermark load failure written without `erase expired events: `. Test: `erase_expired_run` on a pool that cannot connect fails with text starting `erase expired events: `.
5. `reviews/E7/adversary.md`, n5 and n6 (class (a)): the overdue measurement's statement and connection failures written with the wrong context. Tests: the dropped-table run's cause holds `measure the oldest row due for erasure: read the oldest expiry due for erasure: `; `erasure_overdue` on a pool that cannot connect fails with text starting `read the oldest expiry due for erasure: `.
