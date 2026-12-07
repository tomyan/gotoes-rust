Commit: 468a9156aebdd89fb7ae7fa3a47dd8c7363be7e0
Verdict: pass

Confirm pass of the cold review of slice T14 (base 1d3b20e, Go d9c89c7) after a merge of main.
Earlier passes: c27783c fail (one finding), 2840e74 pass (no finding). 468a915 merges
origin/main at 4f6dce4 (slice T15: `gotoes-server` refactors, `tests/support/loopback.rs`,
`gotoes-client/tests/contracts/remote.rs`) into the slice, after e2f070a (a `docs:` commit with
the second reviews and the adversary's survivors in TIDY.md).

## What was checked

- `scripts/check full` at 468a915, in a clean detached worktree with its own `CARGO_TARGET_DIR`
  (CARGO_BUILD_JOBS=4, under `timeout`): exit 0, "full gate passed", 2403 tests run, 2403
  passed (16.4 s).
- The slice's changes survive the merge unchanged. `git diff 1d3b20e 2840e74` and
  `git diff 4f6dce4 468a915`, both without `reviews/` and TIDY.md, are the same 1701 lines once
  `index` and `@@` lines are set aside: the same 20 files (FACTORY.md, the `gotoes-client`
  Cargo.toml and `tests/client/*`) with the same content. The slice's diff against main still
  changes no file under any `src/` and does not change MAPPING.md, so no public item was added
  or changed. Everything else in `git diff 2840e74 468a915` outside `reviews/` and TIDY.md is
  T15's, as merged from main.
- T15's `contracts/remote.rs` now includes `gotoes-server/tests/support/serve.rs` by `#[path]`.
  It touches no file of the slice (`tests/client` is a separate test binary), and the gate
  builds and runs both.
- TIDY.md's merge. `git diff 4f6dce4 468a915 -- TIDY.md` holds only the slice's additions: the
  "Done" notes on finding 110 (entry 15) and on T13 item 4, the "Done for `gotoes-client`"
  sentence at the end of factoring review 043d866's entry 7 (finding 129), and the section
  "2026-12-07, slice T14" with items 1 to 6. Main's text is kept whole: entry 2 (finding 124)
  and entry 8 (finding 130) read as T15 wrote them ("**Done** by slice T15 ..."), and entry 7's
  own text, before the slice's added sentence, is main's. No conflict markers remain.
- TIDY.md item 6 of "2026-12-07, slice T14" (the capped adversary's survivors). Its seven
  bullets are word for word the seven "Entries for TIDY.md" of `reviews/T14/adversary.md` at
  468a915 (verdict `capped`, round 2 at 2840e74), which names the same seven survivors (n01,
  n02, n03, n07, n11, n12, n13), all class (a), and states that each also passed the tests at
  1d3b20e, as item 6 says. I checked the numbers in the proposed tests against the code and
  tests: `FIRST_WAIT` 100 ms and `LONGEST_WAIT` 5 s (`src/reconnect_waits.rs:8,11`), so n02's
  gaps (100 ms doubling to 3200 ms, then 5000 ms) and n03's starts with a 12 s retry deadline
  (0, 0.1, 0.3, 0.7, 1.5, 3.1, 6.3, 11.3 s; the next would be 16.3 s) are what the code makes;
  n01's third request at 300 ms matches the test client's 500 ms retry deadline
  (`tests/client/live_errors.rs:116-118`); n11's and n12's figures (timeout 150 ms, wait
  400 ms, sum 550 ms; a server at 500 ms refuses `max`, a 550 ms timeout refuses the doubled
  950 ms) match `tests/client/read.rs:271-301`; n13's `support::Reserved` exists
  (`tests/client/support.rs:174`); n07's `read_whole` is `src/exchange.rs:201`.

## The earlier findings

1. `crates/gotoes-client/tests/client/main.rs:6-21` (paused clock claimed exact under any
   load): answered at 2840e74. The file is unchanged by the merge, so it is still answered.

## Findings

None.

## Observations (no change asked)

- `main.rs:6` still says "Every test runs on Tokio's paused clock", and the synchronous
  `#[test]`s in `settings.rs` use no clock. This is harmless (as at 2840e74).
- At review time the working tree had uncommitted changes to `reviews/T14/adversary.md` and
  `reviews/T14/fidelity.md` that I did not make. This review is of the commit 468a915, and of
  `reviews/T14/adversary.md` as committed there.
