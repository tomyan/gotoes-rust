Commit: 78f69a57b4079e7e07967f32cf26d04646ccb1c5
Verdict: fail

Cold review of slice T23 (a faster test suite), base c6b0e144, Go reference d9c89c7.

What I ran (in a scratch worktree, own target directory, under the shared lock):

- `scripts/check full` on 78f69a5: exit 0. The test step: `Summary [17.529s] 2945 tests run: 2945 passed`. That is the same count as TIDY.md's "Before", so no test was removed.
- `git diff c6b0e144 78f69a57`: nothing changed outside test files and TIDY.md. No library code, nothing in `scripts/`, `.config/`, `clippy.toml` or any `Cargo.toml`. No public item was added, so no MAPPING.md rows are needed.
- The four changed PostgreSQL tests, 15 runs each: all passed. Times were cancel 0.06-0.09 s, reconnect 0.21-0.38 s, close-races-start 0.54-0.59 s and drop 0.35-0.37 s, which matches TIDY.md's figures.
- Variants, all reverted:
  - The streamed case's writer join lengthened by 1 s: `streamed_reports_a_writer_whose_append_never_returns` fails, "took 5s".
  - The live start's `start_of` timeout doubled: `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` fails, "took 10s".
  - So the bounds are still checked on the paused clock, as TIDY.md item 5 says.
  - The drop test instrumented: 3 backends wait on the table's lock at once during the window. So its comment, "each on a connection of its own", is true.
  - The close-races-start test instrumented: 21 failed starts, 22 client sessions open at the end (see observation 1).

## Findings

### 1. The `deadline` lock test no longer has a deadline, and its name and the module doc say it does

`crates/gotoes-postgres/src/database_tests/append_tests/store_append_tests/cancel_tests.rs`, lines 166-209 (`given_a_call_blocked_on_a_lock_when_its_deadline_passes_then_it_returns_elapsed_and_the_statement_is_cancelled`, `call_past_its_deadline`, `until_its_lock_wait`).

What the code does now:
- `until_its_lock_wait` runs `tokio::select!` between the call and `await_lock_wait`.
- It drops the call once the lock wait is seen, and returns `Err("the deadline passed")`. That is a `&'static str` the test makes up.
- No `tokio::time::timeout` runs, and nothing returns `Elapsed`.

Why that is wrong:
- This is the same mechanism as the `cancel` test above it (lines 145-163): select against `await_lock_wait`, then drop. The two tests now prove the same thing. The `deadline` case no longer gives the call up through a deadline.
- These statements are now false:
  - the test's name, "then it returns elapsed";
  - the module doc, lines 7-8: "or by `tokio::time::timeout`, which returns `Elapsed` (`deadline`)";
  - the assertion message, "returned before its deadline";
  - the new comment, "The deadline passes once the statement is seen waiting on the lock".

Go agrees on when the deadline should fire: `postgresstore/context_error_test.go:94-104` fires the deadline once the call is seen blocked (`newFiredDeadline`, `ctx.fire` passed to `callOnceBlocked`, lines 120-129). What Go's case asserts that the cancel case does not is the deadline's own result, `context.DeadlineExceeded`. The Rust counterpart of that is `Elapsed` from `tokio::time::timeout`.

Suggested fix, which keeps the time saved:
- Keep the select against `await_lock_wait` with a pinned future.
- Then give the call up through `tokio::time::timeout(Duration::ZERO, running)`. That polls the call once more and returns `Err(Elapsed)` while the statement still waits on the lock.
- Assert `Err(Elapsed)`. The name and the module doc are then true again, and the case still differs from the cancel case.

## Observations (not counted against the verdict)

### 1. Close-races-start now keeps every failed store's connections open until the end of the test

`checkpoint_report_tests.rs`, lines 216-237: each failed start's store is held to the end of the test.

- Measured: 21 failed starts left 22 client sessions open on the cluster.
- With 40 failed starts (Go measured 23 of 40), that is about 40 sessions, next to seven other tests running at once.
- The test cluster runs PostgreSQL's default `max_connections` of 100; `scripts/test-postgres` sets only `fsync=off`.
- Before this change, one store was open at a time.

The limit is not reached in my runs, and the change gives each failed start at least Go's 50 ms. But the comment does not say that the stores hold sessions. If "too many clients" ever shows up in the suite, start looking here.

### 2. The slice's commits name no Go commit

None of the slice's commits names the Go commit. The slice ports nothing new, and the deep gate's commit rules passed, so I do not count this.

## Checked and correct

- **Reconnect test** (`reconnect_tests.rs:229-250`).
  - The next back-off is asked for only after a failed attempt, so `asked_back_offs(..).len() > attempt` is a fair end to the poll.
  - Back-off counting is the same as `back_offs` / `next_attempt` already use. `asked_back_offs` is split out with no change to its filter.
  - A false pass is not possible: `recovered()` is read again after the poll.
  - Go (`unreachable_recovery_test.go:361-377`) only asks that the store is eventually OK.
- **Close-races-start** (`checkpoint_report_tests.rs:206-242`).
  - Every failed start still gets at least 50 ms, now with its store alive for the whole wait.
  - The assertions are unchanged, and are at least as strict as Go's (`shared_reader_start_test.go:142-163`).
  - The comment says where the 50 ms comes from.
- **Drop test** (`read_tests/drop_tests.rs:31-66`).
  - The three reads wait at once on a pool of 4 (`read_tests.rs:110`), with the store not started.
  - Measured: 3 lock waiters at once, so no read can time out waiting for a pool connection instead of the lock.
  - Each assertion is kept.
- **Paused-clock fault tests** (`fault_tests/deadline_tests.rs`, `live_start_tests.rs:73-90`).
  - The cases' waits are all `tokio::time` (`all_stores/streamed.rs:44, 88-92`; `live_start.rs:48-51`), so the paused clock measures them.
  - The two bound checks still catch a longer wait (variants above).
  - The three tests that went through `refused!` now assert the case name and the reason. That is stronger than `failure.is_some()`, and it guards against a deadline reached early for another reason.
  - The moved tests are not named in any configuration file.
- **TIDY.md's "2026-12-23, slice T23" claims**: the per-test times, the totals (about 18 s, the 15 s goal not reached) and "test files only" agree with what I measured and read.
