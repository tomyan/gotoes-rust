Commit: 383a2815a19625d6684aa85935cfd653f4b92a0d
Verdict: pass

Confirm pass of the cold review of slice SR1 (`gotoes::query_rules`) at
383a281. I read `git diff 9286009 383a281` and rechecked the slice against
`git diff 5211ab4 383a281`. Go reference: d9c89c7. The first round
reviewed 9286009.

## Gate

I ran `scripts/check full` in the scratch worktree `sr1-cold-confirm` at
383a281, with its own target directory and `CARGO_BUILD_JOBS=2`. It exited
0: 3086 tests passed in 21.7 s, and the doc tests, docs and dependencies
stages were ok.

Three earlier runs exited 1, each at the tests stage only:
- in the first, the `gotoes-postgres` golden test
  `buffer::tests::golden::every_script_with_a_rust_form_...` went past
  nextest's 10 s per-test limit;
- in the next two, the 30 s budget killed 12 tests.

The load average was 7.9 to 12 on 4 cores during those runs, with a
test-adversary run going on at the same time. `gotoes-postgres` is outside
this slice, and `cargo nextest run -p gotoes -p gotoes-memorystore` passed
all 709 of its tests in 4.2 s.

## Earlier findings

1. **The comment in `query.rs` named the deleted `starts`: resolved.**
   `crates/gotoes-memorystore/src/query.rs:56-59` now says the start is
   the one `ResolvedStart::start_after` gives for `Now`, the highest
   sequence assigned. This matches `Start::Now => Self::at(highest,
   highest)` (`crates/gotoes/src/store/query_rules/start.rs:47`) and
   `after: state.highest` (`query.rs:62`).
2. **`MAPPING.md` named a `live/cursor` module that was gone in R1's form:
   resolved.**
   - The preamble (`MAPPING.md:269`) now lists `selection.rs`,
     `latest_schema.rs`, `visibility.rs`, `window.rs` and `start.rs`, and
     says that R1 moved `live/cursor.rs` into `start.rs`.
   - The memory-store row (`MAPPING.md:278`) now says `start` holds what
     was `live/cursor` before R1.
   - Both statements are true: `live/cursor.rs` exists at 9da9622 and not
     at 5211ab4.
3. **"Keeps only the window's ends": resolved, and my first-round finding
   overstated the case.**
   - The fields of `ResolvedStart` (`start.rs:22-27`) hold only
     `position`, `start_after`, `window` (a count and two ends) and
     `latest`. The one `WindowEnd` for each selected event (`start.rs:78`
     and `88`) is a local value inside `new` that is dropped when `new`
     returns.
   - So the old text was true of what a resolved live start holds. My
     finding was true only of the memory `new` uses while it reads.
   - The new text of `into_latest` (`start.rs:152-154`) and its row
     (`MAPPING.md:277`) says a live query keeps no event, only the
     sequence and creation time of each event in the window. That is true
     of `new` while it reads, apart from one detail. When the query has a
     `limit` below `n`, `new` holds the sequence and time of all `n`
     events it read, not only the `limit` in the window. The text then
     cuts those down to the window's two ends.
   - The statement that matters, that a live query holds none of the
     events it was handed, is true in both texts. I record this as a note,
     not a finding: neither text claims anything the API depends on.

## The changes since 9286009

- `crates/gotoes-memorystore/src/live/reported_start_tests.rs:184-210`
  adds a test and changes no existing test. After the newest event is
  erased, a `Now` stream, and a `LatestN` stream (live and historical)
  that selects nothing, report the highest sequence assigned (2), not the
  highest stored. This matches the `ResolvedStart` row, with founder
  decision 94 and `highest` passed as `state.highest`. The test is marked
  "New (slice SR1 ...)", not as ported, which is correct: Go has no such
  test.
- `crates/gotoes/src/store/query_rules/boundaries_tests.rs`: this slice
  created the file. Two tests now put a `received` event before the first
  revision, so the boundary sits above sequence 1. One new test checks
  that two filters accepting the same revision both take it as their
  boundary (selected `[3, 4]`). That case runs the `unresolved` count for
  both filters at `boundaries.rs:64-68`. The expected values agree with
  Go's `resolveLatestSchemaBoundaries` and `eventMatchesQuery`
  (`memorystore/latest_schema.go:10-60`).
- No library code changed except the two documentation fixes above. The
  public surface is unchanged since 9286009, and the first round's
  findings on behaviour, rows and idiom stand: no behaviour difference
  from Go beyond decisions 90, 92 and 94, and the public items match their
  rows.

## New findings

None.
