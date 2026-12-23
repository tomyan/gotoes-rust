Commit: f46ac416c7e4587e0c77af2d0c8ceeb83bf86954
Verdict: pass

Fidelity review of slice R1 (founder decisions 92 and 94), on `git diff 034704c f46ac41`, against the Go checkout at `d9c89c7`. I read the code and ran no build or tests.

## Scope

Go does not expose a stream's resolved start: no Go test reads it (GO-FINDINGS 30 and 31). The Go tests that cover this slice's behaviour therefore check the events a stream delivers from each start selector, and the time resolution that feeds the start. I searched the Go checkout for `LatestN`, `FromLatestSchemaType`, `FromInterval`, `FromTime`, `cursorBeforeLatestN`, `resolveStart`, `roundFromTime`, `resolveLatestSchemaBoundaries` and the SSE resume tests. The files that check this behaviour are:

- `internal/testutil/start_position_contract.go` (run by `memorystore/start_position_test.go` and `postgresstore/start_position_test.go`)
- `internal/testutil/from_latest_schema_type_contract.go` (run by `memorystore/from_latest_schema_type_test.go` and `postgresstore/from_latest_schema_type_test.go`)
- `internal/store/query_options_test.go` (`ResolveTimeStart`)
- `postgresstore/query_match_test.go` (`roundFromTime` and `resolveLatestSchemaBoundaries`)
- `postgresstore/query_builder_time_test.go`, `postgresstore/query_builder_latest_schema_test.go`
- `postgresstore/live_start_rule_test.go`, `postgresstore/live_start_not_ready_test.go`, `postgresstore/from_now_reader_test.go`
- `memorystore/live_stream_test.go` (the `LatestN` and `FromLatestSchemaType` tests)
- `sse/handler_resume_test.go`

The other hits use a selector only in passing (processor, coordination, routing, buffer, replica job and lifecycle tests). They do not check where a stream starts.

The diff removes no test. It changes six existing tests, all Rust-only tests of the reported start. Each now says "Changed (founder decision 92)" or "Changed (founder decision 94)", and each changed assertion matches the decision (listed below). No Go-derived test in the files above was touched. Their ports still exist in the tree at `f46ac41`, and they check the code the slice changed (the memory store's cursor, `latest_schema.rs`, and PostgreSQL's `resolve_start`, `latest_n_start` and live start).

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

## Changed tests (all Rust-only reported-start tests; no Go test reads a start)

- `gotoes-memorystore/src/live/reported_start_tests.rs`: the latest-n table and the erasure-gap case now expect one below the first of the window, and the highest sequence when nothing matches (new case `carrier("dpd")`, `Some(seq(4))`). This is decision 94. The case marked "Changed (founder decision 94)" replaces Go's `cursorBeforeLatestN`, as decision 94 requires.
- `gotoes-server/src/routes/stream/start_tests.rs`: `latest_n` 10 gives `id: 1` (decision 94). Time and interval start frames carry `data: {"from_time":...}`, and an unfiltered `from_latest_schema_type` gives `id: 2` (decision 92). The assertions are exact strings, except the interval frame, which checks a prefix because the time depends on the clock.
- `gotoes-server/src/routes/query_start_tests.rs`: the start line carries `from_time` and the schema-type `after` (decision 92). An empty `latest_n` window gives `after: 3` (decision 94). A new test bounds the interval time between two clock reads.
- `gotoes-server/src/routes/stream/reported_start_tests.rs`, `query_start_tests.rs` (no-sequence cases) and `gotoes-testkit/src/contract/query_start.rs` (`starts_with_no_sequence`): the schema-type case now uses filters that one sequence cannot resume, so it still checks the empty `id` / `after: null` / `None` that applies to them. The unfiltered case moved to `resolved_start.rs` with the new expected value. Nothing was dropped.
- `gotoes-client/tests/client/live_empty_start.rs`: the empty-start reconnect test now uses a two-filter `from_latest_schema_type` request, which still has an empty `id`. The interval reconnect it used to cover is now covered by `tests/client/resolved_start.rs:51` (reconnect with `from_time`).
- `gotoes-client/tests/client/query_request.rs`: the stub start line gains a `from_time`. This changes only the response fixture. The request assertions are unchanged.

New tests (`gotoes-testkit/src/contract/resolved_start.rs`, `resolved_start/reopened.rs`, `fault_tests/resolved_start_tests.rs`, `gotoes-client/tests/client/resolved_start.rs`) are marked "New (founder decision 92/94)". Each fault test shows that its kit case refuses a wrong start.

## Rust tests asserting behaviour neither Go nor the decisions settle

None of these is missing or weakened. They are slice choices that the decisions leave open. They are recorded in `TIDY.md` "2026-12-23, slice R1" and are listed here so that whoever lands the slice can see them:

1. `from_latest_schema_type` reports a start only when the query has at most one filter and that filter's `schema_types` is empty or holds the type. Otherwise the store reports `None`, and the frame has an empty `id` and the line `after: null`. Tests: kit `latest_of_schema_type` (two filters, or a filter that leaves the type out, expect `None`), server `query_start_tests.rs` and `reported_start_tests.rs` (filters `[{}, {}]` and `[{"schema_types": ["quote_withdrawn_v1"]}]`), and client `live_empty_start.rs`. Decision 92 says only "the sequence just before the event it started from". The restriction follows from Go's per-filter boundaries (`resolveLatestSchemaBoundaries`), but the founder has not ruled on it: this is `TIDY.md` item 1. `reviews/R1/rows.md` makes the founder's answer on item 1 a condition for landing.
2. A `from_time` start also carries `from_time` in the start frame and start line (`start_tests.rs`, `query_start_tests.rs`, kit `start_time`). Decision 92 names only `from_interval_ms`. `TIDY.md` item 4.
3. On PostgreSQL, an empty historical `LatestN` window reports the highest assigned sequence (`TIDY.md` item 3). The kit's `latest_n_without_matches` runs historically on both stores.
4. A note only: no test checks that PostgreSQL's reported `start_time` is rounded to the microsecond, although `TIDY.md` item 4 and `started.rs` say it is (Go's `roundFromTime` rounds with `Round(time.Microsecond)`). The kit's `start_time` case uses a whole-second time. The delivered events at a sub-microsecond time are checked by the port of `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_*`. No Go test exists for the reported time, so this does not affect the verdict.

## Verdict

Every Go test function and table case that covers the slice's behaviour is ported. The rest are not applicable under a `MAPPING.md` row. No ported test was removed or loosened. The changed tests are Rust-only reported-start tests, each marked with the decision that changes it, and their new expected values are the ones decisions 92 and 94 give. Pass.
