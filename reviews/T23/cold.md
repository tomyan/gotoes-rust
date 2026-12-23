Commit: 7bb6341ca64ce93d347a27080352ade97bc282b9
Verdict: pass

Cold review of slice T23 (a faster test suite), round 3 (confirm). Base c6b0e144, Go reference d9c89c7. Round 2 reviewed 2b2f3c0 (verdict fail, one finding). The fix is 7bb6341.

What changed since round 2:

- `git diff 4b587d2 7bb6341` (4b587d2 commits the round 2 reviews) touches two files only:
  - `crates/gotoes-testkit/src/contract/fault_tests/deadline_tests.rs`;
  - `TIDY.md`, item 5.
- No library code changed, and nothing in `scripts/`, `.config/`, `clippy.toml` or any `Cargo.toml`. No public item was added.

What I ran. I worked in a scratch worktree with its own target directory, under the shared lock. The worktree and target were removed afterwards.

- The four tests in `deadline_tests` as committed, instrumented to print `took`, run 30 times:
  - every run passed;
  - `snapshot_append_refuses_a_lock` took exactly 2 s in all 30 runs;
  - both close tests took exactly 1 s in all 60 of their runs.
- A variant, reverted afterwards:
  - the snapshot append's timeout (`appends.rs:194`) was set to `SNAPSHOT_WAIT_BOUND` + 100 ms;
  - the blocked read's timeout (`lifecycle_close.rs:46`) was set to `CLOSE_WAKE_BOUND` + 100 ms;
  - both messages were left unchanged ("within 2s", "within 1s").
  - All three tests failed: "took 2.1s", "took 1.1s", "took 1.1s". `streamed_reports_a_writer_whose_append_never_returns` still passed, as expected.
- `cargo fmt --all --check` and `cargo clippy -p gotoes-testkit --all-targets -- -D warnings` are clean. I did not re-run `scripts/check full`: the change is two comparison operators, two constants and comments in one test file, and the affected tests were run directly. Round 2's full run (exit 0, 2945 tests) stands for everything else.

## Earlier findings

### Round 2, finding 1 (the bound comments said that any longer wait is refused; a wait almost twice as long passed): answered

- `deadline_tests.rs:77` and `:94,104`: the assertions are now `took <= SNAPSHOT_BOUND` (2 s) and `took <= CLOSE_BOUND` (1 s). These are the same values as `SNAPSHOT_WAIT_BOUND` (`appends.rs:24`) and `CLOSE_WAKE_BOUND` (`support.rs:32`).
- Waits 100 ms longer than the messages say now fail all three tests (variant above). On the paused clock, `took` lands exactly on the timeout's deadline, so any wait longer than the message is refused, down to Tokio's 1 ms timer resolution.
- Robustness:
  - The time is virtual. On a current-thread runtime with `start_paused(true)`, the clock moves only by auto-advance to the next timer.
  - Neither case has another timer that expires. The fault store does no I/O.
  - The case starts on a ms-aligned instant, so Tokio's rounding of the deadline up to the next ms adds nothing.
  - The result does not depend on machine load. 30 runs gave identical values, while another reviewer was using the machine.
  - `<=` is needed and correct, because the exact value equals the bound.
- The rewritten comments (`deadline_tests.rs:80-85`, `107-113`) are true as measured:
  - "the 2 s its message names, `SNAPSHOT_WAIT_BOUND`, and no more"; "the 1 s wake bound its message names, `CLOSE_WAKE_BOUND`, and no more";
  - "takes exactly that (measured)";
  - nothing else in the case waits on a timer;
  - "any longer than its message says is refused".
  - They no longer claim that a shorter wait is refused, and the tests do not check that.
- TIDY.md item 5 gives the new values and says "on that clock the time is exact, so each bound is the one the message names". That is true. Its "checked: each of the three fails with a 30 s wait" still holds.

## Findings

None.

## Observation (not counted)

`SNAPSHOT_BOUND` and `CLOSE_BOUND` are literals equal to `SNAPSHOT_WAIT_BOUND` and `CLOSE_WAKE_BOUND`, not references to them. The comments name the constants. If either constant changed, the test would fail hard (when it is raised) or go slack (when it is lowered). Nothing is wrong at this commit.
