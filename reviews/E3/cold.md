Commit: f8e375e6770740fdd9e28a84d526a2a6cd33c82e
Verdict: pass

Re-confirmation of slice E3 at f8e375e, after the confirm pass at
ba269e4.

`scripts/check full` (`CARGO_BUILD_JOBS=4`), run with nothing else using
the CPU, exited 0. The tests stage took 18 s; nextest's summary reads
16.5 s for 1959 tests, all passing, none skipped. The earlier 28.8 s
(round 3) was therefore load on the machine, not the suite.

## What changed since ba269e4

- **The other commits.** 5c3f04d, 75f7835 and 5841b2b change only
  `reviews/` and `TIDY.md`.
- **The merge 5b88610** (main d256e70: tidy-T11 and slice D1b) changes
  nothing under `crates/gotoes-postgres`. `public-surface.txt` and
  `public-items.txt` are unchanged:
  `git diff ba269e4 f8e375e --stat -- crates/gotoes-postgres` lists only
  the test file below.
- **f8e375e** is a `test:` commit. It adds one test to
  `src/database_tests/read_tests/seam_tests.rs`, which refuses the
  adversary's capped survivor c03 (`reviews/E3/adversary.md`).
  - The test makes two reads on one counted store, within the persisted
    watermark's one-second cache (`WATERMARK_REFRESH`).
  - It asserts that the second read takes one connection fewer than the
    first, because it sends no watermark load.
  - If the two reads take longer than the cache's second, the test fails
    with a message saying that this run cannot tell, rather than
    skipping. It took well under that here.
  - It changes no library code.

## Findings

None.

## Record of earlier rounds

- **Round 1 (0353d0b), fail, 7 findings.**
  1. A first row that does not scan ended the stream with no error.
  2. The stream's error rules had no test.
  3. A missing connection lost Go's text for each call.
  4. `#[expect(dead_code)]` reasons were false after the slice.
  5. The `wait_for_sequence` cadence was documented as Go's ticker.
  6. The at-least check ran again after a later step failed.
  7. `store.rs` docs had been made untrue.

  All were resolved at f27d751, finding 3 in part.
- **Round 2 (f27d751), fail, 1 finding.** A deadpool source's cause was
  written twice. Resolved at ba269e4.
- **Round 3 (ba269e4), pass, no findings.**
