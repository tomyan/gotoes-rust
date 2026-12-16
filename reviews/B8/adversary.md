Commit: a7e3dc98de50c40aec91cc399c95e77299a51b5a
Verdict: fail

# Slice B8: test adversary, round 1

Reviewed: `a7e3dc98de50c40aec91cc399c95e77299a51b5a` (branch `slice-B8`), against the base `ec64ed49f91b338b553e3231affe551686352165`. Each wrong implementation was built in a scratch worktree (`git worktree add` under the scratch directory), with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`, and run under `timeout 600 cargo nextest run -p <crate> --no-fail-fast`. The whole crate's suite was run for the client and dev-server variants. For the PostgreSQL variants the run was the three changed tests, with a filter, and for P1 and P4 every `live_tests` test as well. At the slice commit, before any edit: `gotoes-client` 218 of 218 passed, `gotoes-dev-server` 29 of 29, and the three PostgreSQL tests 3 of 3.

Two class (a) or (b) variants passed: A5, class (a), and D3, class (b). The verdict is therefore `fail`.

## Survivors that fail the slice

### A5, class (a): the error of an event frame read before the start frame has an empty body

```diff
--- a/crates/gotoes-client/src/stream/live/start.rs
+++ b/crates/gotoes-client/src/stream/live/start.rs
@@ -84,6 +84,6 @@ impl Live {
     pub(super) fn event_before_start(&self, data: &str) -> Step {
         let problem = "an event frame before the connection's start frame";
-        ControlFlow::Break(Some(Err(self.malformed(problem, data))))
+        ControlFlow::Break(Some(Err(self.malformed(problem, ""))))
     }
```

Result: all 218 tests pass. Slice B8's TIDY.md entry (item 1) says the error carries "its body the frame's `data`", and `ResponseError::body()` is public. No live-stream test reads `body()` of a malformed-frame error, either for the new error or for the event-frame errors that were already there.

Why class (a): the arm above it, `start_frame`, calls `self.malformed(problem, "")`, so an author copying that call would write this variant without meaning to. The input is realistic. MAPPING.md records that Go's `sse` handler sends no start frame, so a client connected to a Go server, or to anything else outside section 7, gets this error on every stream. The body is what an application logs to find out which frame the server sent.

Test that would refuse it: in `live_start.rs`, `given_an_event_frame_before_the_first_start_frame_then_it_is_a_response_error_and_no_reconnect` and `given_an_event_frame_before_the_start_frame_of_a_reconnect_then_it_is_a_response_error_and_no_reconnect` should also assert `response.body()` equals the `data` of the event frame sent (the `event_object` of `event(1)`, or of `event(4)` or `event(6)` on a reconnect).

### D3, class (b): the signal thread returns once the receiver is gone, before any signal was forwarded

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -160,6 +160,8 @@ async fn listen_for_signals(
             crate::report("gotoes-dev-server: a second signal: exiting at once");
             std::process::exit(1);
         }
-        let _ = forward.send(());
+        if forward.send(()).is_err() {
+            return;
+        }
     }
```

Result: all 29 tests pass. This is another form of T20's D7l: the thread stops when the receiver has been dropped. The new D7l test drops the receiver only after the first signal has been forwarded. When the second signal comes, `count > 0` makes the thread exit the process before `send` is reached, so the early `return` never runs.

The variant differs only after `serve_until_signal` returns `Ended::Failed`, that is, when serving stopped before any signal. The receiver is then dropped and `close_after` runs. In that state:
- At the slice commit, the first signal is dropped, because `send` fails, and the second exits the process with status 1, as the doc of `os_signals` says ("a second exits the process at once with status 1, whatever step the shutdown is at").
- With the variant, the first signal ends the thread. Every later SIGINT or SIGTERM is then caught and dropped, so no signal ends the process.

Why class (b): the effect is limited to two signals arriving during the few milliseconds of `close_after` after a serving failure. This is the same window in which T20 classed D7l as (b). The `if send().is_err() { return }` form is a common idiom for a forwarding loop, so it is not class (c).

Test that would refuse it (checked: it passes at the slice commit and fails with D3, "the child did not exit within 2s"):

```rust
// Child: listens, drops the receiver before any signal (as after a
// serving failure), then waits.
#[test]
#[expect(clippy::print_stdout, reason = "the child process tells its parent on standard output how far it is")]
fn signals_dropped_alone() {
    if std::env::var_os(SIGNALS_ALONE).is_none() {
        return;
    }
    let signals = super::os_signals().expect("the signals are listened for");
    drop(signals);
    println!("listening");
    std::thread::sleep(STEP + Duration::from_secs(1));
}

#[test]
fn given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1() {
    let mut alone = Alone::start("signals_dropped_alone");
    alone.said("listening");
    alone.signal("TERM");
    std::thread::sleep(Duration::from_millis(200)); // the first is taken before the second is sent
    alone.signal("INT");
    let (status, stderr) = alone.exited();
    assert_eq!(status.code(), Some(1), "{status}; {stderr}");
    assert!(stderr.contains("gotoes-dev-server: a second signal: exiting at once"), "{stderr}");
}
```

The 200 ms sleep is an assumption that the signal thread takes the first signal within that time, and the test would have to say where the number comes from. The test could avoid the sleep by having the thread report each signal, but that would be a change to library code, which this review does not make.

## Class (c) variants that passed (do not fail the slice)

### D4, class (c): SIGINT is listened for only after `os_signals` has returned

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -141,9 +141,7 @@ async fn listen_for_signals(
-    let listened = signal(SignalKind::interrupt())
-        .and_then(|interrupt| Ok((interrupt, signal(SignalKind::terminate())?)));
-    let (mut interrupt, mut terminate) = match listened {
+    let mut terminate = match signal(SignalKind::terminate()) {
         Ok(signals) => signals,
         Err(error) => {
             let _ = ready.send(Err(error));
@@ -151,6 +149,7 @@ async fn listen_for_signals(
     };
     let _ = ready.send(Ok(()));
+    let Ok(mut interrupt) = signal(SignalKind::interrupt()) else { return };
```

Result: all 29 tests pass. The new D7f test raises only SIGTERM, so it cannot see that SIGINT is listened for after `ready` is sent. With the variant, a SIGINT in that window of microseconds ends the process, and a failure to listen for SIGINT is never reported.

Why class (c): an author has to split the two listens and place `ready.send` between them, and has to choose the signal the test does not raise. Nobody writes that by accident.

Test that would refuse it: D7f's test, run for SIGINT as well as SIGTERM, in principle. In practice, changing the child to raise SIGINT did not refuse the variant in 3 runs out of 3: the signal thread listens for SIGINT before the main thread's `raise` runs. No reliable test was found.

## Not wrong, or no different in effect

- **A9 (not observable):** the event frame's own reset of the wait put back (`self.delay = FIRST_WAIT;` in `event`). It passes. Since an event frame now always follows a start frame, which resets the wait, the extra reset changes nothing. This confirms TIDY.md "2026-12-16, slice B8" item 1 (b).
- **A10 (not wrong):** the check that the start frame was read moved into `event()`, after the id checks (the diff is in the scratch logs). It passes. An event frame that has two faults, sent before the start frame and also with an id that is not a sequence or not above the last id, is reported with the id problem instead of "an event frame before the connection's start frame". The result is still `Error::Response`, the client still does not reconnect, and both problems are true. Neither decision 83 nor section 7 says which fault is named first, so I do not count it as wrong.

## Attempts refused

### Behaviour 1: the client's live stream (decision 83)

| Variant | Change | Refused by |
|---|---|---|
| A1 | the event-before-start check only before the first start frame (`self.start == FirstStart::Unread`), not on a reconnect | `live_start::given_an_event_frame_before_the_start_frame_of_a_reconnect_…`, `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_then_no_further_connection_is_made` |
| A2 | the check only when no `Last-Event-ID` is held (`&& self.last_id.is_none()`) | the same two tests |
| A3 | the check only when a `Last-Event-ID` is held (`&& self.last_id.is_some()`) | `given_a_first_frame_that_is_not_a_start_frame_…`, `given_an_event_frame_before_the_first_start_frame_…`, `given_an_event_frame_before_the_start_frame_of_a_reconnect_…` |
| A4 | `self.started = false` removed from `connect` | 20 tests, the decision 83 reconnect test among them |
| A13 | `self.started = false` only on a reconnect that sends `Last-Event-ID` | `given_an_event_frame_before_the_start_frame_of_a_reconnect_…` (case 4, after an empty start frame) and three `live_empty_start` tests |
| A7 | the removed "last id received" wording kept for a mismatched start frame with an id | `live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error` |
| A7b | the same for an empty id | `live_empty_start::given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error` |
| A8 | the start frame's reset of the wait removed | `given_reconnects_that_send_only_a_start_frame_…`, `given_reconnects_after_frames_with_an_id_…`, `given_reconnects_that_send_only_an_empty_start_frame_…` |

Diffs of A1 to A4, A7, A7b, A8 and A13:

```diff
-            Frame::Event { data, .. } if !self.started => self.event_before_start(&data),
+            Frame::Event { data, .. } if self.start == FirstStart::Unread => self.event_before_start(&data),   // A1
+            Frame::Event { data, .. } if !self.started && self.last_id.is_none() => self.event_before_start(&data), // A2
+            Frame::Event { data, .. } if !self.started && self.last_id.is_some() => self.event_before_start(&data), // A3
```
```diff
     async fn connect(&mut self) -> Result<Connection, Interruption> {
-        self.started = false;                    // A4 (A13: moved inside `if let Some(id) = self.last_id`)
```
```diff
-                    format!("a start frame whose id {id} is not the Last-Event-ID sent, {last}")
+                    format!("a start frame whose id {id} is not the last id received, {last}")   // A7 (A7b: the empty-id arm)
```
```diff
-        self.delay = FIRST_WAIT;                  // A8, in start_frame
         ControlFlow::Continue(())
```

The decision 83 behaviour of not reconnecting needs no separate attempt. `QueryStream::poll_next` turns any error item into `State::Failed`, so the stream ends after it. A variant that reconnects in `open` is refused by `server.received().len() == 1` in the first-connection test.

### Behaviour 2: the dev server's signal thread

| Variant | Change | Refused by |
|---|---|---|
| D1 (T20 D7l) | `() = forward.closed() => return,` in the `select!` | `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` ("the child did not exit") |
| D2 (T20 D7f) | `drop(listening);` in place of waiting for `ready` | `given_a_signal_raised_as_soon_as_os_signals_returns_then_it_reaches_the_receiver` and the second-signal test |

### Behaviour 3: the three PostgreSQL tests that now run their cases at once

I read the three tests' diffs (commit `7199755`):
- The cancel-deadline test and the not-ready test now run each case in a function of its own. Each case still has its own table, store, pool, proxy and clock, and keeps every assertion, deadline and window unchanged.
- The unreachable test now opens its three streams at the same time on one store and checks `(true, true, true)`. Each stream is still watched for the whole `WINDOW`. Two things change:
  - The streams now overlap. Before, each stream was opened after the previous one had been dropped.
  - The whole run now covers 300 ms instead of 900 ms of real time.

  I looked for a defect that only the sequential form could catch: a waiter that is dropped and leaves state behind. `SharedReader::await_ready` waits on two `watch` channels and changes nothing, and the store uses a `ManualClock`, so its back-off does not depend on real time. I found no such defect.

| Variant | Change | Concurrent form | Sequential form (base test files) |
|---|---|---|---|
| P2 | the cancel request not sent (`drop(request)`) | refused by the cancel-deadline test | not run, since the concurrent form refuses it |
| P3 | the connection not discarded (`let held = connection;`) | refused by the cancel-deadline test | not run, for the same reason |
| P1 | `resolve` does not wait for the reader (`await_ready` removed) | passes the 3 tests | passes the 3 tests as well |
| P4 | `await_ready` returns at once | passes the 3 tests | passes the 3 tests as well |

P1 and P4 pass both forms in the same way, so the change to concurrent runs did not weaken anything here. Both are refused elsewhere in the suite: by `reported_start_tests::given_a_reader_not_ready_then_now_and_after_seq_report_at_once_and_latest_n_waits` and by `not_ready_tests::given_the_readers_deferred_start_waiting_for_its_listen_connection_then_a_stream_reads_nothing_until_it_is_ready`.

No assertion in the three tests is weaker than in their sequential form.

## Summary

| Variant | Class | Test that would refuse it |
|---|---|---|
| A5 | (a) | assert `response.body()` is the event frame's `data` in the two decision 83 tests in `live_start.rs` |
| D3 | (b) | a child that drops its receiver before any signal; two signals then exit it with status 1 (above) |
| D4 | (c) | D7f's test for SIGINT as well, which did not refuse it in 3 runs; none reliable found |
