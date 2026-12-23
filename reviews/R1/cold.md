Commit: a54d94379e9a801d3b94f431c0baf18f6218e76d
Verdict: pass

Cold review, seventh confirm pass, of slice R1, against Go `d9c89c7`, founder decisions 92 to 94, the rows of `MAPPING.md` "The resolved start of a stream, and where a `LatestN` stream starts (slice R1)" and `TIDY.md` "2026-12-23, slice R1" items 13 to 16. The previous pass passed at `3d2a5a2`. Since then there is a docs commit, `dfb4e98` (the seventh-round reviews), and a `slice(R1):` commit, `a54d943`, which adds checks for four mutants that the push's mutation gate found surviving in testkit code.

`scripts/check full` exited 0 on the first run. I ran it in a scratch worktree at `a54d943`, with its own target directory and `CARGO_BUILD_JOBS=2`. 3035 tests passed and 0 were skipped, in 23.3 s. That is two more tests than at `6051a12` (3033), which matches the two new `refused!` tests. I removed the worktree afterwards.

## What changed since 3d2a5a2

Outside `reviews/`, `git diff --stat 3d2a5a2 a54d943` touches `TIDY.md` and three files under `crates/gotoes-testkit/src/contract/`. No store or `gotoes` library code changed, and no public item changed.

- `contract/resolved_start.rs:134-135`: `hour_before` is now the literal `datetime!(2026-12-03 8:30 UTC)`, with the comment "An hour before the case's clock." The case's clock is `ManualClock::default()`, which starts at `ManualClock::DEFAULT_START`, `datetime!(2026-12-03 09:30 UTC)` (`crates/gotoes-testkit/src/clock.rs:75`, checked by `clock/tests.rs:79`). So the literal is one hour before it, and the comment is true.
- `contract/resolved_start.rs:154`: the interval's upper bound is now `earliest + made.elapsed()`, where `earliest` is `Clock::now(&clock) - ten_minutes` (line 151). The old bound was `Clock::now(&clock) + made.elapsed() - ten_minutes`. The clock is a `ManualClock` that nothing advances between the two reads (only `reported` runs between them, and it does not touch the clock), so both reads of `Clock::now(&clock)` give the same instant and the two bounds are equal. The comment above (lines 146-148) says the time is no earlier than the case's clock and no later than that plus the real time passed since the store was made. Read with "less the interval", from the case's doc, that matches the two bounds.
- `contract/resolved_start/reopened.rs:15`: `each_case` goes from `pub(super)` to `pub(in crate::contract)`, so that the fault test in `contract/fault_tests/` can call it. It is still crate-private.
- `contract/fault_tests/resolved_start_tests.rs:130-132`: two `refused!` tests. `resolved_start_runs_its_cases` runs the whole suite under `Fault::LatestNStartNone`, which `latest_n_with_matches`, the suite's first case, refuses (`resolved_start_tests.rs:24`). `reopened_runs_each_case` runs `reopened::each_case` under `Fault::StartTimeAlwaysNone`, which `reopened_from_an_interval`, its first case, refuses (`resolved_start_tests.rs:103`). Each test fails if the runner runs nothing, which was the surviving mutant.
- `TIDY.md` items 15 and 16 record the adversary's round-7 survivors V5 (class (a)) and V6 (class (b)) for a later slice, under the adversary's cap. Each names the code, says why it survives and gives the test that would refuse it. I checked V6's claim against `reported` and the faults: no `Fault` refuses `start_time` alone (`contract/faulty_tests.rs`), so a store that did would fail the case on the 5 s deadline, as the item says.

## Earlier passes' checks of the whole slice, still holding at a54d943

None of the files these checks rest on changed in `git diff 3d2a5a2 a54d943`, nor in `git diff 6a83504 6051a12`.

- The doc of `LiveRead::start` (`crates/gotoes-memorystore/src/live.rs:71-73`) says the reported start "is not always the position" for an `AfterSeq` or `LatestOfSchemaType` start. That is true. For `AfterSeq` the reported start is `Some(seq)` and the position is `None`. For `LatestOfSchemaType` the reported start is `boundary_start()` and the position is `None`. Those two can both be `None`. `Now` and `LatestN` set both values the same.
- `MAPPING.md:257` (the `LatestN` row), `latest_n_live`'s doc (`crates/gotoes-postgres/src/ordered_reader/live.rs:76-84`) and `TIDY.md` item 13 name both cases where Go's position would let a live `LatestN` stream deliver at or below its reported start. One is a clock that went back. The other, on PostgreSQL only, is a store clock behind the database's. The memory store's `Starts::position` doc (`crates/gotoes-memorystore/src/start.rs:26-38`) names only the clock. That is true there, because the memory store has no second clock.
- `given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start` (`crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs:282-312`) refuses `dc5b3bb`'s position. An earlier pass checked this with a scratch variant. The test's wait has a deadline (`DELIVERY`).
- The module doc of `reported_start_tests.rs:1-7` agrees with `start_live` (`ordered_reader/live.rs:54-72`):
  - `Now` reports and reads from the bound, as Go does.
  - A non-empty `LatestN` window reports and reads from `first - 1`, which is Go's `startBeforeLatestN` (`postgresstore/ordered_reader.go:167-179`).
  - An empty `LatestN` window reports and reads from the bound.
  - `LatestOfSchemaType` reports `boundary_start` and reads from Go's position.
  - Every other start reports the position.
- The slice departs from Go in one place: a live `LatestN` stream reads on from the start it reports, and Go reports no start. That departure is recorded in the approved rows and in `TIDY.md` item 13, with the question for the founder, as the rules require for behaviour Go leaves open. `TIDY.md` item 14 records the adversary's round-5 survivor E (class (b)) for a later slice.

## Findings

None.

## Observations that change no behaviour

- The comment on the two new tests (`resolved_start_tests.rs:130`) says "the reopened cases' runner runs each", and the test is named `reopened_runs_each_case`. What `each_case` does matches that, but the test checks less: it fails only when `reopened_from_an_interval` is not run, because the fault it uses is refused by that case first. Removing the second or third call in `each_case` would not fail it. The same holds for `resolved_start_runs_its_cases`, which checks only the first case. The comment describes the runner, and the runner does what it says, so I do not count this as a finding. It is the same reading earlier passes took of `a_refused_start_fails_with_the_refusal`.
- A standing condition from earlier passes and `reviews/R1/rows.md`: the rows are still `proposed`. Before the slice lands, it needs the founder's answers on `TIDY.md` items 1 and 13 and on the proposed `PROTOCOL.md` text.
