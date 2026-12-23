Commit: 396bf290ca3987397e78ae12230b39a8b3d11d33
Verdict: fail

Cold review, fourth confirm pass, of slice R1, `git diff d7b0ab9 396bf29`, against Go `d9c89c7`, founder decisions 92 to 94, the rows of `MAPPING.md` "The resolved start of a stream, and where a `LatestN` stream starts (slice R1)" and `TIDY.md` "2026-12-23, slice R1" item 13. The previous pass failed at `d96da7b` with three findings. `396bf29` is the fix commit (`git diff d96da7b 396bf29`).

`scripts/check full`, run in a scratch worktree at `396bf29` with its own target directory and `CARGO_BUILD_JOBS=2`, exited 0 on the first run: 3031 tests passed, 0 skipped, in 21.6 s.

## The previous pass's findings

1. **Fixed.** The `LatestN` row (`MAPPING.md:257`), `latest_n_live`'s doc (`crates/gotoes-postgres/src/ordered_reader/live.rs:76-84`) and `TIDY.md` item 13 now name both cases: a clock that went back, and, on PostgreSQL, a store clock behind the database's, with the store's clock judging expiry in the live read and the database's judging the window. The founder's question in item 13 names both. The memory store's `Starts::position` doc (`crates/gotoes-memorystore/src/start.rs:26-38`) still names only the clock. That is true there: the memory store has no second clock.

   The new test `given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start` (`crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs:282-312`) runs the store on a `ManualClock`. Its default start is 2026-12-03 09:30 UTC (`crates/gotoes-testkit/src/clock.rs:75`), and the test asserts that this plus one minute is before the real time. The event expires at that time, so the window SQL at `NOW()` finds it expired while the buffer, at the store clock, does not. I checked that the test refuses the position of `dc5b3bb`. In a scratch variant, `start_live` keeps the reported start at the bound but sets the position to 0 for an empty `LatestN` window. The test then fails at its last assertion, delivering `expiring` where it expects `later`. The other `LatestN` tests pass under that variant. So `TIDY.md` item 13's "it refuses dc5b3bb's position" is true. A second variant that also reports 0 fails at the start assertion (`None` against `Some(1)`), as does `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`.

2. **Fixed, but the new text is not quite true. See finding 1 below.** `LatestN` is out of the list in the doc of `LiveRead::start`.

3. **Fixed.** The module doc of `reported_start_tests.rs:1-7` now says the reported start is the position Go's `startLive` resolves, except for `LatestOfSchemaType` (its boundary start) and an empty `LatestN` window (the bound, which the stream reads on from). I checked that against `start_live` (`ordered_reader/live.rs:54-72`). `Now` reports and reads from the bound, as Go does. A non-empty `LatestN` window reports and reads from `first - 1`, which is Go's `startBeforeLatestN` (`postgresstore/ordered_reader.go:167-179`). `LatestOfSchemaType` reports `boundary_start` and reads from Go's position. Every other start reports the position.

## Findings

1. **`crates/gotoes-memorystore/src/live.rs:71-73`: the doc of `LiveRead::start` now says the reported start "for an `AfterSeq` or `LatestOfSchemaType` start is not the position". That is not always so.** At `d96da7b` it said "is not always the position". The fix took out `LatestN` and also changed "not always" to "not". For `LatestOfSchemaType`, `starts` gives `unread(selection.boundary_start())` (`start.rs:61`), so the position is `None`. `boundary_start` is also `None` when the read has several filters, or a filter whose schema types leave the type out, or no boundary, or a boundary at sequence 1 (the `LatestOfSchemaType` row). In those cases the reported start and the position are both `None`, and they are the same. For `AfterSeq` the statement holds, since the reported start is always `Some(seq)` and the position `None`. Fix: "is not always the position", or say it differs only when the start is `Some`. This is a doc comment on a private field, so no behaviour or API changes. But it is a statement the code does not bear out, and the slice's own change introduced it.

## Observations that change no behaviour

- Nothing else in `396bf29` changes code. `git diff d96da7b 396bf29 -- crates/` is only doc comments and the new test. The test has a deadline (`DELIVERY`) on its wait for the watermark, and its comment says it is new and which reviews it comes from.
- Standing condition from earlier passes and `reviews/R1/rows.md`: the rows are still `proposed`. Before the slice lands it needs the founder's answers on `TIDY.md` items 1 and 13 and on the proposed `PROTOCOL.md` text.
- The working tree has uncommitted changes to `TIDY.md`, `reviews/R1/adversary.md` and `reviews/R1/fidelity.md` that I did not make. I reviewed the committed `396bf29` and did not touch them.
