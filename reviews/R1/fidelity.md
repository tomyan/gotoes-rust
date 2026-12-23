Commit: dc5b3bbec12edafcf3c929df4d7f8c44e0ac0853
Verdict: pass

Second confirm fidelity review of slice R1 (founder decisions 92, 93 and 94), on `git diff 4121d0a dc5b3bb`, against the Go checkout at `d9c89c7`. The previous pass passed at `4121d0a` (committed in `34cdddf`). In a scratch worktree with its own target directory I ran `cargo test -p gotoes-memorystore` (all 189 pass) and, with nextest, the PostgreSQL tests whose names match `reported_start`, `start_rule` and `historical_start` (21 run, 21 pass), plus one variant described below. I removed the worktree afterwards.

## Scope

The Go test files are those of the first round, unchanged in the Go checkout: `internal/testutil/start_position_contract.go`, `internal/testutil/from_latest_schema_type_contract.go`, `internal/store/query_options_test.go`, `postgresstore/query_match_test.go`, `postgresstore/query_builder_time_test.go`, `postgresstore/query_builder_latest_schema_test.go`, `postgresstore/live_start_rule_test.go`, `postgresstore/live_start_not_ready_test.go`, `postgresstore/from_now_reader_test.go`, `memorystore/live_stream_test.go` (the `LatestN` and `FromLatestSchemaType` tests) and `sse/handler_resume_test.go`. Go does not expose a stream's resolved start (GO-FINDINGS 30 and 31), so no Go test reads it.

## What changed since `f46ac41`

- `4708a57`, `6c65ea4`, `d882ed1`: library code only (`gotoes-memorystore` `query.rs`, `window.rs`, `live.rs`, `live/cursor.rs` moved to `start.rs`; `gotoes-postgres` `ordered_reader/live.rs` and `ordered_reader/start.rs`). No test file is touched.
- `18a01be`: library changes in `gotoes-postgres` (`live_stream/start.rs`, `ordered_reader/live.rs`, `ordered_reader/start.rs`: the read position goes back to Go's, the reported start is kept). In the test files it only adds: no assertion, case or test is removed or loosened. The only lines removed are a widened `use` line and one comment sentence that was extended (client `resolved_start.rs`). Additions: client `resolved_start.rs` (a case `after: 0`, and two malformed-response tests), PostgreSQL `live_tests/reported_start_tests.rs` (microsecond rounding) and `read_tests/historical_start_tests.rs` (empty historical `LatestN` above the watermark), server `query_start_tests.rs` (read scope that narrows the filters), new server `start_time_tests.rs` (registered in `routes.rs`), and two filter shapes in the kit's `resolved_start.rs` `latest_of_schema_type`.
- `4121d0a` (merge): the test files it brings in are slice T23's (`database_tests/live_tests.rs`, `checkpoint_report_tests.rs`, `reconnect_tests.rs`, `read_tests/drop_tests.rs`, the kit's `fault_tests.rs`, `fault_tests/deadline_tests.rs`, `fault_tests/query_start_tests.rs`), reviewed under T23. Only `fault_tests.rs` was changed on both sides; the resolution keeps both `mod deadline_tests;` and R1's `mod resolved_start_tests;` (`fault_tests.rs:328` and `:334`).
- None of the Rust files holding the ports listed below changed between `f46ac41` and `4121d0a` (the four test files in the R1 scope that did change only gained tests), so every port and line reference of the first round still holds.

## What changed since `4121d0a`

- `crates/gotoes-memorystore/src/start.rs`: `starts` replaces `reported_start` and `start_position`. It returns both the reported start and the live position from one selection. The reported start is unchanged for every start. The position changes only for `LatestN(n)`. It is now one below the first of the last `n` selected when more than `n` are selected, and none otherwise. Before, it was the reported start, which is the highest sequence for an empty window. `live.rs` and `query.rs` call `starts`. `query.rs` uses only `.reported`, so historical reads are unchanged.
- `crates/gotoes-postgres/src/ordered_reader/live.rs`: a doc comment only.
- `MAPPING.md`: the PostgreSQL `QueryStart` row now says the read position is Go's and only the reported start moves. `TIDY.md`: item 6 extended and item 12 added.
- One new test, `crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs` `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`.
- No other test file changed. No test, case or assertion was removed or loosened.

## The memory store's live `LatestN` position against Go

Go (`memorystore/store.go:228-256`): for `LatestN > 0`, `liveStartCursor` returns `cursorBeforeLatestN`. That function collects the indices of the matching events. It returns 0 when `len(matching) <= n`. Otherwise it returns the `Seq` of the stored event before the n-th match from the end, or 0 when that match is at index 0.

Rust (`start.rs` `starts`, `Start::LatestN(n)`): `more` is true when more than `n` are selected. When none is selected the position is none. Otherwise the position is `first.seq - 1` when `more` is true and none when it is not. This matches Go case by case:

- `n` or fewer match, none included: Go gives 0, Rust none. Same.
- More than `n` match: Go gives the sequence of the stored event before the first of the window. Rust gives the first's sequence minus 1. The values differ only where the store holds no event between the two (sequences removed, for example by erasure), so both read the same events after it. Where the first is the first stored event, Go gives 0 and Rust `first.seq - 1`. Again no stored event lies below it. Delivery is the same.
- `n` too large for `usize`: `more` is false and the position is none, as Go's `len(matching) <= n` gives. Rust cannot build `LatestN` 0 (`NonZero`), so Go's `> 0` guard has no Rust case.

Observability: I built a variant that sets the position back to the reported start, as at `4121d0a`. All 189 memory-store tests still pass. The position shows only in the stream's `Debug` output (`live_after`). A selection at a later `now` can only drop events (`visibility.rs` `within`: expiry and `to_seq`); it never adds one below the position. So both positions deliver the same events. No Go test reads Go's cursor either. So no Go test is missing for this change, and no behaviour a test could check through delivered events was lost. Nothing tests the position, so the fix is confirmed only by reading the code, and the code matches Go's cursor.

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

## Verdict

Every Go test function and table case of the first round's files is still ported, or not applicable under the same `MAPPING.md` row. The mapping above is unchanged from the previous pass, and none of the files holding those ports changed since `4121d0a`. No ported test was lost or loosened. The memory store's live `LatestN` position now follows Go's `cursorBeforeLatestN`: none when `n` or fewer match. Its value differs from Go's only where no stored event lies between the two, so the same events are delivered. No test can see the position through delivered events, and no Go test checks it. The one new test asserts behaviour that decision 94 and its `MAPPING.md` row support. Pass.
