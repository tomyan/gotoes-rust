Commit: b8b9d06ee920cf8be5cb2bb4a1c53b10111a609a
Verdict: capped

# Slice B8: test adversary, round 2 (the last)

Reviewed: `b8b9d06ee920cf8be5cb2bb4a1c53b10111a609a` (branch `slice-B8`), against the base `ec64ed49f91b338b553e3231affe551686352165`. The tests changed since round 1 (`git diff a7e3dc9 b8b9d06`): `live_start.rs` asserts the error body in both decision-83 tests, and `shutdown/tests.rs` has the child `signals_dropped_alone` and the test `given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1`.

Each variant was built in a scratch worktree under the scratch directory, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Each was run under `timeout 900 cargo nextest run -p <crate> --no-fail-fast`, over the whole crate's suite. At the slice commit, before any edit, `gotoes-client` and `gotoes-dev-server` together passed 249 of 249 tests (218 and 31).

Round 1's two survivors, A5 and D3, are now refused. One new variant, D5, class (b), passes. This is round 2, so the verdict is `capped`.

## Survivor

### D5, class (b): once the receiver is gone, the first signal exits the process

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ listen_for_signals
-        if count > 0 {
+        if count > 0 || forward.send(()).is_err() {
             crate::report("gotoes-dev-server: a second signal: exiting at once");
             std::process::exit(1);
         }
         let _ = forward.send(());
```

A second form also passes: `if count > 0 || forward.is_closed() {`.

Result: all 31 `gotoes-dev-server` tests pass with either form. The new D3 test sends SIGTERM and then SIGINT, and checks only that the process exits with status 1 and the "second signal" message. With D5 the process exits at the first signal, with the same status and the same message, so the test cannot tell the two apart. The test's own comment says "the second of two signals exits the process with status 1". The doc of `os_signals` says the same: "a second exits the process at once". D5 breaks both.

When it makes a difference: only after `serve_until_signal` has returned `Ended::Failed` and dropped the receiver, while `close_after` runs. This is the same window as D3. In that window, with D5, one signal:
- exits the process with status 1;
- reports "a second signal: exiting at once" when only one signal came;
- loses the reason serving failed, which `failed` would have reported once `close_after` returned;
- skips `store.close()`.

In the normal path the first signal is forwarded, so `count > 0` decides at the second signal, and D5 makes no difference there.

Why class (b): as with D3, the results change only for signals that arrive during `close_after` after a serving failure. It is not class (c), because `count > 0 || send failed` is a natural shortcut for an author who reasons "nobody takes the first signal any more, so treat it as the second". It singles out no input and knows nothing about the test's values.

Test that would refuse it (checked in the scratch worktree: it passes 3 runs of 3 at the slice commit, and fails with D5, with its `is_closed` form and with D3, "the child exited at the first signal"):

```rust
#[test]
fn given_the_receiver_dropped_before_any_signal_when_one_comes_then_the_process_goes_on() {
    let mut alone = Alone::start("signals_dropped_alone");
    alone.said("listening");
    alone.signal("TERM");
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        alone.child.try_wait().expect("the child's state").is_none(),
        "the child exited at the first signal"
    );
    alone.signal("INT");
    let (status, stderr) = alone.exited();
    assert_eq!(status.code(), Some(1), "{status}; {stderr}");
}
```

The 200 ms wait cannot make the test fail on correct code, because the child sleeps `STEP + 1 s`. It is how long the test gives a wrong child to exit. A loaded machine could make the test miss D5, but it cannot fail correct code. The test would have to say where the number comes from. The same check could instead go into the existing D3 test, between its two signals.

## Class (c) variants that passed (do not fail the slice)

### D4, class (c): SIGINT is listened for only after `os_signals` has returned (carried over from round 1)

```diff
-    let listened = signal(SignalKind::interrupt())
-        .and_then(|interrupt| Ok((interrupt, signal(SignalKind::terminate())?)));
-    let (mut interrupt, mut terminate) = match listened {
+    let mut terminate = match signal(SignalKind::terminate()) {
 ...
     let _ = ready.send(Ok(()));
+    let Ok(mut interrupt) = signal(SignalKind::interrupt()) else { return };
```

It still passes, 31 of 31. It is class (c) because an author has to split the two listens and send `ready` between them, and has to pick the signal the D7f test does not raise. Round 1 found no reliable test: D7f's child changed to raise SIGINT did not refuse it in 3 runs of 3.

## Round 1's survivors, re-run

| Variant | Round 1 | Now refused by |
|---|---|---|
| A5 (event-before-start error with an empty body) | (a), passed | both `live_start::given_an_event_frame_before_the_first_start_frame_…` and `…_before_the_start_frame_of_a_reconnect_…` (the body assertion) |
| D3 (`if forward.send(()).is_err() { return; }`) | (b), passed | `given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1`, 3 runs of 3 ("the child did not exit within 2s") |

At the slice commit the new D3 test and the other two child-process tests passed 10 runs of 10. The test sends its two signals with no wait between them. Since the two signals are of different kinds, neither is merged into the other.

## Other attempts refused

| Variant | Change | Refused by |
|---|---|---|
| D3b | `let Ok(()) = forward.send(()) else { break };` | the new D3 test |
| D7 | exits only once a signal has been forwarded (`if forwarded { exit }`, `forwarded = forward.send(()).is_ok()`) | the new D3 test |
| D1 (T20 D7l) | `() = forward.closed() => return,` in the `select!` | the new D3 test, `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` |
| D2 (T20 D7f) | `drop(listening);` in place of waiting for `ready` | `given_a_signal_raised_as_soon_as_os_signals_returns_…`, the second-signal test |
| A1 | check only before the first start frame (`self.start == FirstStart::Unread`) | `…_before_the_start_frame_of_a_reconnect_…`, `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_…` |
| A2 | check only when no `Last-Event-ID` is held | the same two tests |
| A3 | check only when a `Last-Event-ID` is held | three `live_start` tests |
| A4 | `self.started = false` removed from `connect` | 24 tests |
| A13 | `self.started = false` only on a reconnect that sends `Last-Event-ID` | four tests (`live_empty_start` and the reconnect decision-83 test) |
| A7, A7b | the "last id received" wording kept | `live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_…`, `live_empty_start::given_a_resumed_start_frame_with_an_empty_id_…` |
| A8 | the start frame's reset of the wait removed | three timing tests |
| A20 | event before start ends the connection (`Break(None)`), so the client reconnects | four tests |
| A21 | event before start skipped (`Continue(())`) | four tests |
| A22 | the frame's data put in the error's message, with an empty body | both decision-83 tests (the body assertion) |

The PostgreSQL variants P1 to P4 were not run again. Neither `gotoes-postgres` nor the code they change has changed since a7e3dc9 (`git diff --stat a7e3dc9 b8b9d06` touches only the client and dev-server tests, `TIDY.md` and `reviews/`), so round 1's results stand: P2 and P3 are refused by the cancel-deadline test, and P1 and P4 by other tests in the suite.

## Record of round 1 (a7e3dc9, verdict fail)

- **A5, class (a):** the event-before-start error had an empty body. Fixed by the body assertions in `live_start.rs`.
- **D3, class (b):** the signal thread returned once forwarding failed. Fixed by the D3 child-process test.
- **D4, class (c):** recorded above.
- **A9 and A10:** not wrong, or no different in effect. A9: the event frame's own reset of the wait put back. A10: the start check moved after the id checks.
- Every other variant, A1 to A4, A7, A7b, A8, A13, D1, D2 and P1 to P4, was refused.

## Summary

| Variant | Class | Test that would refuse it |
|---|---|---|
| D5 | (b) | after one signal to a child whose receiver was dropped, the child is still running; a second signal exits it with status 1 (above) |
| D4 | (c) | none reliable found |

## Entries for TIDY.md

- `reviews/B8/adversary.md` D5, class (b): with the receiver dropped before any signal (after `Ended::Failed`), the signal thread exits the process at the first signal (`if count > 0 || forward.send(()).is_err()`, or `|| forward.is_closed()`). It reports "a second signal" and loses the reason serving failed. The test that would refuse it: `given_the_receiver_dropped_before_any_signal_when_one_comes_then_the_process_goes_on`. It sends SIGTERM to `signals_dropped_alone`, waits 200 ms, asserts the child has not exited, then sends SIGINT and expects status 1. Alternatively, the same check goes between the two signals of `given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1`.
