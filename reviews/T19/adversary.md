Commit: 65afcb45c8d09ca9bad2f83b76eda48da8060218
Verdict: fail

# Test adversary review, slice T19, round 1

Reviewed 65afcb4 (base 2cc97bc) in a scratch worktree with its own
`CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`, every run under `timeout 600`
(`cargo nextest run -p <crate> --no-fail-fast`). Each wrong implementation
was applied alone and the tree restored after each run. The slice changes
tests only. Every refusal listed below is an assertion failure in the
named test, except S7 and S8, which are refused by nextest's 10 s
slow-timeout: those variants make the case take at least 10 s whatever the
load (an 8 s reading, or a join with no deadline), so the timeout comes
from the variant and not from load. X4, X5 and Y1 were run twice, because
the first run overlapped a runner left over from the interrupted round;
the table gives the second, clean, run.

## 1. T18 survivors, re-applied

| ID | T18 class | Now caught by | Result |
|----|-----------|---------------|--------|
| M2 | (a) | `listener_tests::given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again` ("no wake after a refused attempt") | refused |
| M3b | (a) | same test ("no wake at the loss") | refused |
| K1 | (a) | `fault_tests::streamed_reports_a_stream_error_between_events` (`assert_eq` on the whole text) | refused |
| K6 | (a) | `fault_tests::streamed_reports_a_stream_error_between_events` | refused |
| N1 | (b) | `next_within::tests::given_an_item_ready_exactly_at_the_deadline_then_it_is_read` | refused |
| K3 | (b) | `fault_tests::streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` (bound of 1 s) | refused |
| K4 | (b) | `fault_tests::streamed_reports_a_writer_whose_append_never_returns` ("took 8.008s") | refused |
| L4 | (b) | none | passes (known) |
| M5 | (b) | none | passes (known) |
| L6 | (b) | none | passes (known) |
| S4 | (b) | none | passes (known) |
| T1 | (b) | none | passes (known) |
| S6 | (b) | none | passes (known) |
| K5 | (b) | none | passes (known) |
| S10 | (b) | none | passes (known) |
| N3 | (c) | none | passes |

L4, M5, L6, S4, T1, S6, K5 and S10 are the class (b) survivors left on
purpose (TIDY.md "2026-12-10, slice T19", item 2). They still pass and keep
their class (b); they are listed as known and not counted in this verdict.
The tests that would refuse them are those given in
`reviews/T18/adversary.md`.

Earlier variants, rerun as a check that nothing was lost:

| ID | Caught by |
|----|-----------|
| L1 | `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` |
| L2 | `listener_reconnect_tests::given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` |
| L5 | `listener_tests::given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken` and the new test |
| L8, L12 | the new test (`[Lost]`, not `[Lost, Reconnecting]`) and `listener_reconnect_tests` |
| L10 | `listener_reconnect_tests::given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once` |
| L11 | `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_..._6_s_later` |
| M1 | `listener_tests::given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open` |
| M7 | `given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` and one other |
| R12 | `handler::tests::given_a_handler_that_panicked_then_it_is_called_again` |
| K2 | `streamed_on_a_store_that_keeps_it_ends_at_the_third_event` |
| K7, K8 | `namespace_query_refuses_an_error_at_the_end` |
| K9 | four `next_within` tests |
| K10 | `given_a_read_made_before_it_is_awaited_then_the_deadline_counts_from_the_await` |
| S1, S2 | `streamed_reports_a_stream_error_between_events` |
| S5 | `streamed_keeps_a_store_that_delivers_after_the_writer_ends` |
| S7, S8 | `streamed_reports_a_writer_whose_append_never_returns` (nextest's 10 s timeout) |

M4 and M6 (in `attempt` and `wake_or_fail`, outside T18's and this
slice's changes) still pass, as in T18; listed for information.

## 2. New wrong implementations

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| X1 | `keep`: the reconnect's wake is `notify_waiters()`, not `notify_one()` | none | (a) |
| X2 | wake moved from `keep` into `attempt`, after the connect and before the `LISTEN` | new test ("no wake at the loss": the open's wake is left) | caught |
| X3 | `reconnect`: also wakes after each refused attempt | new test ("no wake after a refused attempt") | caught |
| X4 | wake moved from `keep` to the start of each attempt in `reconnect` | new test ("no wake after a refused attempt") | caught |
| X5 | wake moved from `keep` into `attempt`, after the `LISTEN` reply | new test ("no wake at the loss": the open's wake is left) | caught |
| Y1 | `Writer::join` waits 2.5 s, its message still says 2 s | none | (c) |
| Y2 | `Writer::join` waits 4 s | `streamed_reports_a_writer_whose_append_never_returns` ("took 6.003s") | caught |
| Y3 | the writer's panic is resumed in the case, not reported as `the writer does not panic` | `streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` (text) | caught |
| Y4 | a stream error drops the events read before it | `streamed_reports_a_stream_error_between_events` | caught |
| Y5 | `poll_failed` takes a refusal but not a panic as failed (second form of K3) | `streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` (bound) | caught |
| Y6 | `read_streamed` reads on when the writer has failed | `streamed_reports_a_refused_append_without_waiting_out_its_deadline`, `streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` | caught |
| Z1 | `next_within` makes a new deadline timer at each poll | four `next_within` tests | caught |
| Z2 | `next_within`'s deadline is `within` less 1 ms | `given_an_item_due_1_ms_before_the_deadline_then_it_is_read`, `given_an_item_ready_exactly_at_the_deadline_then_it_is_read` | caught |

### X1 (class (a))

`Notify::notify_waiters` wakes only the tasks waiting at that moment and
stores no permit; `notify_one` stores one when no task waits, which is
what lib/pq's buffered `Notify` channel does with its `nil`. The store's
reader waits on `wake` only in `wait_for_wake_up`; while it is inside
`advance` at the moment of the reconnect, X1's wake is lost, and an event
whose `NOTIFY` was sent while the `LISTEN` connection was down is delivered
only at the reader's next 100 ms poll: the same effect as T18's L5 (class
(a)), in the case where the reader is busy at the reconnect. A careless
author could write `notify_waiters` to "wake the reader" without meaning
to. The new test passes because it is already waiting on `notified()`
when the reconnect happens, and the earlier wake test does the same.

Test needed: the wake of a reconnect is held until the reader waits. In
`given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again`,
after the clock passes the second 10 s, wait for one listening backend
(`listening(&client, &channel) == 1`), let the listener finish the
attempt (a sleep of 200 ms was enough here), and only then await
`wake.notified()` within `WAIT`. Checked in the scratch tree: with this
change the test passed 3 times out of 3 at 65afcb4 and failed 2 times out
of 2 with X1 ("the reconnect wakes the reader: Elapsed"). The diff of
that test change is in the appendix (TEST_held_wake).

### Y1 (class (c), not failing)

The join's deadline is moved from 2 s to 2.5 s while its message still
says 2 s. The hung-writer case takes 4.5 s, under `HUNG_WRITER_BOUND`
(5 s). Choosing a deadline inside the 1 s margin takes knowing the bound;
an increase to 3 s or more is refused (Y2, K4). A test that would refuse
it: run `streamed_reports_a_writer_whose_append_never_returns` on Tokio's
paused clock and check that the case ends at exactly 4 s of that clock.

## Class (c) variants that passed

- **Y1**: as above. Would be refused by the hung-writer case on a paused
  clock, timed to 4 s.
- **N3** (from T18): `next_within`'s deadline set to `within` plus 1 ms.
  Would be refused by an item due 1 ms after `within` on a paused clock
  that the deadline fires before (the existing
  `given_an_item_due_1_ms_after_the_deadline_then_it_panics` does not,
  as T18 found).

## Survivors

Class (a): X1.
Class (b), known and left on purpose: L4, M5, L6, S4, T1, S6, K5, S10.
Class (c), not failing: Y1, N3.

The slice refuses every wrong implementation it aimed at (M2, M3b, K1,
K3, K4, K6, N1). It fails on X1, a new class (a) variant of the reconnect
wake. Test needed: the X1 test above (the wake held for a reader that is
not yet waiting).

## Appendix: the diffs

The scratch tree's patches, as applied with `git apply` at 65afcb4.

### New wrong implementations

#### X1_reconnect_notify_waiters

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..aa06256 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,7 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
+        target.wake.notify_waiters();
     }
 }
 
```

#### X2_wake_at_connect_before_listen

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..53295c4 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -192,6 +192,7 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
             .connect(listener_config(&target.connector))
             .await
             .map_err(|error| Arc::new(error) as Failure)?;
+        target.wake.notify_one();
         let statement = listen_statement(notification_channel(&target.table_name));
         {
             let listen = client.batch_execute(&statement);
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..26d9316 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

#### X3_wake_after_failed_attempt

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..ac7e101 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -51,7 +51,7 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     loop {
         match attempt(target).await {
             Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Err(failure) => { (target.report)(Lapse::Reconnecting, failure); target.wake.notify_one(); }
         }
         target.clock.sleep(wait).await;
         wait = next_wait(wait);
```

#### X4_wake_before_each_attempt

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..cd27e04 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
@@ -49,6 +48,7 @@ pub(super) async fn keep<C: Clock>(
 async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     let mut wait = MIN_RECONNECT;
     loop {
+        target.wake.notify_one();
         match attempt(target).await {
             Ok(connected) => return connected,
             Err(failure) => (target.report)(Lapse::Reconnecting, failure),
```

#### X5_wake_in_attempt_after_listen

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..1834634 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -206,6 +206,7 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
                 }
             }
         }
+        target.wake.notify_one();
         Ok((client, messages))
     };
     // The attempt first, as `tokio::time::timeout` polls it: a reply ready
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..26d9316 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

#### Y1_join_2500ms

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..b7ba9af 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -87,7 +87,7 @@ impl Writer {
     async fn join(self) -> Written {
         match self {
             Self::Ended(written) => written,
-            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
+            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE + ITEM_DEADLINE / 4, task)
                 .await
                 .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
         }
```

#### Y2_join_4s

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..4995f9c 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -87,7 +87,7 @@ impl Writer {
     async fn join(self) -> Written {
         match self {
             Self::Ended(written) => written,
-            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
+            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE * 2, task)
                 .await
                 .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
         }
```

#### Y3_resume_writer_panic

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..fcd8136 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -44,7 +44,7 @@ pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
         let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE;
         let (read, failed) =
             read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
-        let appended = writer.join().await.expect("the writer does not panic");
+        let appended = writer.join().await.unwrap_or_else(|e| std::panic::resume_unwind(e.into_panic()));
         let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
         if let Some(error) = failed {
             panic!("the stream failed after {read:?}: {error}");
```

#### Y4_error_drops_read

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..ac13fb3 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(error)))) => return (Vec::new(), Some(error.to_string())),
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

#### Y5_panic_not_failure_alt

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..0899e63 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -73,7 +73,7 @@ impl Writer {
             return Poll::Pending;
         };
         let written = std::task::ready!(Pin::new(task).poll(context));
-        let failed = !matches!(written, Ok(Ok(_)));
+        let failed = matches!(written, Ok(Err(_)) | Err(_)) && !written.as_ref().is_err_and(JoinError::is_panic);
         *self = Self::Ended(written);
         if failed {
             Poll::Ready(())
```

#### Y6_reading_ignores_writer

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -108,7 +108,7 @@ async fn read_streamed<S: EventStore>(
         let next = poll_fn(|context| events.as_mut().poll_next(context));
         let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
         let step = poll_fn(|context| match writer.poll_failed(context) {
-            Poll::Ready(()) => Poll::Ready(None),
+            Poll::Ready(()) => next.as_mut().poll(context).map(Some),
             Poll::Pending => next.as_mut().poll(context).map(Some),
         });
         match step.await {
```

#### Z1_deadline_each_poll

```diff
diff --git a/crates/gotoes-testkit/src/next_within.rs b/crates/gotoes-testkit/src/next_within.rs
index a8caa4e..c6cc960 100644
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -84,7 +84,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
         let within = this.within;
         let deadline = this
             .deadline
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .insert(Box::pin(tokio::time::sleep(within)));
         let passed = deadline.as_mut().poll(context).is_ready();
         assert!(
             !passed,
```

#### Z2_deadline_minus_1ms

```diff
diff --git a/crates/gotoes-testkit/src/next_within.rs b/crates/gotoes-testkit/src/next_within.rs
index a8caa4e..dd32a90 100644
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -84,7 +84,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
         let within = this.within;
         let deadline = this
             .deadline
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within.saturating_sub(Duration::from_millis(1)))));
         let passed = deadline.as_mut().poll(context).is_ready();
         assert!(
             !passed,
```

### Test change that refuses X1

#### TEST_held_wake

```diff
diff --git a/crates/gotoes-postgres/src/database_tests/listener_tests.rs b/crates/gotoes-postgres/src/database_tests/listener_tests.rs
index c755256..f00ea60 100644
--- a/crates/gotoes-postgres/src/database_tests/listener_tests.rs
+++ b/crates/gotoes-postgres/src/database_tests/listener_tests.rs
@@ -214,6 +214,14 @@ async fn given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_
 
     proxy.set_mode(super::proxy_tests::Mode::Forward);
     clock.advance(interval);
+    tokio::time::timeout(WAIT, async {
+        while listening(&client, &channel).await != 1 {
+            tokio::time::sleep(Duration::from_millis(10)).await;
+        }
+    })
+    .await
+    .expect("listening again");
+    tokio::time::sleep(Duration::from_millis(200)).await;
     tokio::time::timeout(WAIT, wake.notified())
         .await
         .expect("the reconnect wakes the reader");
```

### Re-applied variants (as in reviews/T18/adversary.md)

#### M2_wake_before_reconnect

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..9f9a933 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -38,9 +38,9 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
+        target.wake.notify_one();
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

#### M3b_wake_at_loss_only

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..cabf2a6 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -30,6 +30,7 @@ pub(super) async fn keep<C: Clock>(
         };
         drop(client);
         (target.report)(Lapse::Lost, lost);
+        target.wake.notify_one();
         let lasted = target
             .clock
             .instant()
@@ -40,7 +41,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

#### M4_attempt_no_wake

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..e37101e 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -202,7 +202,7 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
                         replied.map_err(|error| Arc::new(error) as Failure)?;
                         break;
                     }
-                    message = next_message(&mut messages) => wake_or_fail(message, &target.wake)?,
+                    message = next_message(&mut messages) => wake_or_fail(message, &Notify::new())?,
                 }
             }
         }
```

#### M5_listen_connected_before

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..7c30f9e 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -157,9 +157,9 @@ impl Listener {
     /// so that stopping that task closes it: a failed attempt is returned,
     /// and an attempt that succeeded never returns.
     pub(crate) async fn listen<C: Clock>(target: Target<C>) -> Failure {
+        let connected_at = target.clock.instant();
         match attempt(&target).await {
             Ok((client, messages)) => {
-                let connected_at = target.clock.instant();
                 match keep(target, client, messages, connected_at).await {}
             }
             Err(failure) => failure,
```

#### M6_notice_fails

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..0f62318 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -237,7 +237,7 @@ fn wake_or_fail(
             wake.notify_one();
             Ok(())
         }
-        Some(Ok(_)) => Ok(()),
+        Some(Ok(_)) => Err(Arc::new(Ended)),
         Some(Err(error)) => Err(Arc::new(error)),
         None => Err(Arc::new(Ended)),
     }
```

#### K1_error_debug

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..206febc 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(error)))) => return (read, Some(format!("{error:?}"))),
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

#### K3_panic_not_failure

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..7c69762 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -73,7 +73,7 @@ impl Writer {
             return Poll::Pending;
         };
         let written = std::task::ready!(Pin::new(task).poll(context));
-        let failed = !matches!(written, Ok(Ok(_)));
+        let failed = matches!(written, Ok(Err(_)));
         *self = Self::Ended(written);
         if failed {
             Poll::Ready(())
```

#### K4_join_5s

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..c53c67d 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -87,7 +87,7 @@ impl Writer {
     async fn join(self) -> Written {
         match self {
             Self::Ended(written) => written,
-            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
+            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE * 3, task)
                 .await
                 .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
         }
```

#### K5_no_gap

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..59d92c7 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -131,7 +131,6 @@ async fn write_streamed<S: EventStore>(store: Arc<S>) -> Result<Vec<Seq>, String
         let params = test_event(&id, "streaming-test", &aggregate, json!({}));
         let seq = store.add_event(params).await;
         appended.push(seq.map_err(|error| format!("append {id}: {error}"))?);
-        tokio::time::sleep(STREAM_WRITER_GAP).await;
     }
     Ok(appended)
 }
```

#### K6_error_names_nothing

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..58d8cae 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(error)))) => return (read, Some(String::new())),
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

#### L1_no_update_connected_at

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -39,7 +39,6 @@ pub(super) async fn keep<C: Clock>(
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
         (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
         target.wake.notify_one();
     }
 }
```

#### L2_no_doubling

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -54,7 +54,6 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
             Err(failure) => (target.report)(Lapse::Reconnecting, failure),
         }
         target.clock.sleep(wait).await;
-        wait = next_wait(wait);
     }
 }
 
```

#### L4_connected_at_before_attempt

```diff
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -144,8 +144,8 @@ impl Listener {
     where
         C: Clock + Clone + 'static,
     {
-        let (client, messages) = attempt(&target).await?;
         let connected_at = target.clock.instant();
+        let (client, messages) = attempt(&target).await?;
         let task =
             tokio::spawn(
                 async move { match keep(target, client, messages, connected_at).await {} },
```

#### L5_no_wake_on_reconnect

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

#### L6_unbiased

```diff
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -211,7 +211,6 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
     // The attempt first, as `tokio::time::timeout` polls it: a reply ready
     // when the deadline ends is taken.
     tokio::select! {
-        biased;
         connected = connecting => connected,
         () = target.clock.sleep(ATTEMPT_DEADLINE) => Err(Arc::new(NoReply)),
     }
```

#### L8_sleep_before_report

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -51,9 +51,8 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     loop {
         match attempt(target).await {
             Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Err(failure) => { target.clock.sleep(wait).await; (target.report)(Lapse::Reconnecting, failure) }
         }
-        target.clock.sleep(wait).await;
         wait = next_wait(wait);
     }
 }
```

#### L10_unsaturating_sub

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -36,7 +36,7 @@ pub(super) async fn keep<C: Clock>(
             .saturating_duration_since(connected_at);
         target
             .clock
-            .sleep(MIN_RECONNECT.saturating_sub(lasted))
+            .sleep(MIN_RECONNECT - lasted)
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
```

#### L11_connected_at_before_reconnect

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -38,8 +38,8 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
-        (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
+        (client, messages) = reconnect(&target).await;
         target.wake.notify_one();
     }
 }
```

#### L12_no_reconnecting_report

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -51,7 +51,7 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     loop {
         match attempt(target).await {
             Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Err(_failure) => {}
         }
         target.clock.sleep(wait).await;
         wait = next_wait(wait);
```

#### R12_locked_panics

```diff
--- a/crates/gotoes-postgres/src/sync.rs
+++ b/crates/gotoes-postgres/src/sync.rs
@@ -9,5 +9,5 @@ use std::sync::{Mutex, MutexGuard, PoisonError};
 /// handler runs: a panic there is caught and the store goes on (founder
 /// decision 72), and the callback is called again as it stands.
 pub(crate) fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
-    mutex.lock().unwrap_or_else(PoisonError::into_inner)
+    mutex.lock().unwrap_or_else(|e| panic!("{e}"))
 }
```

#### N1_deadline_first

```diff
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -78,14 +78,14 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
 
     fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
         let this = &mut *self;
-        if let Poll::Ready(item) = Pin::new(&mut *this.stream).poll_next(context) {
-            return Poll::Ready(item);
-        }
         let within = this.within;
         let deadline = this
             .deadline
             .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
         let passed = deadline.as_mut().poll(context).is_ready();
+        if !passed { if let Poll::Ready(item) = Pin::new(&mut *this.stream).poll_next(context) {
+            return Poll::Ready(item);
+        } }
         assert!(
             !passed,
             "no item of the stream within {within:?}, read at {}",
```

#### N3_deadline_plus

```diff
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -84,7 +84,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
         let within = this.within;
         let deadline = this
             .deadline
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within + Duration::from_millis(1))));
         let passed = deadline.as_mut().poll(context).is_ready();
         assert!(
             !passed,
```

#### S1_error_breaks

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(_error)))) => break,
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

#### S2_error_skipped

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(_error)))) => continue,
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

#### S4_per_item_deadline

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -105,7 +105,7 @@ async fn read_streamed<S: EventStore>(
     let mut read = Vec::new();
     while read.len() < 3 {
         let next = poll_fn(|context| events.as_mut().poll_next(context));
-        let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
+        let _ = reading_ends; let mut next = pin!(tokio::time::timeout(ITEM_DEADLINE, next));
         let step = poll_fn(|context| match writer.poll_failed(context) {
             Poll::Ready(()) => Poll::Ready(None),
             Poll::Pending => next.as_mut().poll(context).map(Some),
```

#### S5_failed_any_end

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -73,7 +73,7 @@ impl Writer {
             return Poll::Pending;
         };
         let written = std::task::ready!(Pin::new(task).poll(context));
-        let failed = !matches!(written, Ok(Ok(_)));
+        let failed = true;
         *self = Self::Ended(written);
         if failed {
             Poll::Ready(())
```

#### S6_no_writer_start

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -123,7 +123,6 @@ async fn read_streamed<S: EventStore>(
 /// appends three events 10 ms apart. The sequences appended, or the first
 /// refusal.
 async fn write_streamed<S: EventStore>(store: Arc<S>) -> Result<Vec<Seq>, String> {
-    tokio::time::sleep(STREAM_WRITER_START).await;
     let mut appended = Vec::new();
     for index in 0..3 {
         let id = format!("stream-event-{index}");
```

#### S7_reading_ends_long

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -41,7 +41,7 @@ pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
             .with_delivery(Delivery::Live);
         let mut events = open(&*store, filters, options).await;
         let mut writer = Writer::Running(tokio::spawn(write_streamed(Arc::clone(&store))));
-        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE;
+        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE * 4;
         let (read, failed) =
             read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
         let appended = writer.join().await.expect("the writer does not panic");
```

#### S8_join_no_deadline

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -87,9 +87,7 @@ impl Writer {
     async fn join(self) -> Written {
         match self {
             Self::Ended(written) => written,
-            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
-                .await
-                .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
+            Self::Running(task) => task.await,
         }
     }
 }
```

#### S10_stream_error_first

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -45,10 +45,10 @@ pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
         let (read, failed) =
             read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
         let appended = writer.join().await.expect("the writer does not panic");
-        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
         if let Some(error) = failed {
             panic!("the stream failed after {read:?}: {error}");
         }
+        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
         assert_eq!(read, appended, "the sequences delivered");
     })
     .await;
```

#### T1_read_events_ignores_within

```diff
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -214,7 +214,7 @@ pub(crate) async fn read_events<S: EventStore>(
 ) -> Vec<Event> {
     let mut events = open(store, filters, options).await;
     let mut read = Vec::new();
-    while let Some(item) = next_within(&mut events, within).await {
+    let _ = within; while let Some(item) = next_within(&mut events, DEADLINE).await {
         match item {
             Ok(item) => read.push(item.event),
             Err(error) => {
```

#### M1_lost_report_after_sleep

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..66f0f72 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -29,7 +29,6 @@ pub(super) async fn keep<C: Clock>(
             }
         };
         drop(client);
-        (target.report)(Lapse::Lost, lost);
         let lasted = target
             .clock
             .instant()
@@ -38,6 +37,7 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
+        (target.report)(Lapse::Lost, lost);
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
         target.wake.notify_one();
```

#### M7_cap_max_off

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..c1653c5 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -61,5 +61,5 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
 /// The wait after a failed attempt that followed a wait of `wait`: twice
 /// as long, at most [`MAX_RECONNECT`]. lib/pq's doubling.
 pub(super) fn next_wait(wait: Duration) -> Duration {
-    (wait * 2).min(MAX_RECONNECT)
+    (wait * 2).min(MAX_RECONNECT * 2)
 }
```

#### K2_read_le3

```diff
diff --git a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
index 6d2c0d5..f7d305d 100644
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -103,7 +103,7 @@ async fn read_streamed<S: EventStore>(
     reading_ends: tokio::time::Instant,
 ) -> (Vec<Seq>, Option<String>) {
     let mut read = Vec::new();
-    while read.len() < 3 {
+    while read.len() <= 3 {
         let next = poll_fn(|context| events.as_mut().poll_next(context));
         let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
         let step = poll_fn(|context| match writer.poll_failed(context) {
```

#### K7_read_events_error_break

```diff
diff --git a/crates/gotoes-testkit/src/contract/support.rs b/crates/gotoes-testkit/src/contract/support.rs
index 3c73c03..db12ad4 100644
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -217,7 +217,8 @@ pub(crate) async fn read_events<S: EventStore>(
     while let Some(item) = next_within(&mut events, within).await {
         match item {
             Ok(item) => read.push(item.event),
-            Err(error) => {
+            Err(_) => break,
+            Err(error) if false => {
                 let ids: Vec<_> = read.iter().map(|event| &event.metadata.id).collect();
                 panic!("a historical read failed after {ids:?}: {error}")
             }
```

#### K8_read_events_error_continue

```diff
diff --git a/crates/gotoes-testkit/src/contract/support.rs b/crates/gotoes-testkit/src/contract/support.rs
index 3c73c03..2fad0be 100644
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -217,7 +217,8 @@ pub(crate) async fn read_events<S: EventStore>(
     while let Some(item) = next_within(&mut events, within).await {
         match item {
             Ok(item) => read.push(item.event),
-            Err(error) => {
+            Err(_) => continue,
+            Err(error) if false => {
                 let ids: Vec<_> = read.iter().map(|event| &event.metadata.id).collect();
                 panic!("a historical read failed after {ids:?}: {error}")
             }
```

#### K9_nw_none_on_deadline

```diff
diff --git a/crates/gotoes-testkit/src/next_within.rs b/crates/gotoes-testkit/src/next_within.rs
index a8caa4e..7b0d2d9 100644
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -86,6 +86,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
             .deadline
             .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
         let passed = deadline.as_mut().poll(context).is_ready();
+        if passed { return Poll::Ready(None); }
         assert!(
             !passed,
             "no item of the stream within {within:?}, read at {}",
```

#### K10_nw_sleep_until_first_call

```diff
diff --git a/crates/gotoes-testkit/src/next_within.rs b/crates/gotoes-testkit/src/next_within.rs
index a8caa4e..2dc478f 100644
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -58,7 +58,7 @@ where
         stream,
         within,
         caller: Location::caller(),
-        deadline: None,
+        deadline: Some(Box::pin(tokio::time::sleep(within))),
     }
 }
 
```
