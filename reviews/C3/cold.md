Commit: a55275fe237283c5dc9e095b0e7b3833541d246a
Verdict: pass

Confirm pass of the cold review of slice C3, at a55275f. The earlier pass was at 54fea908d2c4d086b95cb492838b8b4ceac5f22d, and failed on F1 to F3. The changes reviewed are `git diff 54fea90 a55275f`:
- `b67569c`, the answer to the reviews;
- `576f6a9`, tests;
- `578750b`, the refactor of `Frames::hand`;
- the `serde_json` 1.0.157 tidy commits;
- the merge of main, which adds decisions 67 to 69 to `PLAN.md`.

The Go reference is gotoesdev/gotoes `d9c89c7`.

Gate: `CARGO_BUILD_JOBS=2 timeout 3000 scripts/check full` exited 0 ("full gate passed"), on a clean working tree at a55275f.

## Earlier findings

- **F1 (statements that the start frame never holds the sequence of an event the caller cannot read): resolved.**
  - `MAPPING.md:444`, `TIDY.md` C3 item 5 and `crates/gotoes-server/src/routes/stream/start.rs:7-11` now say the following. A start from now is the newest event the caller can read. Another start is one below the first event it can read, which may be the sequence of an event the caller cannot read, and says nothing of that event.
  - This matches `start_after` (`start.rs`, `first.get() - 1`) and the test at `routes/stream/authorised_tests.rs` (start frame `id: 3` for a dropped event 3).
  - TIDY item 5 records the correction and that the founder is told.
- **F2 (task-id reuse; HTTP/1 only): resolved.**
  - A record is now taken only within `KEPT_FOR` (1 s) of being made. That check is in `take` (`crates/gotoes-server/src/write_timeout.rs:66-77`), not only in the pruning, so a stale record is never taken.
  - `Frames::drop` takes the record whatever the reason, so none is left (`frames.rs`, `Drop for Frames`). `MaxDuration` is still checked first, as Go's `contextOrStreamCloseReason` checks the deadline before the fallback (`sse/handler.go:142-151`).
  - Both limits are now stated in the comment (`write_timeout.rs:26-35`), the row (`MAPPING.md:457`) and `TIDY.md` C3 item 14:
    - Tokio 1.54 permits a finished task's id to be reused (`tokio-1.54.1/src/runtime/task/id.rs:4-15`). The residual misreport, a connection given the same id within that second, is stated.
    - Under HTTP/2 each response is written by a task of its own, so the close is reported `RequestCancelled`.
- **F3 (`WriteTimeoutIo`'s `Debug` differed from its row): resolved.** `MAPPING.md:458` now says the `Debug` is written by hand for every `T`, writing the timeout and whether a deadline is running, but not the connection. That matches `write_timeout.rs`.
- **Notes: resolved.**
  - `poll_shutdown` is named in the type's doc (`write_timeout.rs:109-113`) and in the row.
  - The record is taken on every drop.

## The other changes

These were checked, and add no finding:
- **The refactor (`frames.rs`).** `hand` is split into the poll's own returns and `Frames::sent`. Observations stay as they were:
  - `EventSent` is observed when an event frame is handed over, and `HeartbeatSent` when a heartbeat is.
  - The start frame, the end frame and the error frame are not observed.
  - `ConnectionClosed` comes through `close`.
- **`newest` (`start.rs`).** The doubling now stops when `checked_mul` overflows, where it used to make one last read of `u32::MAX`. That only changes anything past 2^31 events with none kept.
- **The development binary.** It moves the listener into `listen` for its test. Its behaviour does not change.
- **Tests.** The new ones are `close_reason_tests.rs`, `write_timeout/tests.rs` (`record` and `take` on given instants), `visible/tests.rs`, `authorised_read_tests.rs` and the dev server's `tests.rs`. They put no options, flags or timing knobs into library code.
- **Dependencies.** `serde_json` 1.0.157 is in `Cargo.lock`. `cargo deny` passed in the gate.

## Findings

None.
