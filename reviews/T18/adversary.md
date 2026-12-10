Commit: d16b4f5f122566fb2e543008dfa983f12bd18b2b
Verdict: capped

# Test adversary review, slice T18, round 2

Base 47f3c5b, commit d16b4f5. Round 1 was at 73e849d. Go reference
gotoesdev/gotoes at d9c89c7.

Between 73e849d and d16b4f5 only tests changed, so every round-1 diff
applied to the library code unchanged. The review was done in a scratch
worktree with its own target directory (`CARGO_BUILD_JOBS=4`). Each wrong
implementation was applied to library code alone and the whole crate's
suite was run (`timeout 300 cargo nextest run -p gotoes-postgres
--no-fail-fast`, 960 tests; `-p gotoes-testkit`, 207 tests); every file
was restored after each run. All tests passed at d16b4f5 before any
change. The diffs are in the appendix.

## 1. Round-1 survivors, re-applied

| ID | Class in round 1 | Now caught by | Result |
|----|------------------|---------------|--------|
| L1 | (a) | `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` | refused |
| L2 | (a) | `listener_reconnect_tests::given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` | refused |
| L5 | (a) | `listener_tests::given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken` | refused |
| L8 | (a) | `listener_reconnect_tests::given_a_failed_reconnect_attempt_then_the_loss_and_the_attempt_are_reported_before_the_back_off_ends` | refused |
| L10 | (a) | `listener_reconnect_tests::given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once` | refused |
| L11 | (a) | `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_..._6_s_later` | refused |
| L12 | (a) | `listener_reconnect_tests::given_a_failed_reconnect_attempt_then_the_loss_and_the_attempt_are_reported_before_the_back_off_ends` | refused |
| R12 | (a) | `handler::tests::given_a_handler_that_panicked_then_it_is_called_again` | refused |
| S1 | (a) | `fault_tests::streamed_reports_a_stream_error_between_events` | refused |
| S2 | (a) | `fault_tests::streamed_reports_a_stream_error_between_events` | refused |
| S5 | (a) | `fault_tests::streamed_keeps_a_store_that_delivers_after_the_writer_ends` | refused |
| S8 | (a) | `fault_tests::streamed_reports_a_writer_whose_append_never_returns` (nextest's 10 s timeout) | refused |
| L4 | (b) | none | passes |
| L6 | (b) | none | passes |
| N1 | (b) | none | passes |
| S4 | (b) | none | passes |
| S6 | (b) | none | passes |
| S7 | (b) | `fault_tests::streamed_reports_a_writer_whose_append_never_returns` (nextest's 10 s timeout: an 8 s reading and the 2 s join) | refused |
| S10 | (b) | none | passes |
| T1 | (b) | none | passes |
| N3 | (c) | none | passes |

Every round-1 class (a) survivor is now refused. S8 and S7 are refused
only by nextest's 10 s slow-timeout ending the test, not by an assertion;
that is a refusal, but the test does not say why it failed.

The round-1 class (b) survivors L4, L6, N1, S4, S6, S10 and T1 still pass;
no test was added for them. The tests that would refuse them are as round
1 gave them:

- **L4**: an opening attempt held for 5 s on the store's clock (freeze the
  `LISTEN`, move the clock 5 s, release), then the connection lost at
  once; the reconnect asks for a 10 s sleep, not 5 s.
- **L6**: on a `ManualClock`, the `LISTEN` reply held until the clock
  reaches exactly 20 s and released in the same step; the attempt
  succeeds.
- **N1**: on the paused clock, an item due exactly at `within` is read
  (`Some(7)`, not a panic).
- **S4, T1**: on Tokio's paused clock, a faulty store whose delivery is
  delayed by 1.5 s per item (S4) or 2.5 s in all (T1) is refused by
  `streamed` / `namespace_query`.
- **S6**: a faulty store whose live stream returns only what was stored at
  its first poll, and is never woken by an append, is refused by
  `streamed`.
- **S10**: a faulty store that refuses `stream-event-1` and yields an error
  on the live stream; the failure names the append.

## 2. New wrong implementations

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| M1 | `keep`: the loss is reported after the reconnect interval's sleep | `listener_tests::given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open`, `failure_tests::given_the_listener_connection_is_terminated_...` | caught |
| M2 | `keep`: the reader is woken before `reconnect`, not after it | none | (a) |
| M3b | `keep`: the reader is woken at the loss, not after the reconnect | none | (a) |
| M5 | `listen` (the store's path, `store/run.rs`): `connected_at` read before the attempt (L4 in `listen`) | none | (b) |
| M7 | `next_wait` caps at 2 min, not 1 min | `listener::tests::the_wait_after_a_failed_attempt_doubles_up_to_a_minute`, `given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` | caught |
| K1 | `read_streamed`: the stream's error is recorded as its `Debug` text | none | (a) |
| K2 | `read_streamed`: `while read.len() <= 3` | `streamed_on_a_store_that_keeps_it_ends_at_the_third_event` | caught |
| K3 | `Writer::poll_failed`: a panicked writer is not taken as failed | none | (b) |
| K4 | `Writer::join`: waits 6 s, and its message still says 2 s | none | (b) |
| K5 | `write_streamed`: no 10 ms sleep between appends | none | (b) |
| K6 | `read_streamed`: the stream's error is recorded as empty text | none | (a) |
| K7 | `read_events`: an error item ends the read with no failure | `namespace_query_refuses_an_error_at_the_end` | caught |
| K8 | `read_events`: an error item is skipped | `namespace_query_refuses_an_error_at_the_end` | caught |
| K9 | `next_within`: gives `None` at the deadline, not a panic | 4 `next_within` tests | caught |
| K10 | `next_within`: the timer is made at the call, not the first poll | `given_a_read_made_before_it_is_awaited_then_the_deadline_counts_from_the_await` | caught |

Outside the slice's changes (both are in code this slice did not change,
`attempt`'s inner loop and `wake_or_fail`; listed for information, not
counted in the verdict):

| ID | Wrong implementation | Caught by |
|----|----------------------|-----------|
| M4 | `attempt`: a notification that arrives during the attempt does not wake the reader | none |
| M6 | `wake_or_fail`: a notice ends the connection as a failure | none |

What each new survivor changes:

- **M2 and M3b** (class (a)): the reconnect still gives one wake, but at
  the wrong time. With M2 the reader is woken when the reconnect interval
  ends and before the first attempt; with M3b it is woken at the loss. In
  both, the reader reads before the new `LISTEN` is in place, so an event
  appended after that read and before the reconnect (with an outage, for
  the whole of the outage) is delivered only at the reader's next 100 ms
  poll, as with round 1's L5. The new wake test passes because `Notify`
  keeps the permit of a wake given early. Test needed: in
  `given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken`,
  refuse the first attempt (proxy `Mode::Refuse`), pass the 10 s interval,
  and check that no wake has come (`notified()` polled once, pending);
  then forward again, pass the 10 s back-off, wait for one listening
  backend, and only then the wake comes. Alternatively, an event appended
  between the loss and the reconnect is delivered by a live stream while
  the reader's poll cannot fire.
- **K1 and K6** (class (a)): a store whose live stream yields an error is
  still refused, but the failure no longer gives the error as its
  `Display` text (K1, the `Debug` form) or gives none at all (K6). The new
  test checks only the prefix `the stream failed after [`. Test needed:
  `streamed_reports_a_stream_error_between_events` asserts the whole
  failure, ending with the faulty store's error text.
- **M5** (class (b)): L4 in `Listener::listen`, the path the store itself
  uses (`store/run.rs`). Same effect and the same test as L4, run through
  a started store.
- **K3** (class (b)): a store whose `add_event` panics is still refused
  with `the writer does not panic`, but only after the 2 s reading, not at
  once. Test needed: a faulty store whose append panics is refused by
  `streamed` within a bound well under 2 s (as
  `streamed_reports_a_refused_append_without_waiting_out_its_deadline`).
- **K4** (class (b)): moves the join's 2 s deadline to 6 s while the
  message still says 2 s; the hang test passes in 8 s, under nextest's
  10 s. Test needed: `streamed_reports_a_writer_whose_append_never_returns`
  run on Tokio's paused clock, or with a bound on how long it took (under
  5 s).
- **K5** (class (b)): as S6, the writer no longer spaces its appends, so the
  case no longer shows that each append wakes a waiting reader. Test
  needed: S6's (a store whose live stream is not woken by an append is
  refused).

## Class (c) variants that passed

- **N3**: `next_within`'s timer is `within + 1 ms`. Unchanged from round 1;
  it passes `given_an_item_due_1_ms_after_the_deadline_then_it_panics` only
  because it knows the test's 1 ms. A test that would refuse it: N1's test
  (an item due exactly at `within` is read) together with an item due
  1 ms after a deadline that is not a whole second.

## Survivors

Class (a): M2, M3b, K1, K6.
Class (b): L4, L6, N1, S4, S6, S10, T1, M5, K3, K4, K5.
Class (c), not failing: N3.

This is round 2, so the verdict is `capped`.

## Entries for TIDY.md

- `reviews/T18/adversary.md` M2, class (a): `keep` wakes the reader before
  the reconnect. Test: the reconnect wake test with a refused first
  attempt; no wake before the reconnect's `LISTEN` is in place.
- `reviews/T18/adversary.md` M3b, class (a): `keep` wakes the reader at the
  loss. Test: the same as M2.
- `reviews/T18/adversary.md` K1, class (a): `read_streamed` records the
  stream error's `Debug` text. Test: `streamed_reports_a_stream_error_between_events`
  asserts the whole failure text.
- `reviews/T18/adversary.md` K6, class (a): `read_streamed` records no
  error text. Test: the same as K1.
- `reviews/T18/adversary.md` L4, class (b): `open` reads `connected_at`
  before the attempt. Test: an opening attempt held 5 s on the clock,
  then lost at once; the reconnect asks for 10 s.
- `reviews/T18/adversary.md` M5, class (b): `listen` reads `connected_at`
  before the attempt. Test: L4's, through a started store.
- `reviews/T18/adversary.md` L6, class (b): `attempt` without `biased;`.
  Test: a `LISTEN` reply released at exactly 20 s on a `ManualClock`; the
  attempt succeeds.
- `reviews/T18/adversary.md` N1, class (b): `next_within` checks the
  deadline before the stream. Test: on the paused clock, an item due
  exactly at `within` is read.
- `reviews/T18/adversary.md` S4, class (b): `read_streamed` has a 2 s
  deadline per item. Test: a store delaying each delivery 1.5 s is refused
  by `streamed` (paused clock).
- `reviews/T18/adversary.md` T1, class (b): `read_events` ignores `within`.
  Test: a store delaying delivery 2.5 s is refused by `namespace_query`
  (paused clock).
- `reviews/T18/adversary.md` S6, class (b): `write_streamed` without its
  50 ms start. Test: a store whose live stream is never woken by an append
  is refused by `streamed`.
- `reviews/T18/adversary.md` K5, class (b): `write_streamed` without its
  10 ms gaps. Test: the same as S6.
- `reviews/T18/adversary.md` S10, class (b): `streamed` reports the stream
  error before a refused append. Test: a store that refuses
  `stream-event-1` and yields a stream error; the failure names the
  append.
- `reviews/T18/adversary.md` K3, class (b): a panicked writer does not end
  the reading. Test: a store whose append panics is refused by `streamed`
  well within 2 s.
- `reviews/T18/adversary.md` K4, class (b): the join waits longer than the
  2 s its message names. Test: the hang test bounded in time or on the
  paused clock.

## Appendix: the diffs

### New wrong implementations

### M2_wake_before_reconnect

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

### M3b_wake_at_loss_only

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

### M4_attempt_no_wake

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

### M5_listen_connected_before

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

### M6_notice_fails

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

### K1_error_debug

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

### K3_panic_not_failure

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

### K4_join_5s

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

### K5_no_gap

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

### K6_error_names_nothing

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

### Re-applied round-1 survivors and other attempts

### L1_no_update_connected_at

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

### L2_no_doubling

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

### L4_connected_at_before_attempt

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

### L5_no_wake_on_reconnect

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

### L6_unbiased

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

### L8_sleep_before_report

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

### L10_unsaturating_sub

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

### L11_connected_at_before_reconnect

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

### L12_no_reconnecting_report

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

### R12_locked_panics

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

### N1_deadline_first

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

### N3_deadline_plus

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

### S1_error_breaks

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

### S2_error_skipped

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

### S4_per_item_deadline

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

### S5_failed_any_end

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

### S6_no_writer_start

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

### S7_reading_ends_long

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

### S8_join_no_deadline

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

### S10_stream_error_first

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

### T1_read_events_ignores_within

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

### M1_lost_report_after_sleep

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

### M7_cap_max_off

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

### K2_read_le3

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

### K7_read_events_error_break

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

### K8_read_events_error_continue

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

### K9_nw_none_on_deadline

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

### K10_nw_sleep_until_first_call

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

