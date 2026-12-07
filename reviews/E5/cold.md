Commit: b88bc76a5a2f597850a63926591afa867fd15956
Verdict: pass

Cold review of slice E5, confirm pass at b88bc76. This checks the round-2 findings (at ea76ec1) against `git diff ea76ec1 b88bc76`, Go `gotoesdev/gotoes` at `d9c89c7`, and `MAPPING.md`, "The live half: connections, start, the shared reader and live streams (slice E5)".

Gate:
- I ran `scripts/check full` at b88bc76 twice with `CARGO_BUILD_JOBS=4`, and its test stage stopped both times while other reviewers' test runs loaded the machine (load average 9 during the first run).
  - In the first run, six of the `gotoes` idempotency table tests passed nextest's 10 s limit per test.
  - In the second run, the 30 s limit for the whole stage stopped it (`SIGTERM`).
  - No test failed an assertion.
- Format, structure and lints passed in both runs.
- I then ran the suite alone without the 30 s limit: 2328 passed in 22.2 s.
- I ran the stages that come after the tests one by one: doc tests, docs, feature forms, feature docs and `cargo deny`. Each exited 0.
- As the coordinator's note says, I read the timeouts as load.

## Round-2 findings, checked at b88bc76

A. **Dropping the store closes its live half: settled for this slice, provisionally.**
   - Row 7 (`close`) now says: "Dropping the last handle on the store closes it as `close` does, without waiting for the tasks to end (provisional, awaiting the founder: `TIDY.md`, "2026-12-06, slice E5", item 12)."
   - `TIDY.md` item 12 records that the question is with the founder, with option (a) recommended.
   - That sentence describes the code: `store.rs:53-54` and `CloseOnDrop` in `store/lifecycle.rs`, which closes without awaiting the tasks.
   - The behaviour is stated, put to the founder, and written into its row on the lead's direction, so it is no longer a finding of this review.
   - If the founder chooses otherwise, row 7 and `CloseOnDrop` change with that answer.

B. **An unrecoverable reader failure closes the `LISTEN` connection: fixed.**
   - In `store/run.rs`, `spawn_reader` keeps the `AbortHandle` of the connection's task: the listener opened at start, or `listen_again`'s task.
   - It aborts that task after `run` returns. `run` returns only after `reader.fail` (`advance` gives `Break` on an unrecoverable advance or checkpoint failure).
   - When `close` aborts the reader's task, the code after `run` does not run, but `close` aborts and awaits the connection's own `JoinHandle`, which is still in the task list.
   - This matches Go's `fail` (`shared_reader_failure.go:184-192`), which closes the listener after the failure is set.
   - `failure_tests.rs` now checks `no_listening_backend` after the table is dropped (Go's `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection`, the half about the connection). The coordinator reports that removing the abort fails that test.

## Other changes since ea76ec1

- `close_tests.rs`: a new test checks that a first poll waiting for a connection in `start_live` ends with `StreamClosed` when the store closes. It exercises `until_closed` around `start_live`, which round 2 checked.
- `settings_tests.rs`: the corrected comment states what Go does. Go's live stream judges expiry against `time.Now()`, and the store's clock stands for it.
- `stream_tests.rs` (the fidelity reviewer's bound test) and `TIDY.md` item 13 (the adversary's survivors) change no library behaviour.

## Findings

None.
