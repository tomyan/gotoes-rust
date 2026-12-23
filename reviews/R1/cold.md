Commit: 6a83504e5d57a0da0c101dfead9ecd689d0cb7b8
Verdict: pass

Cold review, fifth confirm pass, of slice R1, `git diff d7b0ab9 bc53d1b`, against Go `d9c89c7`, founder decisions 92 to 94, the rows of `MAPPING.md` "The resolved start of a stream, and where a `LatestN` stream starts (slice R1)" and `TIDY.md` "2026-12-23, slice R1" items 13 and 14. The previous pass failed at `396bf29` with one finding. `bc53d1b` is the fix commit; `946d9d6`, between them, is a docs commit. I reviewed it as `bc53d1b`; it was then rewritten as `6a83504`, a `tidy:` commit in place of a `slice:` commit because the push refuses a `slice:` commit that adds no test lines, and only the subject and message changed: the two commits have the same tree (`2da3b57`) and the same parent (`946d9d6`), and `git diff bc53d1b 6a83504` is empty, so the reviewed tree is unchanged.

`scripts/check full`, run in a scratch worktree at `bc53d1b` with its own target directory and `CARGO_BUILD_JOBS=2`, exited 0 on the first run: 3031 tests passed, 0 skipped, in 16.7 s.

## What changed since 396bf29

`git diff --stat 396bf29 bc53d1b` touches `TIDY.md`, `crates/gotoes-memorystore/src/live.rs` and three files under `reviews/R1/`. Nothing else changed.

- `crates/gotoes-memorystore/src/live.rs:71-73`: one line of doc comment, "is not the position" back to "is not always the position". No code changed.
- `TIDY.md:1793`: new item 14, the adversary's round-5 survivor E, class (b), left for a later slice under the cap. I checked its statement against the code: PostgreSQL's empty live `LatestN` window reports the open's bound (`latest_n_live`), and no test has a live `LatestN` stream whose `to_seq` is below the watermark and which matches nothing, so a variant lowering the reported start to `to_seq` would only move the reported start and no test would refuse it. The item says that and names the test that would. It changes no behaviour.

## The previous pass's finding

1. **Fixed.** The doc of `LiveRead::start` (`crates/gotoes-memorystore/src/live.rs:71-73`) now says the reported start, for an `AfterSeq` or `LatestOfSchemaType` start, "is not always the position". That is true. For `AfterSeq` the reported start is `Some(seq)` and the position `None` (`start.rs`, `unread(None)` arm); for `LatestOfSchemaType` it is `selection.boundary_start()` with position `None` (`start.rs:61`), and the two agree when `boundary_start` is `None` (several filters, a filter whose schema types leave the type out, no boundary, or a boundary at sequence 1). `Now` and `LatestN` go through `read_from`, which sets both to the same value, so leaving them out of the list is right.

## Earlier passes' checks of the whole slice, still holding at bc53d1b

- The `LatestN` row (`MAPPING.md:257`), `latest_n_live`'s doc (`crates/gotoes-postgres/src/ordered_reader/live.rs:76-84`) and `TIDY.md` item 13 name both cases where Go's position would let a live `LatestN` stream deliver at or below its reported start: a clock that went back, and, on PostgreSQL, a store clock behind the database's. The memory store's `Starts::position` doc (`crates/gotoes-memorystore/src/start.rs:26-38`) names only the clock, which is true there, since it has no second clock.
- `given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start` (`crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs:282-312`) refuses `dc5b3bb`'s position: in a scratch variant at the previous pass, with the position set to 0 for an empty `LatestN` window and the reported start kept at the bound, it failed at its last assertion. Its wait has a deadline (`DELIVERY`). Unchanged since.
- The module doc of `reported_start_tests.rs:1-7` agrees with `start_live` (`ordered_reader/live.rs:54-72`): `Now` reports and reads from the bound, as Go does; a non-empty `LatestN` window reports and reads from `first - 1`, Go's `startBeforeLatestN` (`postgresstore/ordered_reader.go:167-179`); an empty `LatestN` window reports and reads from the bound; `LatestOfSchemaType` reports `boundary_start` and reads from Go's position; every other start reports the position.
- The departures from Go (a live `LatestN` stream reads on from the start it reports; Go reports no start) are recorded in the approved rows and in `TIDY.md` item 13 with the founder's question, as the rules require for behaviour Go leaves open.

## Findings

None.

## Observations that change no behaviour

- Standing condition from earlier passes and `reviews/R1/rows.md`: the rows are still `proposed`. Before the slice lands it needs the founder's answers on `TIDY.md` items 1 and 13 and on the proposed `PROTOCOL.md` text.
- The working tree has uncommitted changes to `reviews/R1/adversary.md` and `reviews/R1/fidelity.md` that I did not make. I reviewed the committed `bc53d1b` and did not touch them.
