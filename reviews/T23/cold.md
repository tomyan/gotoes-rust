Commit: 2b2f3c0b71ee6cf46d929b58a317260b6c3642d3
Verdict: fail

Cold review of slice T23 (a faster test suite), round 2 (confirm). Base c6b0e144, Go reference d9c89c7. The round 1 review was of 78f69a5. The fixes are in b41b938 and 2b2f3c0.

What I ran (in a scratch worktree, with its own target directory, under the shared lock; worktree removed afterwards):

- `scripts/check full` on 2b2f3c0: exit 0. The test step: `Summary [18.268s] 2945 tests run: 2945 passed, 0 skipped`. That is the same count as at base, so no test was removed.
- `git diff c6b0e144 2b2f3c0`: only test files, TIDY.md and `reviews/T23/` changed. No library code changed, and nothing in `scripts/`, `.config/`, `clippy.toml` or any `Cargo.toml`. No public item was added.
- The four tests on the paused clock, instrumented to print `took`. On that clock the time is exact:
  - `snapshot_append_refuses_a_lock`: 2 s.
  - `store_lifecycle_runs_its_close_cases`: 1 s.
  - `blocked_read_refuses_a_stream_that_outlives_the_close`: 1 s.
- A variant, reverted afterwards (see finding 1):
  - the blocked read's timeout set to 1.9 s, with its message still "within 1s";
  - the snapshot append's timeout set to 2.9 s, with its message still "within 2s".
  - All three tests passed: `took` was 1.9 s, 2.9 s and 1.9 s.

## Earlier findings

### Round 1, finding 1 (the `deadline` lock test no longer had a deadline): answered

- `cancel_tests.rs` is now byte for byte the same as at base. `git diff c6b0e144 2b2f3c0 -- crates/gotoes-postgres/src/database_tests/append_tests` is empty.
- The 1 s `tokio::time::timeout` and its `Elapsed` are back, so the test's name, the module doc and the assertion message are true again.
- TIDY.md item 3 now records the change as tried and reverted, with the reason (adversary P1, the 500 ms `lock_timeout`). It also notes that the "After" timings were taken with the test shortened.

### Round 1, observation 1 (failed stores hold sessions): answered with a comment

`checkpoint_report_tests.rs:214-217` now says that closed stores may hold sessions, and gives the 21-to-22 measurement and the limit of 100.

The comment's "at most 40" is an inference from that one measurement, which showed at most one session per store. It is not a bound the code enforces. I do not count this.

## Findings

### 1. The new bound comments say that any wait longer than the message is refused; a wait almost twice as long passes

File: `crates/gotoes-testkit/src/contract/fault_tests/deadline_tests.rs`.

The two comments:

- Lines 80-85, `SNAPSHOT_BOUND`: "Chosen: an append given half as long again (3 s) would take the case past it, so a wait longer than the message says is refused".
- Lines 107-113, `CLOSE_BOUND`: "Chosen: a read given twice the wake bound would take the case past it, so a wait longer than the message says is refused".

What the code does. On the paused clock `took` is exact: 2 s for the snapshot case and 1 s for the close cases. Nothing else in either case moves the clock. So:

- The snapshot test refuses only an append wait of 3 s or more under a message that says 2 s.
- The close tests refuse only a wake wait of 2 s or more under a message that says 1 s.

How I know: the variant above. The blocked read's timeout was set to 1.9 s and the snapshot append's to 2.9 s, with both messages unchanged. All three tests passed, with `took` printed as 1.9 s, 2.9 s and 1.9 s.

So the clause "so a wait longer than the message says is refused" is false. The first half of each sentence is true (3 s, or twice the bound, is refused). The pre-existing `HUNG_WRITER_BOUND` comment states only that first half, and is true.

TIDY.md item 5 is accurate. It claims only that each test fails with a 30 s wait, and that T1's 5 s `DEADLINE` is closed. Both follow from the numbers above.

This is not weaker than base: at base these three tests had no time bound except nextest's 10 s timeout. The fault is the statement, not the strength of the test.

Fix, either of:

- Make the comments say what is checked: a wait of half as long again, or twice as long, is refused.
- Or use what the paused clock allows and bound exactly: `took <= SNAPSHOT_WAIT_BOUND` and `took <= CLOSE_WAKE_BOUND`. `took` is deterministic on that clock, as measured, so a wait any longer than the message says would then be refused, as the comments claim.

## Checked and correct (whole slice, `git diff c6b0e14 2b2f3c0`)

- **Cancel test**: the same as at base (above).
- **Reconnect test** (`reconnect_tests.rs`): unchanged since round 1, where it was checked.
  - The poll ends on recovery or on a back-off asked for after a failed attempt.
  - `recovered()` is read again after the poll, so it cannot pass for the wrong reason.
- **Close-races-start** (`checkpoint_report_tests.rs:206-243`):
  - Each failed start still gets at least Go's 50 ms with its store held.
  - The assertions are unchanged.
  - The new comment says where 50 ms and the session count come from.
- **Drop test** (`read_tests/drop_tests.rs`): unchanged since round 1.
  - Three reads wait on the lock at once on a pool of four.
  - TIDY.md item 7 now records the 300 ms-window gap the adversary found (D1) as present on main, not made here.
- **Paused-clock tests**:
  - `failure_on_paused_time` reads `took` on the runtime's paused clock, after the case's panic is caught.
  - `failed_for` asserts the case name and the reason, which is stronger than the old `refused!` check that only a failure happened.
  - The three formerly `refused!` tests are removed from `fault_tests.rs` and defined once in `deadline_tests.rs`.
  - `HUNG_WRITER_BOUND` and `NEVER_STARTED_BOUND` are still checked.
  - With the new bounds, adversary T2/T3 (30 s waits) and T1 (`DEADLINE`, 5 s) are refused: 30 s and 5 s are both at or past 3 s and 2 s.
- **TIDY.md "2026-12-23, slice T23"**: the 2945 count, the test step of about 18 s (goal of 15 s not reached), "test files only", and the revert of item 3 all match what I ran and read.
