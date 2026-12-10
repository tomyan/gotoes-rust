Commit: 5ba298b8816a4b6a7148bfc724ecc84885630d0f
Verdict: fail

# E8 test-adversary review, round 1

Base b7616596ee0c76f12744146ea3b4d9ed1fb9699f. Each variant below was applied to a scratch worktree of the reviewed commit and `timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast` was run with that worktree's own target directory. The unmodified commit passes all 926 tests.

## Summary

| Variant | Result | Class |
|---|---|---|
| V1 reconnect drops the refusal of writes its checks found | survived | (a) |
| V2 deferred start gives up after its first failed step | survived | (a) |
| V3 the ready wait ignores a reader that ended | survived | (a) |
| V4 the ready wait does not end on `close` | survived | (a) |
| V5 `adopt` keeps a task on a closed store | survived | (b) |
| V6 open bound omits `LatestOfSchemaType` | caught | |
| V7 open bound always from the cache | caught | |
| V8 `erase_expired_events` not refused while down | survived | equivalent (not counted) |
| V9 drop of the store leaves the check in flight | survived | (a) |
| V10 `close` leaves the check in flight | survived | (a) |
| V11 a pool time-out is not "unreachable" | survived | (a) |
| V12 a closed connection is not "unreachable" | caught | |
| V13 reconnect spawned on an endpoint that is up | caught | |
| V14 deferred start does not end the delivery problem | survived | equivalent (not counted) |
| V15 an open bound that did not load is ignored | survived | (a) |

Nine variants of class (a) or (b) survived, so the verdict is fail.

## Survivors of class (a) or (b), each with the test needed

### V1: reconnect drops the refusal of writes its checks found (class a)

```diff
--- a/crates/gotoes-postgres/src/store/endpoint.rs
+++ b/crates/gotoes-postgres/src/store/endpoint.rs
@@ -123,7 +123,8 @@ where
             match checked {
                 Ok(refusal) => {
                     self.endpoint().mark_up();
-                    self.health().endpoint_up(refusal, at);
+                    let _ = refusal;
+                    self.health().endpoint_up(None, at);
                     return;
                 }
                 Err(failure) if is_unreachable_start(&failure) => {
```

No test failed. Go's `reconnect` passes `check.mismatch` to `endpointUp`. With this variant, a primary that comes back read-only (in recovery, or `default_transaction_read_only`) after being down at `start` never raises `writes_refused` with the start source. A primary returning as a standby during a failover is a realistic case. Go has no test for it either.

Test needed: `given_an_unreachable_primary_when_it_becomes_reachable_read_only_then_health_is_writes_refused`. Use `Proxied::with(Mode::Refuse, |c| { c.options("-c default_transaction_read_only=on"); })`, start, `forward_again`, `next_attempt(1)`, then `await_conditions(store, &[WritesRefused])` with a detail naming `primary: connection is read-only at Start`.

### V2: the deferred start gives up after its first failed step (class a)

```diff
--- a/crates/gotoes-postgres/src/store/run.rs
+++ b/crates/gotoes-postgres/src/store/run.rs
@@ -135,9 +135,8 @@ where
                 failure,
             };
             let handled = self.handle_read_failure(&deferred, &mut problems, failed);
-            if handled.await.is_break() {
-                return None;
-            }
+            let _ = handled.await;
+            return None;
         }
     }
 
```

No test failed. A careless author would more likely write the same thing with no loop at all. No test makes `start_steps` return `Err` in a deferred start: the proof-fill test fails recoverably inside the proof, so the step returns `Ok(Some(..))`. With this variant, a watermark load or prefill that fails once after the endpoint comes back (for example, the database drops the connection again) leaves the reader never started, and every live stream waits forever. A second variant, `continue` with no `handle_read_failure` (no report, no back-off), would also pass.

Test needed: `given_a_deferred_start_whose_watermark_load_fails_once_then_it_is_retried_after_the_back_off_and_streams_deliver`. Refuse at start. Then `freeze_after(parse_of(<the load query>))`, `forward_again`, `next_attempt(1)`, `drop_connections`. Check that the failure is reported, then advance the back-off and check that a stream opened while down delivers and health returns to OK.

### V3: the ready wait ignores a reader that ended (class a)

```diff
--- a/crates/gotoes-postgres/src/shared_reader.rs
+++ b/crates/gotoes-postgres/src/shared_reader.rs
@@ -89,7 +89,7 @@ impl SharedReader {
     pub(crate) async fn await_ready(&self) {
         let mut ready = self.ready.subscribe();
         let mut moved = self.subscribe();
-        while !*ready.borrow_and_update() && self.failed().is_none() {
+        while !*ready.borrow_and_update() {
             // Both senders live as long as `self`, which this borrows.
             tokio::select! {
                 _ = ready.changed() => {}
```

No test failed. Go's `awaitReady` returns on `ended` with `r.failed()`. With this variant, a deferred start that ends in an unrecoverable failure leaves every waiting live stream hanging, when each should return the reader-stopped error. Examples of such a failure are a malformed checkpoint, or a `Prove` failure `is_unrecoverable_read` refuses.

Test needed: `given_a_deferred_start_that_fails_unrecoverably_then_a_waiting_live_stream_returns_the_readers_failure`. Refuse at start, open a live stream, insert a malformed checkpoint row directly, `forward_again`, `next_attempt(1)`. The stream's next item must be the reader's error within a deadline.

### V4: the ready wait does not end on `close` (class a)

```diff
--- a/crates/gotoes-postgres/src/live_stream.rs
+++ b/crates/gotoes-postgres/src/live_stream.rs
@@ -161,12 +161,7 @@ impl<S: ConnectionSource, C: Clock> LiveStream<S, C> {
         if let Some(ended) = self.ended() {
             return Err(ended);
         }
-        let shared = Arc::clone(&self.shared);
-        until_closed(&mut self.closed, async {
-            shared.await_ready().await;
-            Ok(())
-        })
-        .await?;
+        self.shared.await_ready().await;
         if let Some(ended) = self.ended() {
             return Err(ended);
         }
```

No test failed. `Live::close` sends `closed` but neither fails the reader nor marks it ready. With this variant, a live stream waiting on a reader that is not ready never ends after `close`, so an application that closes during an outage hangs its consumers.

Test needed: `given_an_unreachable_primary_when_the_store_closes_then_a_waiting_live_stream_ends_with_store_closed`. Refuse at start, open a live stream, poll it (it waits), `close`. The next item must be `Error::StoreClosed` within `WINDOW`.

### V5: `adopt` keeps a task on a closed store (class b)

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -128,12 +128,7 @@ impl Live {
     /// `start`, as the `LISTEN` connection of a deferred start. Go:
     /// `goWorker` from a worker.
     pub(super) fn adopt(&self, task: JoinHandle<()>) {
-        let stage = locked(&self.stage);
-        if matches!(*stage, Stage::Closed(_)) {
-            task.abort();
-        } else {
-            locked(&self.tasks).push(task);
-        }
+        locked(&self.tasks).push(task);
     }
 
     /// Tracks `reader`, so that an erasure from now on removes what it
```

No test failed. The closed branch is reached only when `close` runs during the poll that passes from `open_listener` to `adopt` (no `await` lies between them). The deferred start's `LISTEN` task is then never stopped or awaited, and holds its connection after `close`. The inputs are realistic (close during recovery), but the window is a single poll. I do not see a deterministic test without a test-only hook, which `CLAUDE.md` forbids. A repeated close-during-recovery loop that counts `LISTEN` backends after each close would refuse it with some probability. I record it as (b) for the founder to rule on.

### V9 and V10: the check in flight survives drop or close (class a)

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -217,7 +217,7 @@ impl Drop for CloseOnDrop {
     fn drop(&mut self) {
         if let Some(shared) = self.0.take().and_then(|shared| shared.upgrade()) {
             drop(shared.live.close());
-            shared.endpoint.close_checks();
+            let _ = &shared.endpoint;
         }
     }
 }
```

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -237,7 +237,7 @@ impl<S, C> Store<S, C> {
     /// As [`PostgresStore::close`](crate::PostgresStore::close).
     pub(crate) async fn close(&self) {
         let tasks = self.parts.shared.live.close();
-        self.parts.shared.endpoint.close_checks();
+        let _ = &self.parts.shared.endpoint;
         self.health()
             .close((self.parts.read_clock)(&self.parts.clock));
         for task in tasks {
```

No test failed with either variant. `given_the_reconnects_role_check_gets_no_reply_then_close_returns_promptly` asserts only that `close` returns. It does not assert that the abandoned check ends. With either variant, a check frozen on a silent server keeps a strong store handle, and so the pool and its connection, after `close` or after the store is dropped, for as long as the silent connection lasts. `close_checks` is the only code that ends it.

Test needed: extend `role_check_frozen` with two tests, one closing and one dropping the store, that assert the check's connection ends within a deadline. For example, the proxy sees its client connection closed (the fixture would need a count of open connections), or the backend running `pg_is_in_recovery()` leaves `pg_stat_activity`.

### V11: a pool time-out is not taken as unreachable (class a)

```diff
--- a/crates/gotoes-postgres/src/endpoint/reach.rs
+++ b/crates/gotoes-postgres/src/endpoint/reach.rs
@@ -33,11 +33,6 @@ fn facts_of(error: &(dyn Error + 'static)) -> (Option<String>, Vec<ErrorKind>) {
         if next.is::<std::io::Error>() {
             kinds.push(ErrorKind::Network);
         }
-        if let Some(deadpool_postgres::PoolError::Timeout(_)) =
-            next.downcast_ref::<deadpool_postgres::PoolError>()
-        {
-            kinds.push(ErrorKind::DeadlineExceeded);
-        }
         if next
             .downcast_ref::<crate::ReadError>()
             .is_some_and(crate::ReadError::is_no_reply)
```

No test failed. `given_each_failure_of_a_check_then_only_those_that_did_not_reach_the_endpoint_are_unreachable` has no `PoolError::Timeout` case. The never-replies test reaches the 10 s check deadline, not a pool time-out. With this variant, an application whose deadpool pool has a create or wait time-out (a common setting), against a host that does not answer (packets dropped), gets a failed `start` where it should get a degraded store that reconnects.

Test needed: add to that unit test a `StartError::Check` whose source is `ReadError::connection(.., PoolError::Timeout(TimeoutType::Create))` (and `Wait`), asserting `is_unreachable_start` is true. Alternatively, an integration test with a pool create time-out below 10 s against `freeze_replies`.

### V15: an open bound that did not load is ignored (class a)

```diff
--- a/crates/gotoes-postgres/src/store/endpoint.rs
+++ b/crates/gotoes-postgres/src/store/endpoint.rs
@@ -161,8 +161,9 @@ where
         if !self.endpoint().is_up() {
             return Ok(self.cached_persisted_watermark());
         }
-        self.persisted_watermark_value(&|| self.timestamp())
+        Ok(self
+            .persisted_watermark_value(&|| self.timestamp())
             .await
-            .map_err(|error| ReadError::new(ReadFailure::OpenBound(error)))
+            .unwrap_or(None))
     }
 }
```

No test failed. The only test of `ReadFailure::OpenBound` (`given_an_open_bound_that_did_not_load_then_its_text_names_the_endpoint_and_the_cause`) checks its text. With this variant, a `Start::Now` stream opened while the endpoint is up and the reader is still starting, whose watermark load fails, is not refused. It is opened with no bound and replays the table from the beginning.

Test needed: `given_the_endpoint_up_and_the_reader_still_starting_when_the_open_bound_does_not_load_then_the_stream_is_refused_naming_it`. Stall the reader's start (for example on its `LISTEN` as in `given_the_readers_deferred_start_waiting_for_its_listen_connection...`, or by freezing a later query), make the pool's load fail (`drop_connections` with the proxy refusing), then open a `Start::Now` stream. Its first item must be the error `read the persisted watermark of primary for a live stream opened while the reader is starting: ...`.

## Caught

```diff
--- a/crates/gotoes-postgres/src/store/endpoint.rs
+++ b/crates/gotoes-postgres/src/store/endpoint.rs
@@ -151,7 +151,7 @@ where
     ) -> Result<Option<Seq>, ReadError> {
         if !matches!(
             start,
-            Start::Now | Start::LatestN(_) | Start::LatestOfSchemaType(_)
+            Start::Now | Start::LatestN(_)
         ) {
             return Ok(None);
         }
```

```diff
--- a/crates/gotoes-postgres/src/store/endpoint.rs
+++ b/crates/gotoes-postgres/src/store/endpoint.rs
@@ -158,7 +158,7 @@ where
         if reader.is_ready() {
             return Ok(reader.current());
         }
-        if !self.endpoint().is_up() {
+        if true {
             return Ok(self.cached_persisted_watermark());
         }
         self.persisted_watermark_value(&|| self.timestamp())
```

```diff
--- a/crates/gotoes-postgres/src/endpoint/reach.rs
+++ b/crates/gotoes-postgres/src/endpoint/reach.rs
@@ -21,9 +21,6 @@ fn facts_of(error: &(dyn Error + 'static)) -> (Option<String>, Vec<ErrorKind>) {
     let mut cause = Some(error);
     while let Some(next) = cause {
         if let Some(driver) = next.downcast_ref::<tokio_postgres::Error>() {
-            if driver.is_closed() {
-                kinds.push(ErrorKind::EndOfFile);
-            }
             if sqlstate.is_none() {
                 sqlstate = driver.code().map(|code| code.code().to_owned());
             }
```

```diff
--- a/crates/gotoes-postgres/src/store/endpoint.rs
+++ b/crates/gotoes-postgres/src/store/endpoint.rs
@@ -102,9 +102,6 @@ where
     /// Spawns the retry of the endpoint when it is down. Go: `begin`'s
     /// `reconnect` for each endpoint that is down.
     pub(super) fn spawn_reconnect(&self, runtime: &Handle) -> Option<JoinHandle<()>> {
-        if self.endpoint().is_up() {
-            return None;
-        }
         let store = self.handle();
         Some(runtime.spawn(async move { store.reconnect().await }))
     }
```

- V6 was caught by `not_ready_tests::given_the_endpoint_up_and_the_reader_still_starting_then_the_stream_starts_at_the_persisted_watermark_read_at_the_open` and `kit_tests::given_the_start_position_contract_then_the_store_keeps_it`.
- V7 was caught by `not_ready_tests::given_the_endpoint_up_and_the_reader_still_starting_...`.
- V12 was caught by 14 tests, among them every `unreachable_tests` start test, since `Mode::Refuse` reads as a closed connection.
- V13 was caught by 8 tests, among them `reconnect_tests::given_a_listener_that_cannot_connect_at_start_...` and the `retry_tests` and `recovery_tests` back-off tests, through the extra 1 s sleep request.

## Survived but no application-visible change (not counted)

### V8: `erase_expired_events` is not refused while down

```diff
--- a/crates/gotoes-postgres/src/store/erase.rs
+++ b/crates/gotoes-postgres/src/store/erase.rs
@@ -168,8 +168,8 @@ impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
         watermark: Option<Seq>,
         batch_size: i64,
     ) -> Result<u64, EraseError> {
-        self.refuse_while_down(Purpose::Write("EraseExpiredEvents"))
-            .map_err(|refused| EraseError::new(EraseFailure::PrimaryDown(refused)))?;
+        let _ = Purpose::Write("EraseExpiredEvents");
+        let _ = EraseFailure::PrimaryDown;
         let statement = erase_expired_statement(
             &self.parts.table_name,
             self.parts.clock.now(),
```

No test failed. The function is crate-private. Its only caller, `erase_expired_run`, first loads the persisted watermark through the cache. While the endpoint is down that cache is empty (the store has reached nothing since `start`), so the load fails before the refusal is reached. No public path shows a difference at this commit. A test becomes due if a later slice makes the function public, or lets the endpoint go down after it has been up.

### V14: the deferred start does not end the delivery problem

```diff
--- a/crates/gotoes-postgres/src/store/run.rs
+++ b/crates/gotoes-postgres/src/store/run.rs
@@ -99,8 +99,6 @@ where
         }
         reader.mark_ready();
         reader.wake_streams();
-        self.health()
-            .problem_ended(ProblemKind::Delivery, self.timestamp());
         let running = Running {
             reader,
             wake: &wake,
```

No test failed. The first successful advance of `run` ends the `Delivery` problem (`store/run.rs`, `advance`) immediately after. The only difference is a delivery problem that stays held until that first advance, which is not visible beyond one advance. The test needed for V2 would also cover this, if it asserts health at the instant the reader becomes ready.

Also considered and not run: `open_bound` returning `None` in place of the cache while the endpoint is down. While down, the cache is always empty (as for V8), so this variant is equivalent.

## Class (c) variants that passed

None.
