Commit: 980cd1044d279348ff01a14b62ebfba74608cbe8
Verdict: capped

# Adversary review of slice T20, round 2

Base 545e15b. Round 1 reviewed 2464e44 (verdict fail: D7b, D7c and S6 class (a), D7f class (b)). This round reviews 980cd10, which adds two changes since round 1:
- b56c606 adds `given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403`, for S6.
- 980cd10 runs `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` over the four ordered pairs of SIGTERM and SIGINT, for D7b and D7c.

Reviewed in a fresh worktree at 980cd10 under the scratch directory, with its own `CARGO_TARGET_DIR`. Each attempt was run with `timeout 300 cargo nextest run -p <crate> --no-fail-fast` and `CARGO_BUILD_JOBS=4`, then reverted. Baseline: `gotoes-dev-server` 27, `gotoes-server` 338 and `gotoes-client` 217 tests, all pass. The worktree has been removed.

The three class (a) survivors from round 1 (D7b, D7c, S6) are now refused. D7f, class (b), still passes, as the brief expected. One new class (b) variant passes: D7l. It is in the same signal thread, and the test that refuses it is a one-line change to the existing child process. No class (a) variant passes. This is round 2, so the verdict is `capped`, not `fail`.

## Round-1 survivors, re-run

| # | Wrong implementation (`reviews/T20/adversary.md` round 1, as written) | Caught by |
|---|---|---|
| D7b | the second signal is waited for on SIGTERM only | `shutdown::tests::given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` (the INT then INT pair) |
| D7c | the second signal is counted per kind | the same test (a mixed pair) |
| S6 | `open`: an "already ended" check after the request is read and before the read scope, giving `Ok(None)` | `routes::shutdown_tests::given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403` |
| D7f | `os_signals` returns before the handlers are installed | **none**: still passes (see below) |

## Variants that passed (class a or b)

### D7f: `os_signals` returns before the handlers are installed (class (b), carried over from round 1)

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ os_signals
-    listening
-        .recv()
-        .map_err(|_| io::Error::other("the signal thread ended before it listened"))??;
+    drop(listening);
     Ok(forwarded)
```

All 27 `gotoes-dev-server` tests pass, and clippy with `-D warnings` passes. The reasoning in round 1 still holds. A signal that arrives in the signal thread's start-up window, well under a millisecond, takes the default action and kills the process. A failure to install the handlers is no longer reported. This code is from H4 and T20 did not change it. **Test that would refuse it:** a child-process test that raises SIGTERM in its own process as soon as `os_signals` returns, and expects the signal on the receiver, not death by signal. It needs a direct `raise` (for example `libc` as a dev-dependency), which is outside this slice.

### D7l: the signal thread stops once the receiver is dropped (class (b), new)

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ listen_for_signals
     for count in 0.. {
         tokio::select! {
             _ = interrupt.recv() => {}
             _ = terminate.recv() => {}
+            () = forward.closed() => return,
         }
         if count > 0 {
```

All 27 tests pass, and clippy with `-D warnings` passes. This is a plausible tidy-up: "stop the thread once nobody wants the signal". `serve_until_signal` owns the receiver and drops it when it returns, after `closed_within`. From then on, the signal thread returns and its runtime drops. Tokio's handlers stay installed for the process and swallow SIGINT and SIGTERM. So a second signal during `close_after` (the runtime's shutdown, the store's close and the exit) is ignored, not answered with exit 1. That breaks `os_signals`'s "whatever step the shutdown is at". In the binary that window lasts microseconds, because the routes start no blocking work and the process exits 0 straight after. No person or supervisor can aim a signal at it. Hence class (b), on the same grounds as D7f.

The current tests do not reach it. `signals_listened_for_alone` keeps its receiver alive through the second signal, and so does the binary's test, whose second signal lands during the requests deadline. **Test that would refuse it:** add `drop(signals);` after `println!("a first signal");` in `signals_listened_for_alone` (`crates/gotoes-dev-server/src/shutdown/tests.rs`). I checked this change. The correct code still passes all 27 tests. With D7l, `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` fails, because the child does not exit within `STEP`.

## Variants that a test caught (new this round)

| # | Wrong implementation | Caught by |
|---|---|---|
| D7g | `listen_for_signals` keeps the SIGINT stream but waits on `terminate.recv()` only, so SIGINT is swallowed | `shutdown::tests::given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` and `signals::cases::given_a_live_stream_when_the_binary_receives_sigint_then_the_stream_closes_with_no_error_and_it_exits_0` |
| S8 | `open`: `read_access` raced against the shutdown with `unless_ended`, `None` giving `Ok((None, None))` | `routes::shutdown_tests::given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403` |
| W1 | `wait`: an "already ended" check right after `identify`, answering 408 | `routes::shutdown_tests::given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` |
| W2 | `wait`: the same check after the sequence is parsed | the same test |
| W4 | `wait`: `unless_ended` replaced by a `biased` `select!` that polls the shutdown first | the same test |
| N2f | client: `self.started = false` removed from `connect` | `live::given_a_connection_that_closes_then_the_client_reconnects_from_the_last_id` and four others |
| N2g | client: `self.started = false` only on a reconnect that sends no `Last-Event-ID` | `live::given_a_connection_that_closes_then_the_client_reconnects_from_the_last_id`, `live_empty_start::given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received` and others |

## Equivalent variants (not wrong)

- S7: in `open`, an "already ended" check after `read_access` and before `query_events`, giving `Ok((None, access.filter_map))`. All 338 tests pass. The response cannot be told apart from the correct code's. A refused scope is still 403, and a refused request still 400. In both versions an accepted stream after the shutdown is 200, and its body fails before any frame. `Frames::poll_next` polls the shutdown before the opening, so the store's start or its error is never read. The only difference is that no live query is opened, which is no worse.
- D8d and D8g from round 1 are unchanged (the runtime deadline is never waited on, because the binary starts no blocking work).

## Class (c) variants that passed

None.

## Summary

Round 2: capped. D7b, D7c and S6 are refused by the tests added in b56c606 and 980cd10. No class (a) variant passes. Two class (b) variants pass, both in the dev server's signal thread: D7f, carried over from H4 code, and D7l, new.

## Entries for TIDY.md

1. `reviews/T20/adversary.md` D7f, class (b): `os_signals` can return before the signal handlers are installed (`drop(listening)` in place of waiting on it). The test that would refuse it is a child-process test that raises SIGTERM in its own process the moment `os_signals` returns, and expects it on the receiver, not death by signal. It needs a direct `raise` (for example `libc` as a dev-dependency).
2. `reviews/T20/adversary.md` D7l, class (b): the signal thread may stop once the receiver is dropped (`() = forward.closed() => return` in `listen_for_signals`'s `select!`), so a second signal during `close_after` is ignored. The test that would refuse it is `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` with `drop(signals);` added after `println!("a first signal");` in `signals_listened_for_alone`.
