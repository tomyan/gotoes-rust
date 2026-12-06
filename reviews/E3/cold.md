Commit: e9d423143bcfd17db14a3655c173762c01e32d1a
Verdict: pass

Confirm at e9d4231 (2026-12-05), the merge of `origin/main` at ee439ff
(slice B4) into `slice-E3`, without conflict. `git diff 6fa5de6 e9d4231
--stat` changes no file in `crates/gotoes-postgres`; besides
`reviews/E3/`, the merge brings B4's `gotoes-server` routes and tests,
`reviews/B4/`, B4's rows in `MAPPING.md` and B4's section in `TIDY.md`.
`MAPPING.md`'s diff is exactly main's own change since the merge base
(two hunks, B1's and B4's route rows), so E3's rows are intact. `TIDY.md`
adds only B4's section; the E3 section is identical to 6fa5de6's and the
B2 and B4 sections to ee439ff's. `timeout 900 scripts/check full` exited
0. The review at 6fa5de6 below stands.

Confirm at 6fa5de6 (2026-12-05), the merge of `origin/main` at 9eca694
(slice B2) into `slice-E3`. `git diff 25a54d4 6fa5de6 --
crates/gotoes-postgres` changes four files. `buffer/tests.rs` and
`internal_row/tests.rs` come from B2 as on main. The merge's own changes:
`event_row.rs` builds the metadata with `EventMetadata::new(seq, key,
created, schema_type).with_origin(origin)`, the origin still read from
columns 10 and 11 (`with_origin` replaces the default origin,
`gotoes/src/event/builder.rs`), and `query_stream/tests.rs` drops the
`Origin` argument. Behaviour is unchanged; the every-field test in
`database_tests/read_tests/selection_tests.rs` asserts the read origin
(`user:dispatcher`, agent `agent:pricing`) and passes. `MAPPING.md` is
exactly the clean three-way merge of 0df1daf and 9eca694 (`git
merge-file`, no conflict, identical to the file at 6fa5de6), so E3's rows
are intact. `TIDY.md`: the E3 section differs from 25a54d4's only by the
new item 12, and the B2 section is identical to 9eca694's. Item 12 is
accurate: `gotoes_postgres::Error` still overrides `existing_seq`,
`conflict_reason` and `batch_position` and gives no `held_store_error`, so
its `detail()` is `None`. One wording note, not a finding: item 12's
"`EventMetadata::new`'s fourth-argument form" means its four-argument form.
`timeout 900 scripts/check full` exited 0 (2006 tests, all passing). The
review at 25a54d4 below stands.

Confirm at 25a54d4 (2026-12-05). `git diff --stat 9798fe0 25a54d4`
touches, besides `reviews/E3/` (commit 7bb76f7), only three test files:
`read_tests.rs`, `read_tests/fill_tests.rs` and `read_tests/seam_tests.rs`
under `crates/gotoes-postgres/src/database_tests/`. No library code
changed. The two cached-watermark fill tests now read through a store
whose clock (`HeldInstant`) holds its monotonic time still, and the seam
test for c03 takes `StepClock::new(Duration::ZERO)`; each wall-time check
against `WATERMARK_REFRESH`, which refused a slow run, is gone. Every
assertion on results is kept, and the reads that need the cache go through
the store that holds it, so a slow setup no longer fails the tests. The
held clock removes no deadline: the reads go through `read_all` within `READ_DEADLINE`, and `event_by_seq` does not
wait (`store/read.rs` `read_event_by_seq`). The comments are plain,
literal and in British spelling. The three tests pass
(`cargo nextest run -p gotoes-postgres`, filtered to them); the full and
deep gates were not run on this confirm, as instructed; the commit's hook
ran the fast gate. The review below stands.

Confirm at 9798fe0 (2026-12-05). `git diff --stat f8e375e 9798fe0`
touches only `TIDY.md` and `reviews/E3/`, so no code or test changed.
`TIDY.md` slice E3 item 11 now records c03 as refused; the test it names,
`given_two_reads_on_one_store_within_a_second_then_the_second_does_not_load_the_watermark_again`,
is in `crates/gotoes-postgres/src/database_tests/read_tests/seam_tests.rs`,
and the text is plain, literal and in British spelling.
`timeout 300 scripts/check fast` exited 0 (1959 tests, all passing). The
review at f8e375e below stands.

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
