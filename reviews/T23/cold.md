Commit: 3b39cd579caefad5e9588de51e5377f209119064
Verdict: pass

Cold review of slice T23 (a faster test suite), round 4 (confirm). Round 3 passed 7bb6341 with no findings. Since then:

- 4660839: the adversary's round 2 report.
- 26d5e14: a merge of origin/main 12e0965 (slice Q2).
- 422d974: `NEVER_STARTED_BOUND` is now 5 s, checked with `<=`.
- 3b39cd5: a merge of origin/main 034704c (a factoring review).

I reviewed `git diff origin/main 3b39cd5`, where origin/main is 034704c, and both merges with `--cc`.

## What I ran

All of this was in a scratch worktree with its own target directory, under the shared lock. The worktree and the target were removed afterwards.

- `scripts/check full` on 3b39cd5: exit 0 ("full gate passed").
- Instrumented to print `took`, run 30 times:
  - `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`: passed every time, and `took` was exactly 5 s in all 30 runs;
  - `streamed_reports_a_writer_whose_append_never_returns`: exactly 4 s in all 30 runs.
- Variants of `start_of`'s timeout (`query_start.rs:45`), with the message left at "within 5s", reverted afterwards:
  - `DEADLINE + 1 ms`: the test fails, "took 5.001s";
  - 7 s (the adversary's N4): the test fails, "took 7s".

## The merges

- Nothing of T23 was lost. I compared the slice's crate diff against its old base (`git diff c6b0e14 7bb6341 -- crates`) with its crate diff now (`git diff origin/main 3b39cd5 -- crates`). The only differences are:
  - Q2's rename, `live_start` to `query_start`, in two lines of a comment in `fault_tests.rs` and in the file name;
  - 422d974's change to the bound.
- Nothing of Q2 was lost:
  - `query_start_tests.rs` against origin/main differs only in T23's import change, the bound, and the paused-clock test. Q2's `refused!` list is kept as it is, including its changed `historical_*` rows.
  - `fault_tests.rs` against origin/main differs only in T23's removal of four tests (moved to `deadline_tests.rs`) and the `mod deadline_tests;` line.
- TIDY.md: `git diff origin/main 3b39cd5 -- TIDY.md` adds 104 lines and removes none, so Q2's section and the factoring review's section are whole. T23's section matches its text at 7bb6341, apart from items 5 and 7, which 422d974 changed.
- The 3b39cd5 merge touches only TIDY.md and `reviews/factoring/`, and its resolution only orders the sections.
- Since 7bb6341, no library code, `scripts/`, `.config/`, `clippy.toml` or `Cargo.toml` file has changed. The commit kinds are `docs:`, `merge:`, `test:` and `merge:`.

## 422d974's exact bound

- The claim is true and the test is not flaky.
  - The case runs on a current-thread runtime with the clock paused (`deadline_tests.rs`, `failure_on_paused_time`).
  - The start that never comes stays pending. Tokio moves the clock straight to the 5 s timeout, so `took` is exactly `DEADLINE`. Machine load does not change it (30 of 30 runs).
  - `<=` is needed, because the measured value equals the bound.
  - Any wait longer than 5 s, down to 1 ms longer, now fails the test (variants above). This closes N4.
- The comment at `query_start_tests.rs:73-78` is true as measured. It says "the 5 s its message names, and no more"; "takes exactly that (measured)"; and that nothing else in the case waits on a timer.

## TIDY.md's T23 claims after the merges

- Item 5 is true. The test is named under its new name (`query_start_tests::...`) and its old one. "`HUNG_WRITER_BOUND` is checked as before" holds. "`NEVER_STARTED_BOUND` is now the 5 s deadline exactly" holds (measured).
- Item 7 states N3 correctly as open, and as a gap on main that the slice did not make. No fault test holds a store whose snapshot-time append is slow but within the bound. N4 is correctly stated as closed.

## Earlier findings

Round 2, finding 1 (bounds looser than the messages) was answered at 7bb6341. 3b39cd5 still has `deadline_tests.rs`'s `SNAPSHOT_BOUND` and `CLOSE_BOUND` checks unchanged, and the full gate passes.

## Findings

None.

## Observations (not counted)

1. `HUNG_WRITER_BOUND` (`deadline_tests.rs:133-137`) is still `< 5 s`, but on the paused clock the case takes exactly 4 s (measured). A join that waits up to just under 3 s, under a message that says 2 s, would pass. This is the same kind of gap as N4.
   - The slice did not make it: main has the same 5 s bound, on the real clock.
   - Its comment is true: a 3 s join is refused.
   - TIDY's "checked as before" is true.
   - The other four deadline tests are now exact; this one is not.
2. TIDY.md's "Before" measurement (T23 section, the deadlines paragraph and the timings table) still says "the live start suite" and `live_start_tests::...`. These record the run at the old base, before Q2. Item 5 gives the new name.
3. `SNAPSHOT_BOUND` and `CLOSE_BOUND` are literals, not references to `SNAPSHOT_WAIT_BOUND` and `CLOSE_WAKE_BOUND`. The same is true of `NEVER_STARTED_BOUND` and `DEADLINE`. Nothing is wrong at this commit.
