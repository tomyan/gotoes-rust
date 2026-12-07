Commit: ea76ec1476eb07844c8cb1f23cb8b963f9a82088
Verdict: fail

Cold review of slice E5, round 2, at ea76ec1. This checks the answers to round 1 (at 76ebd53), given in e97bde4 and ea76ec1 (`git diff 76ebd53 ea76ec1`), against Go `gotoesdev/gotoes` at `d9c89c7` and the rows of `MAPPING.md`, "The live half: connections, start, the shared reader and live streams (slice E5)" (founder decision 65).

Gate: I ran `scripts/check full` at ea76ec1 twice with `CARGO_BUILD_JOBS=4`, and it exited 1 both times.
- Format, structure and lints passed. The test stage was stopped by its 30 s `timeout`: 2300 of 2327 tests had run, then 1966 of 2327. The 8 and 7 tests reported as failed were killed by that timeout (`SIGTERM`), not failed by an assertion.
- Both times, another worktree's tests (`/tmp/claude-0/s/024894641420/scratchpad/wt`) were running on the same 4-core machine.
- I then ran the suite alone without the 30 s limit (`timeout 400 cargo nextest run --workspace --all-targets`): 2327 passed in 31.9 s.
- So my runs did not pass the gate, but only for time, under load from other work. The coordinator reports that the deep gate passed on push in about 20 s. The margin under 30 s is thin when this machine is shared.

## Round-1 findings, checked at ea76ec1

1. **Back-off reset after progress: fixed.** `store/run.rs`: `Problem::failed(progressed)` starts the count again when `reader.current() > from`, as Go's `readerProblem.record` sets `backOff` to 0 (`shared_reader_failure.go:39-42`). The checkpoint problem passes `false`, as Go's `checkpointIfDue` does.
2. **Wake-up wait after the back-off: fixed.** `run` now calls `wait_for_wake_up` after every `advance`, whether it succeeded or failed (Go `shared_reader.go:350-356`).
3. **Dropping the store closes its live half: open, waiting on the founder.** The behaviour is kept and is now recorded as `TIDY.md` "2026-12-06, slice E5" item 12, with a test. No approved row covers it yet. This was the right way to raise it, but until the founder answers, the code still settles behaviour that no row approves. It is carried as finding A below.
4. **Decision 61: fixed.** `store/read.rs`, `next_look`: each look starts at the next 10 ms mark from the start, and when a look overruns, one late look comes at once and the marks missed are dropped, as Go's ticker behaves. `TIDY.md` marks the E3 item done.
5. **The two `dead_code` expectations: fixed.** Both are removed from `lib.rs`.
6. **`with_warning_handler` documentation: fixed.** It now says that the `LISTEN` connection's warnings are given on that connection's task.
7. **`buffer.rs` comment: fixed.**
8. **`close` during a stream's table read: fixed.** `live_stream.rs`, `until_closed`, wraps `start_live` and `page_below`, so the poll yields `StreamClosed` as soon as the store closes (`close_tests.rs`). If `start_below` is dropped this way, it leaves `selection.to_seq` lowered. This cannot be seen: the stream yields only `StreamClosed` from then on.
9. **`close` waits for the `LISTEN` connection: fixed for `close`, but the fix brings a new difference from Go (finding B).** The listener's task now goes into the store's task list (`spawn_reader`), and a retried listener keeps its connection on `listen_again`'s task (`Listener::listen`). `close` awaits both.
10. **`AtStart` warning text: fixed.** Go's prefix `failed to listen on channel "<t>": ` is added, and row 14's text matches. Go's `listener connection: `, which Go adds only for some failures, is left out, and the coordinator's answer states that.
11. **`caught_up` swallowing an error: fixed.** It now fails on `Some(Err(_))`.

## Findings

A. **Dropping the store closes its live half, with no approved row (behaviour Go does not have).** Carried from round 1, finding 3: `store.rs:53-54` and `store/lifecycle.rs` (`CloseOnDrop`). A live stream that outlives its store yields `StreamClosed`, and the reader's tasks stop. The code is unchanged since round 1. It is now recorded for the founder (`TIDY.md` "2026-12-06, slice E5" item 12, which proposes a sentence in the `close` row) but has not been approved.

B. **An unrecoverable reader failure no longer closes the `LISTEN` connection (differs from Go and from the approved row).**
   - Go: `sharedReader.fail` (`shared_reader_failure.go:184-192`) calls `r.closeListener()`. `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection` (`shared_reader_failure_test.go:200-219`) checks that no backend listens on the channel once the reader has failed.
   - The `sharedReader` row says: "an unrecoverable one ends the reader, closes its `LISTEN` connection".
   - At 76ebd53 this held, because the reader's task owned the `Listener`, and returning from `run` dropped it.
   - At ea76ec1, `spawn_reader` (`store/run.rs`) takes the listener's `JoinHandle` out of the `Listener` and puts it in the store's task list. When `advance` returns `Break` after `reader.fail(...)`, only the reader's task ends. The listener's `keep` task goes on holding the connection, waking nobody and reconnecting after a loss, with `Lost` and `Reconnecting` warnings, until `close`.
   - The same holds for a connection that `listen_again` opened after start.
   - No test covers it. `failure_tests.rs` checks the polls and the queries after the failure, not the listening backends. Go's test above is mapped to slice E6 for its log assertions, but its listener half is this slice's behaviour.
   - To fix: abort the listener's task when the reader fails, for example by keeping its handle where `run` can stop it, and add a test that `listening_backends` reaches 0 after the table is dropped.

## Checked at ea76ec1 and found correct

- `next_look`'s arithmetic, and that the deadline is still checked after each look on the store's clock.
- `until_closed`: `watch::Receiver::wait_for` on a sender that `Shared` holds for as long as any stream holds a handle.
- `listen_again`: no warning for a failed retry, as Go's `retryListen` gives none. Once open, the connection reconnects with the listener's own warnings, as Go's `notificationListener` does.
- The changed `MAPPING.md` rows (row 14's text, and the ported-test rows) and the `TIDY.md` entries 12 and 13.
