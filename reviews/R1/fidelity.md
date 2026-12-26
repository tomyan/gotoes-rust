Commit: b1514af2bfa83e904dc1a94979008db59549ef8d
Verdict: pass
Tenth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff 7313cc7 b1514af`, against the Go checkout at `d9c89c7`. The previous pass passed at `7313cc7`. Its text follows this section unchanged, except for its first two lines, which this section's first two lines replace. The mapping of Go tests to Rust tests below is unchanged.

## What changed since `7313cc7` (this pass)

`git diff --stat 7313cc7 b1514af` lists `PLAN.md`, `TIDY.md`, `spec/README.md` and three files under `reviews/R1/`. `git diff 7313cc7 b1514af -- crates golden` is empty. No test, no test data and no library code changed, so no Go-derived test was removed or weakened and no Rust test gained an assertion. As instructed, I did not run the suite.

The document changes are wording only. They restate the case of founder decision 103 that is still open:

- `PLAN.md` decision 92 now says that decision 103 replaces the per-filter rule with one boundary for the whole stream. It states the open case as: unless every filter's schema types are empty or hold the type, the boundary event can be one that no filter accepts with its schema types, and a resume from one below it does not select it again.
- `TIDY.md` "2026-12-23, slice R1" item 1 says the same and adds a second example: filter A (namespace `carrier_a`, `schema_types` `["quote_accepted_v1"]`) with filter B (namespace `carrier_b`, `schema_types` `["quote_requested_v1"]`), when the latest `quote_requested_v1` event is in `carrier_a`.
- `spec/README.md` finding 1 changes "when a filter's schema types are empty or hold the type" to "when every filter's schema types are empty or hold the type", and restates the open case to match.

None of these changes what R1 builds or what its tests check. R1 still reports a start only for a query of at most one filter whose schema types are empty or hold the type, and its tests check that. The open case is about the rule slice LB1 will build. That behaviour exists only in Rust (Go reports no resolved start, GO-FINDINGS 30 and 31), so no Go test maps to it.

Ninth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff e896927 7313cc7`, against the Go checkout at `d9c89c7`. The previous pass passed at `e896927`. Its text follows this section unchanged, except for its first two lines, which this section's first two lines replace. The mapping of Go tests to Rust tests below is unchanged.

## What changed since `e896927` (this pass)

`git diff --stat e896927 7313cc7` lists `PLAN.md`, `TIDY.md`, `spec/README.md` and three files under `reviews/R1/`. `git diff e896927 7313cc7 -- crates golden` is empty. No test, no test data and no library code changed, so no Go-derived test was removed or weakened and no Rust test gained an assertion. As instructed, I did not run the suite.

The document changes are wording only:

- `PLAN.md` decision 92 and `spec/README.md` finding 1 now say that decision 103 settles the several-filter case, and that one case stays open for the founder before slice LB1: a stream whose every filter's schema types leave the type out delivers the boundary event, and a resume from one below it does not select it again.
- `TIDY.md` item 1 records that open case; item 13 is marked decided (the founder kept R1's live `LatestN` behaviour, decision 94, `GO-FINDINGS.md` 33).

None of these changes what R1 builds or what its tests check. R1 still reports a start only for a query of at most one filter whose schema types are empty or hold the type, which its tests check; the open case concerns LB1's future rule and is Rust-only (Go reports no resolved start, GO-FINDINGS 30 and 31), so no Go test maps to it.

Eighth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff a54d943 e896927`, against the Go checkout at `d9c89c7`. The previous pass passed at `a54d943`. Its text follows this section unchanged, except for its first two lines, which this section's first two lines replace. The mapping of Go tests to Rust tests below is unchanged.

## What changed since `a54d943` (this pass)

`git diff --name-only a54d943 e896927` lists `GO-FINDINGS.md`, `MAPPING.md`, `PLAN.md`, `TIDY.md`, `spec/README.md` and three files under `reviews/R1/`. `git diff a54d943 e896927 -- crates golden` is empty. No test, no test data and no library code changed, so no Go-derived test was removed or weakened and no Rust test gained an assertion. As instructed, I did not run the suite.

The document changes record the founder's answers of 2026-12-26:

- `MAPPING.md`: the row for `start_after` of a `Start::LatestOfSchemaType` stream gains a note that founder decision 103 replaces the one-filter rule with one boundary for the whole stream, built in slice LB1. The rule R1 built, which its tests check, is unchanged. The row is still `proposed`.
- `PLAN.md` decisions 92 and 94: decision 103 is recorded, and decision 94 is kept. `TIDY.md` items 1 and 13 are marked decided; `spec/README.md` points to decision 103.
- `TIDY.md` item 17 records the eighth adversary round: the resolved-start suite's runners, and the `start_time` case's data, could be changed without any test failing (A9 is the most serious: removing the call of `resolved_start::resolved_start` from `assert_query_start` passes every test). That item is left for a later slice. Every case it names checks Rust-only behaviour (decision 92; Go reports no resolved start, GO-FINDINGS 30 and 31), so no Go test maps to it. The item says how strong the kit is against mutation. It does not record a Go-derived test being removed or loosened, and none was.

## GO-FINDINGS 32 and 33 against Go at `d9c89c7`

Finding 32 (`from_latest_schema_type` resolves one boundary per filter) describes Go correctly:

- `memorystore/latest_schema.go` `resolveLatestSchemaBoundaries` makes one boundary per filter (one empty filter when the list is empty). For each event at or below `ToSequence` whose schema type is the requested type, it sets `branch.SchemaTypes = nil` and keeps the latest matching sequence. `postgresstore/latest_schema.go` does the same per filter with `filterConditions(branch, false, ...)`; the `false` is `includeSchemaTypes` (`query_builder.go:86,100`). It also leaves out expired and internal rows.
- The boundary event is selected even when the filter's schema types refuse it: `eventMatchesQuery` (memory) and `matchesBranch` (`postgresstore/query_match.go:43-48`) accept `Seq == boundary` without `MatchesFilter`, and `seq = $b OR (seq > $b AND ...)` in `query_builder.go:31`.
- A filter with no boundary (0) selects with `MatchesFilter` alone, that is from the first event.
- So a query with several filters has several starts, and no one sequence resumes it. The finding's statement is literal and accurate.

Finding 33 (a live `latest_n` stream cut off before its first event resolves its window again) describes Go correctly:

- `sse/handler.go` writes `writeFrame(..., nil, ...)` after the headers. `writer.go` writes the zero-length frame and flushes, so no start frame and no `id` is sent before the first event.
- `sse/query_options.go` `streamOptions`: without `Last-Event-ID` it returns the configured options unchanged, `LatestN` included, so a client that has no last event ID repeats the request and the store selects the latest n again at the time of the reconnect. Only with `Last-Event-ID` does `resumeAfter` clear `LatestN` and set `SinceSequence`.
- That events appended in between move the window, and the events the first stream would have delivered first are skipped, follows from the store selecting the latest n when the query is made.

## Verdict for this pass

No file under `crates/` or `golden/` changed, so the mapping below still holds. GO-FINDINGS 32 and 33 describe Go at `d9c89c7` correctly. The `MAPPING.md` change is a note, and it does not change the behaviour R1 built or tests. Pass.

## Previous pass (at `a54d943`)

Seventh confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff 3d2a5a2 a54d943`, against the Go checkout at `d9c89c7`. The previous pass passed at `3d2a5a2`. Its text follows this section unchanged, except for its first two lines, which this section's first two lines replace. The mapping of Go tests to Rust tests below is unchanged.

## What changed since `3d2a5a2` (this pass)

`git diff --stat 3d2a5a2 a54d943` lists two commits: `dfb4e98` (docs: the seventh-round reviews, `reviews/R1/` only) and `a54d943` (`slice(R1):`). Outside `reviews/` and `TIDY.md`, `a54d943` changes three testkit files and nothing else. `MAPPING.md` did not change. No Go-derived test is touched.

- `contract/resolved_start.rs`, case `start_time`:
  - The earlier time was `ManualClock::DEFAULT_START - Duration::from_hours(1)`. It is now the literal `2026-12-03 8:30 UTC`. `DEFAULT_START` is `2026-12-03 09:30 UTC` (`clock.rs:75`), so the value is the same. The case's clock is still `ManualClock::default()`. The five `(start, expected)` pairs and their `assert_eq!` are unchanged.
  - The interval's upper bound was `Clock::now(&clock) + made.elapsed() - ten_minutes`. It is now `earliest + made.elapsed()`, where `earliest = Clock::now(&clock) - ten_minutes`. `ManualClock::now` is `start + elapsed`, and `elapsed` changes only when the clock is advanced (`clock.rs:182-185`). Nothing advances the clock between the two readings, so both are the same instant and the bound is the same value. The lower bound, the 1 microsecond tolerance on each side and the `expect` on the time are unchanged. The assertion is no looser.
- `contract/resolved_start/reopened.rs`: `each_case` goes from `pub(super)` to `pub(in crate::contract)`, so the fault tests can call it. This changes only its visibility inside the testkit crate. Its body, which runs the three reopened cases, is unchanged.
- `contract/fault_tests/resolved_start_tests.rs`: two new tests, both using the existing `refused!` macro, which asserts that the run fails (`fault_tests.rs:86-97`):
  - `resolved_start_runs_its_cases`: `resolved_start::resolved_start` must fail on a store under `Fault::LatestNStartNone`. The suite runs `latest_n_with_matches` first, and `latest_n_with_matches_refuses_a_wrong_start` already shows that this case refuses that fault. The test fails if the suite runs none of its cases.
  - `reopened_runs_each_case`: `reopened::each_case` must fail under `Fault::StartTimeAlwaysNone`. It runs `reopened_from_an_interval` first, and `each_reopened_case_refuses_a_wrong_start` already shows that this case refuses that fault. The test fails if the runner runs none of its cases.

  These tests check the kit's own runners, not store behaviour. They assert nothing new about a store beyond what the existing fault tests assert, which rest on `MAPPING.md` rows 237, 255 and 265 (decision 92), as earlier passes note. Go has no counterpart, because Go reports no resolved start (GO-FINDINGS 30 and 31). `resolved_start_keeps_the_memory_store` (a `kept!` test) is still there and unchanged.

No test was removed. No assertion was removed or loosened. As instructed, I did not rerun the suite: the changed lines give the same values or add tests, and nothing in them called for a run.

## Verdict for this pass

No Go-derived test was removed or weakened. The `start_time` case asserts the same values with the same bounds. The two new tests check that the kit's runners run their cases, and they assert no store behaviour that a `MAPPING.md` row or Go source does not support. Pass.

## Previous pass (at `3d2a5a2`)

Sixth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff 6a83504 6051a12`, against the Go checkout at `d9c89c7`. The previous pass passed at `6a83504`; its text follows this section unchanged except for its first two lines, which this section's replace. The mapping of Go tests to Rust tests below is unchanged. The reviewed tree is unchanged: the commit I reviewed as `6051a12` was rewritten as `3d2a5a2` with the same tree (`f5de0ef`) and the same parent (`6f9ea81`), and `git diff 6051a12 3d2a5a2` is empty. The push refused it as a `test:` commit, because it also adds `mod start_time_tests;` to `forwarding.rs`, a file that is not a test file, so only its subject and message changed, to a `slice(R1):` commit.

## What changed since `6a83504` (this pass)

`git diff --stat 6a83504 6051a12` lists two commits: `6f9ea81` (docs: the sixth-round reviews, `reviews/R1/` only) and `6051a12` (`test:`). Outside `reviews/`, `6051a12` changes three files under `crates/gotoes-testkit/src/`, and no source file outside them. `MAPPING.md` did not change.

- `contract/fault_tests/resolved_start_tests.rs`: the helper `refused_under` now takes the case's name, and asserts that the case fails and that its failure text contains `"<name>:"`, where before it asserted only that the case failed. Every call passes the name that `resolved_start::case` builds (`ResolvedStart/{Historical,Live}/<case>`, and `ResolvedStart/Live/Reopened...` for the three reopened cases), with the same faults and the same runs as before. This makes the check stricter: a fault test now passes only if the named case fails, not if any panic happens. No test, fault or call was removed.
- The same file has one new test, `a_refused_start_fails_with_the_refusal`. On a store under `Fault::StartAlwaysRefused` (a fault already used in `query_start_tests.rs`), the live `LatestNWithMatches` case must fail with text containing `the start refused`. That is the panic `resolved_start::reported` raises when `start_after` or `start_time` gives an error (`contract/resolved_start.rs:68`), as opposed to `no start reported within`. The behaviour is supported by the `start_time` row (`MAPPING.md:255`: "It resolves the start first, as `start_after` does, with the same errors in the same order") and the `window` row (`MAPPING.md:237`: "a refused stream its refusal"). It is new and has no Go counterpart, because Go exposes no resolved start (GO-FINDINGS 30 and 31).
- `forwarding.rs` declares the new module `start_time_tests` under `#[cfg(test)]`. The new file `forwarding/start_time_tests.rs` has one test, `given_a_stream_from_a_time_then_it_passes_on_the_start_time`. On a `ForwardingStore` over a started `MemoryStore`, a stream with `Start::Time(2026-12-01 09:00 UTC)` must report `Ok(Some(that time))` from `start_time` within a 2 s deadline, and the code says where the number comes from. The behaviour is supported by `MAPPING.md:265` ("The forwarding stream and `Faulty` forward it, as they forward `start_after` and `window`") and by `MAPPING.md:255` (for `Start::Time(t)` the time is `t`; the memory store does not round). The file's comment says it is new and has no Go test, and names decision 92.

No line was removed from any test except the old body of `refused_under` and the old call layout, which the new calls replace one for one. No assertion was loosened.

## Test run at `6051a12`

In a scratch worktree at `6051a12`, with its own target directory and `CARGO_BUILD_JOBS=2`, `cargo test -p gotoes-testkit` under `timeout`:

- The first run, which also built the crate from cold, exited 101. I filtered its output to the `contract-case thread panicked` lines, which the fault tests produce on purpose, so I did not capture which test failed.
- 11 further full runs exited 0: one alone, six in a row, and five under four busy-loop processes on the 4-CPU machine. Each run had 274 lib tests, 2, 13 and 6 in the other targets, and all passed.
- 20 further runs of the lib test binary alone all passed.

The failure did not happen again. I cannot say which test failed, or whether it was one of the new tests. The new tests do not wait on timing, except for the 2 s deadline on an in-memory store, so I think it is unlikely that one of them failed. I record it here so that whoever lands the slice can check that `scripts/check deep` passes. It changes no row of the mapping. I removed the worktree and its target directory afterwards.

## Verdict for this pass

No Go-derived test was removed or weakened. `refused_under` now asserts more than it did. The two new tests assert behaviour that `MAPPING.md` rows support (lines 237, 255 and 265, under decision 92; the rows are still proposed, as earlier passes note). Neither asserts behaviour that no row or Go source supports. Pass.

## Previous pass (at `6a83504`)

Fifth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff 396bf29 bc53d1b`, against the Go checkout at `d9c89c7`. The previous pass passed at `396bf29`; its text follows this section unchanged except for the verdict, which now covers this pass too. The reviewed tree is unchanged: the commit first reviewed as `bc53d1b` was rewritten as `6a83504` with the same tree (`2da3b57`; `git diff bc53d1b 6a83504` is empty), because the push refused a `slice:` commit that adds no test lines, so only its subject and message changed, to a `tidy:` commit.

## What changed since `396bf29` (this pass)

`git diff --stat 396bf29 bc53d1b` lists five files: `TIDY.md`, `reviews/R1/adversary.md`, `reviews/R1/cold.md`, `reviews/R1/fidelity.md` and `crates/gotoes-memorystore/src/live.rs`. No test file (`*tests*` or `tests/`) and not `MAPPING.md` changed.

- `crates/gotoes-memorystore/src/live.rs`: one line of the doc comment of `LiveRead::start`, "is not the position" to "is not always the position" (for an `AfterSeq` or `LatestOfSchemaType` start). This is a comment, not code, and it is in a source file, not a test file. It matches `start.rs` at `bc53d1b`: `unread` sets the position to none and the reported start to the sequence or `boundary_start()`, which can itself be none, so the two are not always different.
- `TIDY.md`: item 14 added. It records the adversary's round-5 finding E, class (b): the reported start of an empty live `LatestN` window under a `to_seq` below the bound has no test, and a test is left for a later slice. The reported start is not observable in Go (GO-FINDINGS 30 and 31), so no Go test covers it, and the finding names no Go test that lost a port. It does not change the mapping below.

Since no test changed, I did not rerun the suite or build variants on this pass, as instructed; the test run, test lists and variants below are those of the previous pass at `396bf29`, and the test code is byte-for-byte the same at `bc53d1b`.

## Previous pass (at `396bf29`)


Fourth confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff d96da7b 396bf29`, against the Go checkout at `d9c89c7`. The previous pass passed at `d96da7b` (committed in `46457ec`). In a scratch worktree at `396bf29` with its own target directory I ran, with nextest, every test of `gotoes-memorystore`, `gotoes-postgres`, `gotoes-testkit` and `gotoes-server` (1834 run, 1834 pass). I listed the tests of the same four crates at `d96da7b` and at `396bf29` with `cargo nextest list`: 1833 and 1834, and the only difference is the one new PostgreSQL test. I ran two variants, described below. I removed the worktree and its target directory afterwards.

## Scope

The Go test files are those of the first round, unchanged in the Go checkout: `internal/testutil/start_position_contract.go`, `internal/testutil/from_latest_schema_type_contract.go`, `internal/store/query_options_test.go`, `postgresstore/query_match_test.go`, `postgresstore/query_builder_time_test.go`, `postgresstore/query_builder_latest_schema_test.go`, `postgresstore/live_start_rule_test.go`, `postgresstore/live_start_not_ready_test.go`, `postgresstore/from_now_reader_test.go`, `memorystore/live_stream_test.go` (the `LatestN` and `FromLatestSchemaType` tests) and `sse/handler_resume_test.go`. Go does not expose a stream's resolved start (GO-FINDINGS 30 and 31), so no Go test reads it.

## What changed since `d96da7b`

- `crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs`: one new test, `given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start`, and the module comment reworded (it now names decisions 92 and 94 and the two starts whose reported start is not Go's position). No existing test or assertion in the file changed.
- `crates/gotoes-postgres/src/ordered_reader/live.rs`: the doc comment of `latest_n_live` only (it names the second case, a store clock behind the database's). No code changed.
- `crates/gotoes-memorystore/src/live.rs`: the doc comment of `LiveRead::start` only (`LatestN` removed from the starts whose reported start is not the position, which matches `d96da7b`'s code). No code changed.
- `MAPPING.md`: the `cursorBeforeLatestN` / `startBeforeLatestN` row names the second case in which the departure from Go shows (on PostgreSQL, the store's clock, which judges expiry in the live read, behind the database's, which judges the window). Status still proposed.
- `TIDY.md`: item 13 extended with the same case, the new test, and the founder's question widened to cover it.
- The lines the diff removes from `crates/` are comment lines only. No test, case or assertion was removed or loosened.

## Variants at `396bf29`

1. `crates/gotoes-postgres/src/ordered_reader/live.rs` put back from `dc5b3bb` (Go's position for an empty live `LatestN` window, the reported start unchanged): the new test fails at its delivery assertion (`reported_start_tests.rs:311`, delivers `"expiring"`, expected `"later"`); the other ten `reported_start_tests` pass. So the new test refuses Go's position, which is the adversary's round-4 survivor P1 that `TIDY.md` item 13 names.
2. In `latest_n_live`, an empty window starting at `latest_n_below` (which also moves the reported start, since `started_after` is the position): the new test and `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound` both fail on the reported start (`None`, expected `Some(seq(1))`).

## Changed at `d96da7b` (the previous pass)

- `crates/gotoes-memorystore/src/start.rs`: `starts` now sets the live position to the reported start for `Now` and `LatestN` (`read_from`), and to none for every other start (`unread`). For `LatestN` that is one below the first event of the window, `None` when that is sequence 1, and the highest sequence assigned when the window is empty. The reported start is unchanged for every start. Historical reads use only `.reported`, so they are unchanged.
- `crates/gotoes-postgres/src/ordered_reader/live.rs`: a new `latest_n_live` starts a live `LatestN` stream with an empty window at the open's bound in place of 0 (Go's `startBeforeLatestN`); a non-empty window still starts at `latest_n_below`, as Go's does. `started_after` is now the position except for `LatestOfSchemaType`, which still reports its `boundary_start`. The reported start is the same as at `dc5b3bb` for every start (the bound for an empty live window, as before). Historical reads and `LatestOfSchemaType` keep Go's position.
- `MAPPING.md`: the `cursorBeforeLatestN` / `startBeforeLatestN` row (line 257) and the PostgreSQL `QueryStart` row (line 259) are amended. `TIDY.md`: item 13 added.
- One new test, `crates/gotoes-memorystore/src/live/start_tests.rs` `given_the_clock_set_back_then_a_live_latest_n_stream_delivers_nothing_at_or_below_its_start`, with a test clock `SetClock` in the same file.
- No other test file changed. The diff removes no line from any test file: no test, case or assertion was removed or loosened.

## The departure from Go and its `MAPPING.md` row

Go (`memorystore/store.go:228-256`): `liveStartCursor` gives `cursorBeforeLatestN`, which is 0 when `n` or fewer match. Go (`postgresstore/live_start.go` `startLive`, `ordered_reader.go:167-175` `startBeforeLatestN`): an empty window starts at 0. Both stores now read a live `LatestN` stream on from the start they report, which is higher than Go's cursor in those cases.

The departure is recorded. The `MAPPING.md` row for `cursorBeforeLatestN` (memorystore) and `startBeforeLatestN` (postgresstore) said at `d96da7b`: "A live stream reads on from the start it reports, so that it delivers no event at or below it, even one that had expired when it opened and is visible again because the clock went back: a departure from Go's cursor (`cursorBeforeLatestN` gives 0 when `n` or fewer match; `startLive` starts an empty window at 0), which no stream shows but for that clock. A historical read starts where Go's does: its window ends it." The PostgreSQL `QueryStart` row now names the one exception to Go's position: a live empty `LatestN` window, which starts at the bound it reports. Both rows have status proposed. `TIDY.md` item 13 records the change and leaves the alternative (keep Go's position and have the trait say that a clock set back can break its guarantee) for the founder. The doc comments of `Starts::position` and `latest_n_live` name the departure too.

Delivered events against Go: with the clock moving forward only, the two positions deliver the same events. Every event below the reported start that the selection matches at open is in the window or below it in Go's own window. A later selection can only drop events through expiry or `to_seq` (`visibility.rs` `within`), so no event between Go's cursor and the new position becomes selected. With the clock set back, an event that had expired at open can match again. Go would deliver it, at or below the start the Rust stream reports; Rust now does not. On the memory store that is the only difference; on PostgreSQL there is a second, described two paragraphs below. No Go test sets a clock back (Go's stores read `time.Now()`).

Variant (previous pass, at `d96da7b`): I put back `start.rs` from `dc5b3bb` (Go's cursor) in the scratch worktree. The new test fails on its first case (`latest 1`: delivers `["expiring"]`, expected `["later"]`); the other 174 unit tests pass. So the new test refuses Go's position, and no earlier test depended on the position. (At `d96da7b` I built no PostgreSQL variant, since its live tests then had no case that could see the change; `396bf29` adds one, and variant 1 above shows it refuses Go's position.)

At `396bf29` the departure has a second visible case, on PostgreSQL only and with no clock going back. Go's PostgreSQL store judges expiry with the database's `NOW()` when it reads the table (`postgresstore/query_builder.go:49`, `latest_schema.go:32`, `store.go:165`) and with a Go time in the live read (`query_match.go` `matchesQuery`, "now stands for the server's NOW()"). When the store's clock is behind the database's, an event expired in the database but not on the store's clock leaves the `LatestN` window empty and is still matched by the live read; Go's position 0 would deliver it, at or below the bound the Rust stream reports. Rust starts the live read at the bound and does not deliver it. The `MAPPING.md` row now names this case, and `TIDY.md` item 13 leaves it to the founder with the clock-going-back case. No Go test sets the store's clock apart from the database's.

## Go tests and their status

### `RunStartPositionContract` (Rust: `gotoes-testkit/src/contract/start_position.rs`, `start_time.rs`, `start_race.rs`)

| Go case | Status |
|---|---|
| Given authorised events when queried without a selector then the scope is returned from the beginning | ported: same name, `start_position.rs:70` |
| Given a sequence boundary when queried since that sequence then only later events are returned | ported: `start_position.rs:86` |
| Given visible events when a live query starts from now then the later event is delivered once | ported: `start_position.rs:101` |
| Given concurrent appends around query setup when live queries start from now ... | ported: `start_position.rs:134`, `start_race.rs` |
| Given visible events when a historical query starts from now then it returns an empty result | ported: `start_position.rs:145` |
| Given more events than the latest window when queried with LatestN then the existing initial window is retained | ported: `start_position.rs:158` |
| Given a live LatestN stream when events are appended before its first Next then it delivers the latest N at its open and then every one of them | ported: `start_position.rs:178` |
| Given a live FromLatestSchemaType stream when events of the type are appended before its first Next ... | ported: `start_position.rs:186` |
| Given lower and upper sequence bounds when queried then the inclusive upper bound is honoured | ported: `start_position.rs:223` |
| Given events around a time boundary when queried FromTime then the boundary is inclusive and earlier events are excluded | ported: `start_time.rs:59` |
| Given a time boundary when a live query catches up then it hands off from matching history to later events | ported: `start_time.rs:72` |
| Given events outside and inside an interval when queried FromInterval then only the current window is returned | ported: `start_time.rs:93` |
| Given an event in the interval when reading a live stream later then the query-start cut-off does not slide | ported: `start_time.rs:109` |
| The 15 cases "Given X and Y when queried then the start selectors are rejected" (10 pairs, 5 with LatestN) | not applicable: `MAPPING.md` row `testutil.RunStartPositionContract` (`Start` holds one selector, decision 17). The error text itself is checked through `gotoes-protocol`'s `StartSelectorConflict` (`query/options_tests.rs:123`, `server routes/query_tests.rs:133`, `stream/request_tests.rs:204`) |

### `RunFromLatestSchemaTypeContract` (Rust: `gotoes-testkit/src/contract/latest_schema.rs`)

| Go case | Status |
|---|---|
| Given one scope with a boundary ... then the boundary and tail are returned | ported: `latest_schema.rs:86` |
| Given a scope without a boundary ... then the branch starts from the beginning | ported: `latest_schema.rs:102` |
| Given another owner's events and no boundary ... only the filtered owner's events | ported: `latest_schema.rs:117` |
| Given another owner's events after the boundary ... the tail holds only the filtered owner's events | ported: `latest_schema.rs:133` |
| Given scopes with different boundaries ... each branch contributes its own boundary and tail | ported: `latest_schema.rs:149` |
| Given overlapping branches ... emitted once in global sequence order | ported: `latest_schema.rs:176` |
| Given the boundary type is absent from the tail filter ... the boundary and later tail types are returned | ported: `latest_schema.rs:195` |
| Given a live rewind query when an event is appended after boundary resolution then it is delivered exactly once | ported: `latest_schema.rs:212` |
| The 4 cases "Given FromLatestSchemaType and X ... rejected" | not applicable: `MAPPING.md` row `testutil.RunFromLatestSchemaTypeContract` |

The kit's suites run on the memory store, on PostgreSQL (`database_tests/kit_tests.rs`, `served_kit_tests.rs`) and through the client (`gotoes-client/tests/contracts/suites.rs`), as `MAPPING.md` rows 294, 324 and 1220 say.

### Time resolution and rounding

| Go test / case | Status |
|---|---|
| `TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant`, case FromTime | ported: `gotoes/src/query_options/tests.rs:127` |
| the same, case FromInterval | ported: `gotoes/src/query_options/tests.rs:139` |
| `TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows`, all 18 cases (FromTime, FromTime equal to, 400 ns and 600 ns after rows' created, the three FromLatestSchemaType cases, and the rest) | ported: `database_tests/read_tests/query_match_tests.rs:45` over `query_match/tests.rs::match_queries` (cases at `:238`, `:275` and nearby) |
| `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes` | ported: `query_match/tests.rs`, `internal_row/tests.rs` |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_WhenReadLiveAndHistorically_ThenBothDeliverTheRowAtItsMicrosecond` | ported: `database_tests/live_tests/stream_tests.rs` |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | ported: `query_sql/tests.rs` (`MAPPING.md` row 958) |
| `TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr` | ported: `query_sql/tests.rs` (`MAPPING.md` row 958) |
| `TestApplySchema_GivenARealisticScopeWhenTheBoundaryLookupIsExplainedThenTheOwnerSchemaSequenceIndexIsUsed` | ported: `database_tests/apply_schema_tests.rs` |

### PostgreSQL live start (the code `latest_n_start`, `resolve_start` and `live_stream/start.rs` that the slice changed)

| Go test / case | Status |
|---|---|
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_ThenItDeliversTheHeldEventOnceItCommits` | ported: `live_tests/start_rule_tests.rs:54` |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_WhenAFromLatestSchemaTypeStreamOpens_...` | ported: `start_rule_tests.rs:68` |
| `TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_WhenTheStreamOpens_ThenItsBranchStartsFromTheBeginning` | ported: `start_rule_tests.rs:81` |
| `TestLiveStartNotReady_GivenTheOnlyEndpointDown...`, cases FromNow, LatestN 1, FromLatestSchemaType | ported: `live_tests/not_ready_tests.rs:56` (`bounded_starts`) |
| `TestLiveStartNotReady_GivenTheEndpointUpAndTheReaderStillStarting...`, the same three cases | ported: `not_ready_tests.rs:93` |
| `TestLiveStartNotReady_GivenAReadOnlyStoreWhoseReplicaIsDown...` | not applicable: `MAPPING.md` row 1107 (replica and read-only cases, phase G) |
| `TestLiveOpen_GivenAStartedStoreWhoseDatabaseStopsReplying_...`, cases LatestN 1 and FromLatestSchemaType among them | ported: `not_ready_tests.rs:128` (`MAPPING.md` row 1010) |
| `TestFromNow_GivenAHeldSequenceAboveTheCursor_ThenNewAndExistingStreamsDeliverItBeforeLaterRows` | ported (covered): `MAPPING.md` row 1011, `ordering_tests.rs` and `start_rule_tests.rs` |

### Memory store

| Go test | Status |
|---|---|
| `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported: `gotoes-memorystore/src/live/tests.rs` |
| `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` | ported: `gotoes-memorystore/src/live/tests.rs` (the delivered tail; the refusal half has no form, per the `RunFromLatestSchemaTypeContract` row) |

### SSE

| Go test / case | Status |
|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, all 7 cases (SinceSequence, FromNow, FromTime, FromInterval, FromLatestSchemaType, LatestN, FromNow with a ToSequence upper bound) | ported: `gotoes-server/src/routes/stream/request_tests.rs:31`, unchanged by the slice. It checks the next event, one query, `AfterSeq` of the cursor, live delivery and the kept `to_seq`. The resumed start frame stays `id: 1` with no `data:`, since the resumed start is `AfterSeq` |

## Tests changed in the first round (at `f46ac41`; unchanged since)

- `gotoes-memorystore/src/live/reported_start_tests.rs`: the latest-n table and the erasure-gap case now expect one below the first of the window, and the highest sequence when nothing matches (new case `carrier("dpd")`, `Some(seq(4))`). This is decision 94. The case marked "Changed (founder decision 94)" replaces Go's `cursorBeforeLatestN`, as decision 94 requires.
- `gotoes-server/src/routes/stream/start_tests.rs`: `latest_n` 10 gives `id: 1` (decision 94). Time and interval start frames carry `data: {"from_time":...}`, and an unfiltered `from_latest_schema_type` gives `id: 2` (decision 92). The assertions are exact strings, except the interval frame, which checks a prefix because the time depends on the clock.
- `gotoes-server/src/routes/query_start_tests.rs`: the start line carries `from_time` and the schema-type `after` (decision 92). An empty `latest_n` window gives `after: 3` (decision 94). A new test bounds the interval time between two clock reads.
- `gotoes-server/src/routes/stream/reported_start_tests.rs`, `query_start_tests.rs` (no-sequence cases) and `gotoes-testkit/src/contract/query_start.rs` (`starts_with_no_sequence`): the schema-type case now uses filters that one sequence cannot resume, so it still checks the empty `id` / `after: null` / `None` that applies to them. The unfiltered case moved to `resolved_start.rs` with the new expected value. Nothing was dropped.
- `gotoes-client/tests/client/live_empty_start.rs`: the empty-start reconnect test now uses a two-filter `from_latest_schema_type` request, which still has an empty `id`. The interval reconnect it used to cover is now covered by `tests/client/resolved_start.rs:51` (reconnect with `from_time`).
- `gotoes-client/tests/client/query_request.rs`: the stub start line gains a `from_time`. This changes only the response fixture. The request assertions are unchanged.

New tests (`gotoes-testkit/src/contract/resolved_start.rs`, `resolved_start/reopened.rs`, `fault_tests/resolved_start_tests.rs`, `gotoes-client/tests/client/resolved_start.rs`) are marked "New (founder decision 92/94)". Each fault test shows that its kit case refuses a wrong start.

## Rust tests asserting behaviour neither Go nor decisions 92 to 94 settle

None of these is missing or weakened, and none contradicts Go or a decision. Each is a slice choice recorded in `TIDY.md` "2026-12-23, slice R1" and in a `MAPPING.md` row of status proposed (area A, slice R1, for example row 261), listed so whoever lands the slice can see them:

1. `from_latest_schema_type` reports a start only when the query, after the read scope narrows it, has at most one filter whose `schema_types` is empty or holds the type; otherwise `None` and an empty `id` / `after: null` (`TIDY.md` item 1, founder not yet ruled; `reviews/R1/rows.md` makes the answer a condition for landing). New since `f46ac41` and resting on the same rule: server `query_start_tests.rs` `given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves`, and the kit's two added shapes in `latest_of_schema_type` (a filter with empty schema types and a namespace, and a filter whose schema types hold the type among others, both `Some(seq(1))`). They follow from Go's per-filter boundaries (`resolveLatestSchemaBoundaries`), but decision 92 says only "the sequence just before the event it started from".
2. A `from_time` start carries `from_time` too, and a first start of a time or interval query without a `from_time` that is a time is a malformed response (`TIDY.md` item 4). Decision 92 names only `from_interval_ms`. New since `f46ac41`: client `given_a_live_stream_from_a_time_whose_first_start_frame_has_no_from_time_then_it_is_a_malformed_response` and `given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_then_it_is_a_malformed_response`.
3. A start time before year 0 is written as `0000-01-01T00:00:00Z` (`TIDY.md` item 5; Go cannot hold such an interval). New since `f46ac41`: server `start_time_tests.rs` `given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0` and `given_the_longest_interval_or_a_time_in_1900_then_each_route_writes_its_start_time`. The same file's `given_a_start_time_the_store_refuses_then_it_is_the_error_on_each_route` checks that a failed `start_time` is sent as `start_after`'s failure is (the `MAPPING.md` row); no Go test exists, since Go writes no start time.
4. On PostgreSQL an empty historical `LatestN` window reports the highest assigned sequence (`TIDY.md` item 3). Decision 94 says "as a `Now` start reports it", and a historical `Now` read on PostgreSQL reports that, so this is supported. New since `f46ac41`: `historical_start_tests.rs` `given_latest_n_selecting_nothing_then_a_historical_read_reports_the_highest_sequence_assigned` (compares with a `Now` read, with an append held above the watermark).
5. A start line's `after: 0` is resumed with no start option (client `resolved_start.rs`, case added in `18a01be`). Supported: sequences start at 1, so Go's `SinceSequence` 0 selects what no selector selects, and the client already resumed a `latest_n` window below sequence 1 in the same way.

6. New at `dc5b3bb`: `live_tests/reported_start_tests.rs` `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`. An empty live `LatestN` stream on PostgreSQL, with an append held above the reader's watermark, reports `Some(seq(1))`. That is the bound fixed when the stream opened, not 2 (the highest sequence assigned). The stream then delivers the held event once it commits. This is supported. Decision 94 says an empty window reports "as a `Now` start reports it", and a live `Now` stream on PostgreSQL reports its open bound. The `MAPPING.md` row for `cursorBeforeLatestN` / `startBeforeLatestN` says "on PostgreSQL, live, the bound fixed when the stream opened". Delivering the held event is Go's live start rule (`TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_...`, ported at `start_rule_tests.rs:54`). The test's comment gives its origin as "New (founder decision 94; `reviews/R1/adversary.md` N1)". It passes.

The first round's note 4 (no test of PostgreSQL's microsecond rounding of the reported `start_time`) is closed: `reported_start_tests.rs` `given_a_start_time_with_nanoseconds_then_the_stream_reports_it_rounded_to_the_microsecond` checks 1.5 microseconds reported as 2, live and historical, as Go's `roundFromTime` (`Round(time.Microsecond)`) rounds.

7. New at `d96da7b`: `gotoes-memorystore` `live/start_tests.rs` `given_the_clock_set_back_then_a_live_latest_n_stream_delivers_nothing_at_or_below_its_start`. For three cases (n 1 with nothing selected, n 5 with one of two events selected, n 1 with exactly one selected) it opens a live `LatestN` stream after one event has expired, checks that the reported start is `Some(seq(1))`, sets the clock back so that the expired event is visible again, appends one more event, and checks that the stream delivers exactly the events above the start (`["later"]`, or `["kept", "later"]`). The reported starts are decision 94 and its `MAPPING.md` row (one below the window's first; the highest sequence assigned for an empty window). Not delivering the expired event is not Go's behaviour: Go's cursor would deliver it. It rests on `QueryStart`'s rule that every event the stream delivers is above the start (the `MAPPING.md` trait row, line 255: "Every event the stream delivers is above the start, as the trait requires") and on the amended `LatestN` row, which records the departure. Both rows are proposed, and `TIDY.md` item 13 leaves the choice to the founder. The test's comment gives its origin as "New (`reviews/R1/cold.md`, third round)". It passes, and it fails against Go's cursor (variant above).

8. New at `396bf29`: `gotoes-postgres` `database_tests/live_tests/reported_start_tests.rs` `given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start`. On a store whose `ManualClock` is behind the real time (it asserts so), it appends a quote that expires one minute after the store clock's time (so already expired in the database), waits under the `DELIVERY` deadline for the reader's watermark to reach 1, opens a live `LatestN` 1 stream, checks that the reported start is `Some(seq(1))`, appends `"later"`, and checks that the next event delivered is `"later"`. The reported start is decision 94 and its `MAPPING.md` row (an empty live window on PostgreSQL reports the bound fixed when the stream opened), as item 6's test already checks. Not delivering `"expiring"` is not Go's behaviour: Go starts an empty window at 0 and its live read, judging expiry by the store's clock, would deliver it. It rests on the trait row ("every event the stream delivers is above the start") and on the amended `LatestN` row, which names this case. Both rows are proposed, and `TIDY.md` item 13 leaves the choice to the founder. The test's comment gives its origin as "New (`reviews/R1/cold.md`, third and fourth rounds)". It passes, and it fails against `dc5b3bb`'s position (variant 1).

## Verdict

Every Go test function and table case of the first round's files is still ported, or not applicable under the same `MAPPING.md` row. The mapping above is unchanged from the previous pass. The diff since `d96da7b` removes only comment lines from `crates/`, and the test lists of the four crates differ only by the one added test: no ported test was lost or loosened, and every test passes. The one new test asserts behaviour that the trait row and the amended `LatestN` row support, not Go; it is listed above (item 8) with item 7, so that whoever lands the slice sees that both rest on a proposed departure from Go's `startBeforeLatestN` / `cursorBeforeLatestN` awaiting the founder (`TIDY.md` item 13). At `bc53d1b` the only change outside `reviews/` and `TIDY.md` is one doc comment line in `crates/gotoes-memorystore/src/live.rs`; no test changed, so this holds at `bc53d1b`. Nothing is missing or weakened. Pass.
