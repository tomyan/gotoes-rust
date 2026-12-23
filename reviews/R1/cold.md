Commit: 3d2a5a29ea7085595268eb5840dc988891659eb7
Verdict: pass

Cold review, sixth confirm pass, of slice R1, `git diff d7b0ab9 6051a12`, against Go `d9c89c7`, founder decisions 92 to 94, the rows of `MAPPING.md` "The resolved start of a stream, and where a `LatestN` stream starts (slice R1)" and `TIDY.md` "2026-12-23, slice R1" items 13 and 14. The previous pass passed at `6a83504`. Since then there is a docs commit, `6f9ea81` (the sixth-round reviews), and a `test:` commit, `6051a12`. The `test:` commit adds tests for four mutants that the push's mutation gate found surviving in testkit code the slice wrote.

I reviewed the slice at `6051a12`. It was then rewritten as `3d2a5a2`, a `slice(R1):` commit, with only its subject and message changed, because the push refuses a `test:` commit that changes a file other than a test file, and this one also adds `mod start_time_tests;` to `forwarding.rs`. The reviewed tree is unchanged: the two commits have the same tree (`f5de0ef`) and the same parent (`6f9ea81`), and `git diff 6051a12 3d2a5a2` is empty.

`scripts/check full` exited 0 on the first run. I ran it in a scratch worktree at `6051a12`, with its own target directory and `CARGO_BUILD_JOBS=2`. 3033 tests passed and 0 were skipped, in 25.9 s. That is two more tests than at `6a83504` (3031), which matches the two new tests.

## What changed since 6a83504

Outside `reviews/`, `git diff --stat 6a83504 6051a12` touches three files:

- `crates/gotoes-testkit/src/forwarding.rs`: adds `#[cfg(test)] mod start_time_tests;`. That is the only change outside a test file, and it is test-only. No library code changed.
- `crates/gotoes-testkit/src/contract/fault_tests/resolved_start_tests.rs`: `refused_under` now takes the case's name. It fails unless the case fails, and unless the failure text contains `"{name}:"`. Each call passes the name that `resolved_start::case` builds for that case and delivery: `ResolvedStart/Historical/...` for `Delivery::default()`, `ResolvedStart/Live/...` for `Delivery::Live`, and `ResolvedStart/Live/Reopened...` for the three reopened cases. I checked each name against the `named(case(...))` call in `resolved_start.rs` and against `reopened.rs`. `named` (`contract/support.rs:75`) panics with `contract case failed: {name}: {message}`, so a match on `"{name}:"` is a true check that the case named itself. The new test `a_refused_start_fails_with_the_refusal` runs `latest_n_with_matches` on `Delivery::Live` under `Fault::StartAlwaysRefused`. Under that fault `start_after` returns `Err(StoreClosed)` (`contract/faulty_stream_tests.rs:226-229`). The test asserts that the failure contains `the start refused`, the text of the refused arm of `reported` (`resolved_start.rs:68`).
- `crates/gotoes-testkit/src/forwarding/start_time_tests.rs` (new): a `ForwardingStore` over a started `MemoryStore` gets a historical query from `Start::Time(2026-12-01 09:00 UTC)`. The test asserts that `start_time` returns `Ok(Some(from))` within a 2 s deadline. The wait has a deadline, and its comment says where the number comes from (an in-memory store). The module doc says there is no Go test and that the case is new, which is true: the forwarding store exists only in the testkit.

I checked that the new checks catch the mutants. In the scratch worktree I applied each of these four variants in turn and ran the eight tests of `resolved_start_tests` and `start_time_tests`. Each variant failed at least one test, and the tree passed again with it reverted:

- `case` returns `String::new()`: the four tests whose names carry a delivery fail.
- `case` with `==` changed to `!=` (Live and Historical swapped): the same four tests fail.
- The refused arm of `reported` deleted, so a refusal falls through to "no start reported": `a_refused_start_fails_with_the_refusal` fails.
- `ForwardedStream::start_time` returns `Ok(None)` for a forwarding stream: `given_a_stream_from_a_time_then_it_passes_on_the_start_time` fails.

The comments say true things. `refused_under`'s doc says the failure names the case, and it checks exactly that. The comment on `a_refused_start_fails_with_the_refusal` says the store refuses "each case" with the refusal. The test runs only one case, but every case reads its start through `reported`: the cases in `resolved_start.rs`, and `reopened.rs:56` for the reopened cases. So the statement holds for each case, and the test checks it on one of them.

## Earlier passes' checks of the whole slice, still holding at 6051a12

None of the files these checks rest on changed in `git diff 6a83504 6051a12`.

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

- A standing condition from earlier passes and `reviews/R1/rows.md`: the rows are still `proposed`. Before the slice lands, it needs the founder's answers on `TIDY.md` items 1 and 13 and on the proposed `PROTOCOL.md` text.
- The working tree has an uncommitted change to `reviews/R1/fidelity.md` that I did not make. I reviewed the committed `6051a12` and did not touch it.
