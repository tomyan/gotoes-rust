Commit: ad2fbbeb8ab5492d4a1abe158e07dd0451c1997b
Verdict: pass

This is the second confirm pass of slice E8's cold review. The first pass was at `9fef48a1b377231c52b92be5591173ecd6704f7c` and failed with six findings. The first confirm pass was at `5ba298b8816a4b6a7148bfc724ecc84885630d0f` and resolved all six. This pass reads `git diff 5ba298b ad2fbbe`. Outside `reviews/` and `TIDY.md`, it touches only test code:
- `src/database_tests/live_tests/deferred_start_tests.rs`, which is new;
- the `mod` line for it in `src/database_tests/live_tests.rs`;
- one test added to `src/endpoint/tests.rs`.

No library code changes. The crate is the same at `ad2fbbe` and at the branch head `451f71b`, which adds only `TIDY.md` item 5 and `reviews/E8/adversary.md`.

As asked, I did not re-run `scripts/check full`. The run at `5ba298b` exited 0. I ran `cargo nextest run -p gotoes-postgres` over `deferred_start_tests` and `endpoint::tests` three times, and all 15 tests passed each time.

## Earlier findings

Findings 1 to 6 stay resolved: library code is unchanged since `5ba298b`, where the first confirm pass checked them.

## The new tests

Each test states what it checks, and each matches the Go code it names.

- **A primary that comes back read-only.** Writes refused is named with source `start`. Go's `reconnect` passes the mismatch to `endpointUp`, which hands it to `recordReachable`, which calls `begin` (`endpoint_reconnect.go:30-33`, `health_inputs.go:258-266`).
- **A deferred start whose watermark load fails.** It is retried after the back-off: Go's `startWhenReachable` hands the failure to `handleReadFailure` (`shared_reader.go:187-199`). The test counts the reconnect's wait and then the back-off on the manual clock, and that count matches `run.rs`.
- **A deferred start that fails unrecoverably.** A stream waiting for the reader yields the reader's failure: Go's `awaitReady` returns on `ended` (`shared_reader.go:172-181`). Here the failure is a malformed checkpoint.
- **A stream waiting for a reader not ready, when the store closes.** It ends with `Error::StreamClosed`, as Go's stream gate ends it.
- **The open bound's load failing while the reader is starting.** The stream yields `read the persisted watermark of primary for a live stream opened while the reader is starting: ...`, Go's `fixOpenBound` text (`live_start.go:57-62`). The test advances the clock past the cache's second, so the open has to query.
- **A store dropped while a check gets no reply.** The check's connection closes: this exercises `close_checks` from `CloseOnDrop`. No Go counterpart exists, and the comment says so.
- **The pool's two time-outs, `Create` and `Wait`.** Both are unreachable. This matches the approved row and the `reach.rs` comment as fixed at `5ba298b`.

These tests add no test-only behaviour to library code. They wait through `REPORTED`, `DELIVERY`, polling under timeouts and the manual clock, and their `pg_stat_activity` loops sit under a `tokio::time::timeout`.

## TIDY.md item 5

It records what the test adversary left: one survivor (V5), and two mutants that were not counted (V10, V14). None of them is a difference in behaviour from Go, and none is a statement the code contradicts.

## New

None.
