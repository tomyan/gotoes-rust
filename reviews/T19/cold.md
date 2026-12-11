Commit: a271b630fea805d70f830451e04fb9d715f40fd6
Verdict: pass

Cold review of slice T19, confirm pass. Diff 2cc97bc..a271b63 (d12bfb3,
7351eca, 47dfe5f `test:`; 65afcb4, f55f2c3, a271b63 `docs:`). Go reference:
/home/user/gotoes at d9c89c7. The first round was at 65afcb4 (verdict fail,
six findings).

## What was checked

- `scripts/check full` at a271b63: exit 0 ("full gate passed").
- Scope is unchanged since the first round. No public item, no library code
  and no `MAPPING.md` row changed. Since 65afcb4 the changes are
  `listener_tests.rs`, `fault_tests.rs` (a comment), `TIDY.md`,
  `docs/measurements/2026-12-10-batch-append.md` and `reviews/T19/`.
- The listener test at 47dfe5f was checked in a scratch worktree at
  a271b63:
  - Unmutated: `listener_tests` passed 5 runs of 5.
  - X1 (`notify_waiters` in `keep.rs`): the test fails 2 runs of 2, at the
    final `wake.notified()`, after 2.6 s.
  - M2: still refused, at `listener_tests.rs:213` ("no wake after a refused
    attempt").
  - M3b: still refused, at `:207` ("no wake at the loss").
- The test no longer asserts `listening == 1` after the wake. It waits for
  the new `LISTEN` first, so the order it checks is the same as before,
  apart from the race the old form also had.
- I also tried a wake given in `attempt` once connected but before the
  `LISTEN` reply. The test refuses it through the open's wake ("no wake at
  the loss").
- The new test's 200 ms sleep is not a wait without a deadline: the wake is
  then awaited within `WAIT`. The comment says where the figure comes from.
- Report claims checked against the repository:
  - `schema.rs:117` has the unique constraint on the whole key, and
    `schema.rs:91` the index on `(owner, namespace)`.
  - Every event the harness appends has one namespace
    (`gotoes-bench/src/quote.rs:60`) and the default owner.
  - The section 4 medians in the new sentence match `bench/summarise` as
    checked in the first round.
- The new auto_explain run's figures (batch of 10: median 5.4 ms, p90
  23.6 ms, the two plans, the late and early medians) cannot be checked:
  the report does not claim the log was kept. They are consistent with the
  section 1 and 4 figures, and the report says what was and was not logged.

## Earlier findings

1. Report line 75, "four to five times faster": fixed. Line 83 now gives
   the medians for each size, and they match the raw lines (100:
   13.95 to 3.72 and 17.59 to 3.62 ms; 10: 2.60 to 0.885 and 2.52 to
   0.882 ms; 1: 0.656 to 0.633 and 0.515 to 0.506 ms).
2. "A batch of 1 or 10 has a plan that uses the index": fixed. The
   sentence is removed. A second run logging every plan now backs a new
   account of batches of 10: two plans, neither on the unique key. Batches
   of 1 are stated as not logged. TIDY item 3 and recommendation 3 now
   cover batches of 10.
3. "The thousandth, about halfway through the Rust run": fixed. Line 50
   now says "so late in that run, since only statements over 20 ms were
   logged", and that the log was not kept.
4. `TIDY.md` "over 2100 appends": fixed. It now reads "over the 2000
   counted appends".
5. `listener_tests.rs:190-191`: fixed. It now reads "waits on `notified()`
   for 100 ms and finds it not ready", which agrees with `not_woken`.
6. `fault_tests.rs:455`: fixed. It now reads "would take the case past it".

## Findings

None.

## Not findings, noted

- `TIDY.md` T19 item 1 now records X1 and how the test refuses it. Item 2
  (class (b) survivors left) is unchanged and still stands.
- Recommendation 3's added sentence, that the lookup "should be one the
  unique index on the whole key serves", is a recommendation for the
  founder, not a claim about the code. The `aggregate` index (`schema.rs:93-96`)
  would also narrow the lookup. This does not make the sentence false.
- `reviews/T19/fidelity.md` has an uncommitted change in the working tree
  that is not from this review. It was left as found.
