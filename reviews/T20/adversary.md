Commit: 2464e44477e8e7c9010bf66f68ca78581e350738
Verdict: fail

# Adversary review of slice T20, round 1

Base 545e15b. Reviewed in a fresh worktree at 2464e44 under the scratch directory, with its own `CARGO_TARGET_DIR`. Each attempt was run with `timeout 300 cargo nextest run -p <crate> --no-fail-fast`, `CARGO_BUILD_JOBS=4`, and then reverted. Baseline: `gotoes-dev-server` 27, `gotoes-server` 337, `gotoes-client` 217 tests, all pass. Each survivor below was also run through `cargo clippy -p gotoes-dev-server -p gotoes-server --all-targets -- -D warnings`, the gate's lint stage, and none was refused there.

The six survivors this slice was written to refuse (M2, M3, M12, D8, D7, N2) are each refused now. The D8 diff no longer applies as written, because `main` now passes one `DEADLINES`, so its new forms were tried instead (D8a to D8e). Three new variants pass: D7b and D7c, in which the second signal is handled wrongly for SIGINT, and S6, in which a stream that arrives after the shutdown is not given its read-scope refusal. All three are class (a). D7f, class (b), is in code from H4 that this slice did not change.

## Variants that passed (class a or b)

### D7b: the second signal is waited for on SIGTERM only (class (a))

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -151,15 +151,13 @@ async fn listen_for_signals(
     let _ = ready.send(Ok(()));
-    for count in 0.. {
-        tokio::select! {
-            _ = interrupt.recv() => {}
-            _ = terminate.recv() => {}
-        }
-        if count > 0 {
-            crate::report("gotoes-dev-server: a second signal: exiting at once");
-            std::process::exit(1);
-        }
-        let _ = forward.send(());
+    tokio::select! {
+        _ = interrupt.recv() => {}
+        _ = terminate.recv() => {}
     }
+    let _ = forward.send(());
+    terminate.recv().await;
+    crate::report("gotoes-dev-server: a second signal: exiting at once");
+    std::process::exit(1);
 }
```

All 27 `gotoes-dev-server` tests pass. This is a plain rewrite of the loop as "wait for the first signal, then for the second", in which the author forgot SIGINT in the second wait. A second Ctrl-C does not exit the process. For a development server run in a terminal, pressing Ctrl-C twice is the usual way to stop it. Every second-signal test sends SIGTERM twice: `shutdown::tests::given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` and `signals::cases::given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once`. **Test needed:** the child-process test of `os_signals`, run with SIGINT then SIGINT and with SIGTERM then SIGINT. Each should exit 1 with `a second signal: exiting at once`.

### D7c: the second signal is counted per kind (class (a))

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -151,12 +151,14 @@ async fn listen_for_signals(
     let _ = ready.send(Ok(()));
-    for count in 0.. {
-        tokio::select! {
-            _ = interrupt.recv() => {}
-            _ = terminate.recv() => {}
-        }
+    let (mut interrupts, mut terminates) = (0, 0);
+    loop {
+        let count = tokio::select! {
+            _ = interrupt.recv() => { interrupts += 1; interrupts - 1 }
+            _ = terminate.recv() => { terminates += 1; terminates - 1 }
+        };
         if count > 0 {
```

All 27 tests pass. SIGINT then SIGTERM, or SIGTERM then SIGINT, does not exit; two of the same kind do. Mixed pairs are realistic, for example a Ctrl-C followed by `kill` from another terminal, or a SIGTERM from a supervisor followed by a Ctrl-C. It singles out no input. **Test needed:** the same child-process test with a mixed pair (SIGTERM then SIGINT, and SIGINT then SIGTERM). A case table over all four ordered pairs refuses both D7b and D7c.

### S6: a stream that arrives after the shutdown is closed before its read scope is resolved (class (a))

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -120,8 +120,12 @@ async fn open<S: EventStore>(
     let (filters, options) = read_request(head.uri.query(), head.headers.get(LAST_EVENT_ID))?;
     let to_seq = options.to_seq;
     let at_sequence = starts_at_sequence(&options.start);
+    let mut ended = shared.shutdown.ended();
+    if std::future::poll_fn(|context| std::task::Poll::Ready(std::future::Future::poll(ended.as_mut(), context).is_ready())).await {
+        return Ok(None);
+    }
     let reads = async {
         let access = read_access(caller.as_ref(), filters).await?;
```

All 337 `gotoes-server` tests pass. This is an early "already shutting down?" return placed after the caller and the request but before the read scope. Without it, a refused read scope is answered 403. With it, a stream from a caller whose read scope is refused, once the streams are ended, gets 200 and a closed connection. The route's documentation says "The caller is still resolved and the request read first, so a refusal is still its error response", and the M3 test names the 403 as kept. Two realistic inputs reach it:
- A request whose caller resolution is still running (an asynchronous resolver) when the shutdown comes, and which then accepts the caller.
- A request on a router after `end_streams_and_waits`, the case the M10 test covers for 400.

The tests that exist do not reach it. `given_a_stream_whose_read_scope_is_being_resolved_..._403` is already inside `read_access` when the shutdown comes. `given_streams_ended_when_a_stream_with_a_refused_request_arrives_then_it_is_400` uses no authorisation. **Test needed:** `given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403`. It would build `Server::new(started()).with_authorisation(Bearer, <a scope resolver that refuses at once>, OwnScope, FeedOrigin)`, call `end_streams_and_waits()`, then open `STREAM` as `north` and expect 403. A second case could hold the caller resolver, end the streams, then release it with an accepted caller and a refused scope.

The same early check placed before the caller (S2) or in the wait route (S1) is refused (table below).

### D7f: `os_signals` returns before the handlers are installed (class (b))

```diff
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -129,10 +129,9 @@ pub(crate) fn os_signals() -> io::Result<mpsc::UnboundedReceiver<()>> {
             runtime.block_on(listen_for_signals(ready, forward));
         })?;
-    listening
-        .recv()
-        .map_err(|_| io::Error::other("the signal thread ended before it listened"))??;
+    drop(listening);
     Ok(forwarded)
 }
```

All 27 tests pass. The documentation says "from now on", and this breaks it. A SIGINT or SIGTERM that arrives after `os_signals` returns, but before the signal thread has built its runtime and installed its handlers, takes the default action and kills the process. It does so with no graceful shutdown, and `gotoes-dev-server: listening on ...` may already have been printed. A failure to install the handlers is also no longer reported as `cannot listen for signals`. The window is the signal thread's start-up, well under a millisecond. The correct code already has an unprotected window before `os_signals` is called, and this variant widens it slightly. Every test signals only after the "listening" line and a further round trip. This code dates from slice H4 and T20 did not change it. **Test that would refuse it:** a child-process test that raises SIGTERM in its own process as soon as `os_signals` returns, and expects the first signal on the receiver, not death by signal. A reliable raise needs `libc::raise` or an equivalent as a dev-dependency, because spawning `kill` is slower than the window.

## Variants that a test caught

| # | Wrong implementation | Caught by |
|---|---|---|
| M2 | `reviews/H4/adversary.md` M2, as written (the wait races its whole handler) | `routes::shutdown_tests::given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401` |
| M3 | `reviews/H4/adversary.md` M3, as written (read scope and query raced together) | `..._stream_whose_read_scope_is_being_resolved_..._then_it_is_403` |
| M12 | `reviews/H4/adversary.md` M12, as written (whole `open` raced) | `..._stream_whose_caller_is_being_resolved_..._then_it_is_401` and `..._read_scope_..._403` |
| S3 | `open`: `read_access` alone raced against the shutdown (`unless_ended(read_access(..))`, `None` gives `Ok((None, None))`) | `..._stream_whose_read_scope_is_being_resolved_..._403` |
| S4 | `wait`: `identify` alone raced against the shutdown, 408 when it ends first | `..._wait_whose_caller_is_being_resolved_..._401` |
| S1 | `wait`: an "already ended" check before `identify`, answering 408 | `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` |
| S2 | `open`: an "already ended" check before `identify`, giving `Ok(None)` | `given_streams_ended_when_a_stream_with_a_refused_request_arrives_then_it_is_400` |
| D8a | `serve_then_close`: `deadlines.runtime` to `serve`, `deadlines.requests` to `close_after` | `tests::given_an_append_in_progress_at_a_signal_then_serve_then_close_waits_the_requests_deadline` |
| D8b | `DEADLINES`: `requests: RUNTIME_DEADLINE, runtime: REQUESTS_DEADLINE` | `tests::given_the_binary_then_requests_get_15_s_and_the_runtime_5_s` |
| D8c | `serve_then_close`: `serve(.., DEADLINES.requests)`, ignoring the argument | `..._serve_then_close_waits_the_requests_deadline` (times out at 5 s) |
| D8e | `serve_then_close`: `deadlines.runtime` to both steps | `..._serve_then_close_waits_the_requests_deadline` |
| D8f | `serve_then_close`: `close_after(.., Ok(()), ..)`, ignoring how serving ended | `refusal::given_an_address_already_in_use_then_the_binary_exits_with_status_1` |
| D7 | `reviews/H4/adversary.md` D7, as written (second signal handled only in `serve_until_signal`) | `shutdown::tests::given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` |
| D7d | second signal exits with status 2 | the test above and `signals::cases::given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once` |
| D7e | `count > 1`: exits at the third signal | the same two tests |
| N2 | `reviews/B7/adversary.md` N2, as written (`started` set only with the first start) | `live_empty_start::given_a_second_start_frame_on_a_reconnected_connection_then_it_is_a_response_error` |
| N2b | `self.started = id.is_some() \|\| self.start == FirstStart::Unread` (an empty start on a reconnect does not count) | the same test |
| N2c | `if self.started && self.sent.is_none()` (no check after a reconnect that sent `Last-Event-ID`) | the same test |
| N2d | `if self.started && id != self.last_id` (only a differing second start refused) | the same test and `..._second_start_frame_on_one_connection_...` |

## Equivalent variants (not wrong)

- D8d: `serve_then_close` gives `deadlines.requests` (15 s in the binary) to `close_after` as well as to `serve`, so `deadlines.runtime` is read only by the test. D8g: `serve_then_close` gives `close_after` the constant `RUNTIME_DEADLINE` instead of `deadlines.runtime`. Both pass the tests and the lints. `Runtime::shutdown_timeout` waits only for the runtime's blocking work, and the binary starts none. Nothing in `gotoes-server`, `gotoes-memorystore` or the binary calls `spawn_blocking`, `tokio::fs` or Tokio's standard I/O, and the store's eraser is a plain task. So the runtime deadline is never waited on, and neither variant changes the binary's behaviour. With D8g, `main` passes `DEADLINES`, whose `runtime` is `RUNTIME_DEADLINE`, so the value is the same. A `serve_then_close` test that starts a `spawn_blocking` job outlasting a short runtime deadline would refuse both. Such a test would pin a deadline that no input of the binary reaches.

## Class (c) variants that passed

None.

## Summary

Round 1: fail. The six survivors from H4 and B7 are refused. Three new class (a) variants pass: D7b, D7c and S6. One class (b) variant, D7f, passes in code from H4. Tests needed:

1. D7b, D7c: the child-process test of `os_signals` (`shutdown/tests.rs`) run over the ordered signal pairs, at least SIGINT then SIGINT and SIGTERM then SIGINT, plus SIGINT then SIGTERM for D7c. Each should exit 1 with `gotoes-dev-server: a second signal: exiting at once`.
2. S6: `given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403` in `crates/gotoes-server/src/routes/shutdown_tests.rs`.
3. D7f: a child-process test that raises a signal in its own process the moment `os_signals` returns, and expects it on the receiver. It needs a direct `raise` (for example `libc` as a dev-dependency).
