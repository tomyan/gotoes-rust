Commit: 240a1dd29f0493119cc481618c6d3639241096da
Verdict: pass

Second confirm pass. This review covers the diff from 19c4c6b to 240a1dd
and Go d9c89c7 (`/home/user/gotoes`). Both earlier findings stay answered:
`kit_tests.rs` and `served_kit_tests.rs` did not change after 19c4c6b,
where the first confirm pass checked them.

Gate: `scripts/check full` exited 0 on the first run. The test stage
reported `Summary [24.112s] 2646 tests run: 2646 passed, 0 skipped`, and
the stage took 25 s in all.

## New diff

- **`crates/gotoes-postgres/src/database_tests/reader_step_tests.rs:354-399`
  adds `given_rows_below_a_held_sequence_when_the_reader_advances_then_it_takes_them_before_it_waits`.**
  It is a test only. The test:
  - appends two rows, holds sequence 3 and appends row 4;
  - runs one `advance_to_tip` beside a check that the reader's watermark
    reaches 2 and that it holds 2 entries within 1 s;
  - rolls back sequence 3 and wants the advance to end with its watermark
    at 4.

  This is the state Go's `runPartialProgressCases` meets in its live run
  without notifications (`internal/testutil/stream_ordering_progress_cases.go:11-38`):
  committed rows below a held sequence are delivered before the wait. It
  checks the store's reader, not Go's stream API. TIDY.md "2026-12-10,
  slice E9" item 7 records it as such.
  - Every wait in the test has a deadline: `taken` runs under
    `tokio::time::timeout` of 1 s, and the whole step runs under `within`
    (`STEP_DEADLINE`, 1.5 s).
  - The rollback happens whether `taken` ends in time or not, so the
    advance cannot hang on the held sequence.
  - The test's comment says what the test does.
- **TIDY.md items 7 and 8.** Item 7 now names the new test and why it is
  needed. Item 8 records, for the lead, that nothing checks the test
  fixtures' own behaviour: `RunningClock` following a move of the suite's
  clock, or the served factory's lookup by URL and its stop of earlier
  servers. Both statements are true of the code as it stands.

## Findings

None that changes behaviour, public API or the truth of a statement.

One note that does not change the verdict: the 1 s at
`reader_step_tests.rs:383` has no stated source. It sits inside the file's
`STEP_DEADLINE` of 1.5 s, which bounds it. `CLAUDE.md` asks every wait to
say where its number came from. A short comment there would meet that.
