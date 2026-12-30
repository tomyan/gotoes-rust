Commit: 22924b5436c4649709d83e2aa9c4831becacd897
Verdict: pass

Fidelity review of slice LB1, third round (confirm). I read
`git diff 6d069c5 22924b5`. I did not build or run anything.

## The change to `filter_list::a_filter_without_a_boundary`

Go's case ("Given one filter with a boundary event and one without when
queried from the latest schema type then the filter without one starts at
the boundary too", `from_latest_schema_type_filters_contract.go`) appends
`b-before` (scope-b, tail), `a-boundary` (scope-a, boundary), `b-tail`
(scope-b, tail), queries with the filters scope-a and scope-b from the
latest boundary type, and requires exactly `[a-boundary, b-tail]`.

The Rust case appends the same three events in the same order, then
`c-tail` (scope-c, tail type), with the same filters and start, and
compares the whole result with `[a-boundary, b-tail]` (`same_ids`, an
exact comparison).

- `c-tail` is not of the boundary type, so the boundary is still
  `a-boundary` under Go's rule (the latest event of the type that a
  filter accepts with its schema types left out).
- No filter accepts scope-c, so under Go's rule `c-tail` is not
  delivered: the expected result is the same as Go's.
- Every store that Go's case refuses, the Rust case refuses: the three
  events and the expectation are Go's, and the comparison is exact. A
  store that ignores the start still returns `b-before`. The extra event
  also refuses a store that ignores the filters even when it otherwise
  starts at the boundary.

The case is Go's inputs plus one, with Go's expected result. It is not
weakened; it asserts more.

## The rest of the diff

- `crates/gotoes-testkit/src/contract/fault_tests/latest_schema_tests.rs`:
  the suite's own tests (`kept!`, `refused!`, and
  `a_resumed_case_checks_the_historical_start_first`). Go's suites have no
  tests of their own. They assert no store behaviour.
- `filter_list_cases`, `delivery_cases`, `filter_list::each_case` and
  `delivery::each_case` widened from `pub(super)` or private to
  `pub(in crate::contract)` for those tests. They run the same cases.
- `TIDY.md` and the review files.

No Go test's port is changed except as above. Nothing is missing or
weakened.

# Second round (at 6d069c5aaf148091b7add3fe915a5d7a8bc818a6, Verdict: pass)


Fidelity review of slice LB1, confirm round. I read
`git diff 8192da5 6d069c5` and Go `8fb72a1` (`postgresstore/store.go`
`QueryEvents`, `memorystore/latest_schema.go`). I did not build or run
anything.

## First-round finding

### 1. Weakened: the builder tests did not compare the parameters' types. Fixed.

In `crates/gotoes-postgres/src/query_sql/tests.rs` the three ports of
`query_builder_latest_schema_test.go` now compare every parameter's type,
as Go's `require.Equal` on typed values does:

- `given_one_boundary_and_two_filters_...`:
  `[TEXT, TEXT, TEXT, TEXT, INT8]` (Go: four strings and `int64(12)`).
- `given_one_boundary_and_no_filters_...`: `[INT8]` (Go: `int64(7)`).
- `given_no_boundary_...`: `[TEXT]` (Go: `"scope-a"`).

Each still compares the text of every parameter and Go's SQL fragment.

## New tests in 6d069c5

- `resumed::one_filter_refusing_the_boundary` (kit, Rust-only, founder
  decisions 103 and 106): one filter of accepted quotes. The boundary is
  `b-requested`, the latest requested quote, which the filter accepts once
  its schema types are left out (Go `resolveLatestSchemaBoundary`). It is
  not delivered because the filter's schema types refuse it (Go
  `eventMatchesQuery`: `Seq >= boundary && eventMatchesFilters`). The
  expected `["b-accepted", "a-accepted"]` and, live, the extra
  `b-accepted-live` and `a-accepted-live` (not `b-requested-live`) are what
  Go's rule selects. The reported start (one below the boundary) is
  decision 92's and 103's; Go reports none. No contradiction with Go.
- `given_no_at_least_then_the_boundary_is_read_when_the_query_is_made_not_at_the_first_poll`
  (`database_tests/read_tests/selection_tests.rs`): Go's `QueryEvents`
  (`postgresstore/store.go` lines 202-219 at `8fb72a1`) calls
  `resolveLatestSchemaBoundary` in the call for a historical read without
  `AtLeastSequence`; only a read that `waitsBeforeStart` resolves it
  later. So `w6`, appended after the call, is not the boundary, and the
  read from `w4` returns `w4`, `q5`, `w6`. Agrees with Go.

The rest of the diff is doc comments (`query_sql.rs`, `frame.rs`,
`query_options.rs`), `TIDY.md`, and the kit's fault tests for the new
case. No other test changes.

Nothing is missing or weakened.

# First round (at 2773a666c4ecdd5e7e659d21d97f1cb06d104714, Verdict: fail)


Fidelity review of slice LB1 (founder decisions 103 and 106), first
round. Base `0142cbf`. Go reference: gotoesdev/gotoes `8fb72a1` (merge of
`dba19de`). I read the Go test files at `8fb72a1`, `git show dba19de`, and
the Rust tests named below at `2773a66`. I did not build or run anything.

The kit suite `assert_latest_schema_type` runs on the memory store
(`crates/gotoes-memorystore/tests/contracts.rs`,
`crates/gotoes-testkit/tests/memory_store.rs`), on PostgreSQL
(`crates/gotoes-postgres/src/database_tests/kit_tests.rs`), through the
server (`served_kit_tests.rs`) and through the client
(`crates/gotoes-client/tests/contracts/suites.rs`), so each kit case below
covers Go's memorystore and postgresstore runs of the contract.

## Findings

### 1. Weakened: the three builder tests of `query_builder_latest_schema_test.go` do not compare the parameters' types

Go compares the whole argument list with `require.Equal`, which compares
each value's Go type (`int64(12)`, `int64(7)`, strings). The Rust ports
compare the parameters' text (`args.values()`) and only some of their
types (`args.types()`):

- `given_one_boundary_and_no_filters_when_building_the_tail_query_then_every_row_from_the_boundary_is_selected`
  (`crates/gotoes-postgres/src/query_sql/tests.rs`): Go asserts
  `[]interface{}{int64(7)}`; Rust asserts `values() == ["7"]` and no type.
  The one parameter is the boundary; added as `Type::TEXT` it would pass
  the Rust test and fail Go's.
- `given_one_boundary_and_two_filters_when_building_the_tail_query_then_the_boundary_applies_to_the_or_of_the_filters`:
  Go asserts all five typed values; Rust asserts the types of parameters
  0 and 4 only, not 1, 2 and 3.
- `given_no_boundary_when_building_the_query_then_only_the_filters_select`:
  Go asserts `[]interface{}{"scope-a"}`; Rust asserts the text and no type.

The fix is one assertion each, as the file's FromTime test already does
(`assert_eq!(args.types(), [Type::TIMESTAMPTZ])`):
`[TEXT, TEXT, TEXT, TEXT, INT8]`, `[INT8]` and `[TEXT]`.

Nothing else is missing or weakened.

## Go tests and their status

### `internal/testutil/from_latest_schema_type_contract.go` (`RunFromLatestSchemaTypeContract`)

| Go case | Status | Rust |
|---|---|---|
| Given one scope with a boundary ... then the boundary and tail are returned | ported | `latest_schema::boundary_and_tail` |
| Given a scope without a boundary ... then the branch starts from the beginning | ported | `latest_schema::no_boundary` |
| Given another owner's events and no boundary ... only the filtered owner's events are returned | ported | `latest_schema::other_owner_no_boundary` |
| Given another owner's events after the boundary ... the tail holds only the filtered owner's events | ported | `latest_schema::other_owner_after_boundary` |
| Given the boundary type is absent from the tail filter ... then only the later tail types are returned (changed by `dba19de`: `[tail]`) | ported | `latest_schema::boundary_type_not_in_the_filter`, expects `["tail"]` |
| Given a live rewind query when an event is appended after boundary resolution then it is delivered exactly once | ported | `latest_schema::live_rewind` (3 s for the two events, then nothing within 300 ms) |
| Given FromLatestSchemaType and SinceSequence / FromTime / FromInterval / LatestN ... rejected (four table cases) | not applicable | `MAPPING.md` row 307: "The start-selector rejection cases have no form: `Start` holds one selector" (also row 341) |
| Removed by `dba19de`: "Given scopes with different boundaries ... each branch contributes its own boundary and tail" | superseded by decision 103 | Rust's `a_boundary_for_each_branch` removed; replaced by `filter_list::later_boundary` |
| Moved by `dba19de` to the filters file: "Given overlapping branches ..." | see the filters file | |

### `internal/testutil/from_latest_schema_type_filters_contract.go`

| Go case | Status | Rust |
|---|---|---|
| Given filters whose latest boundary events are at different sequences when queried ... starts at the later boundary | ported | `latest_schema::filter_list::later_boundary` (same five events, `["a-boundary", "a-tail"]`) |
| Given one filter with a boundary event and one without ... the filter without one starts at the boundary too | ported | `filter_list::a_filter_without_a_boundary` (`["a-boundary", "b-tail"]`) |
| Given overlapping filters ... matching events are emitted once in global sequence order | ported | `latest_schema::overlapping_branches` (same events and filters, `["boundary", "tail"]`; the case keeps Go's earlier name, "overlapping branches") |
| Given filters whose latest boundary events are at different sequences when a live stream is opened ... delivers the appended tail | ported | `filter_list::live_later_boundary` (caught up first, `b-live` appended, `["a-boundary", "a-tail", "b-live"]`, then nothing more) |

### `internal/testutil/from_latest_schema_type_delivery_contract.go`

| Go case | Status | Rust |
|---|---|---|
| Given a filter for accepted quotes when queried from the latest requested quote ... | ported | `latest_schema::delivery::requested_quote_not_delivered` (`appendQuoteHistory` as `quote_history`, `["accepted-1", "accepted-2"]`) |
| Given a filter for accepted quotes when a live stream is opened from the latest requested quote ... | ported | `delivery::live_requested_quote_not_delivered` (`["accepted-1", "accepted-2", "accepted-live"]`, then nothing more) |

### `internal/testutil/from_latest_schema_type_resolution_contract.go`

| Go case | Status | Rust |
|---|---|---|
| Given a newer boundary-type event outside every filter when queried ... starts at the latest matching one | ported | `latest_schema::resolution::boundary_outside_the_filter` (`["a-boundary", "a-tail", "a-later"]`) |
| Given a newer boundary-type event outside every filter when a live stream is opened ... | ported | `resolution::live_boundary_outside_the_filter` (`[..., "a-live"]`, then nothing more) |
| Given ToSequence below a later boundary event ... at or below ToSequence | ported | `resolution::to_seq_below_a_later_boundary` (`to_seq` the tail's sequence, `["boundary-1", "tail"]`) |

### `postgresstore/query_builder_latest_schema_test.go`

| Go test | Status | Rust (`crates/gotoes-postgres/src/query_sql/tests.rs`) |
|---|---|---|
| `TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters` | weakened (finding 1) | `given_one_boundary_and_two_filters_...`: same SQL fragment and argument text; types of parameters 1 to 3 not compared |
| `TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected` | weakened (finding 1) | `given_one_boundary_and_no_filters_...`: `WHERE seq >= $1 AND` and `["7"]`; the boundary's type (`INT8`) not compared |
| `TestBuildQuery_GivenNoBoundaryWhenBuildingTheQueryThenOnlyTheFiltersSelect` | weakened (finding 1) | `given_no_boundary_...`: `WHERE (owner IN ($1)) AND`, no `seq =` (and no `seq >=`, more than Go), `["scope-a"]`; type not compared. Go's `FromLatestSchemaType` option has no counterpart because `ReadQuery` holds no start; boundary `None` is Go's 0 (`MAPPING.md` row 959) |
| Removed by `dba19de`: `TestBuildQuery_GivenPerBranchBoundaries...` | superseded by decision 103 | Rust port removed and replaced as above |

### `postgresstore/query_match_test.go`

| Go test / query | Status | Rust |
|---|---|---|
| `TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows`, with one boundary (`ResolveLatestSchemaBoundary`, `MatchesQuery(..., boundary, ...)`, `QueryAndArgs(..., boundary)`) | ported | `database_tests/read_tests/query_match_tests.rs` `given_every_kind_of_row_when_each_query_runs_as_the_predicate_and_as_sql_...`: reads the one boundary with `latest_schema_boundary`, sets `selection.boundary`, compares SQL and predicate |
| query "FromLatestSchemaType whose boundary row the filters reject" (added) | ported | `query_match/tests.rs` `latest_queries`, "... the filters reject" (quotes, `quote_withdrawn_v1` for Go's `order_shipped_v1`); run both ways by the DB test, and the unit test expects `[11]` with boundary 10 (Go's correct answer, per `dba19de`'s mutation note) |
| query "FromLatestSchemaType whose boundary row the filters accept" (added) | ported | "... the filters accept" (`quote_received_v1`, `quote_withdrawn_v1`); unit test expects `[10, 11]` with boundary 10 |
| the other two latest-of-type queries, now with one boundary | ported | "with no filters" (boundary 10, `[10, 11]`), "with two branches" (boundary 9, `[9]`, was `[8, 9]`), "no row has" (no boundary); checked against Go's fixture by hand |

### `postgresstore/at_least_sequence_internal_test.go` and `memorystore/subscription_test.go` (the lines `dba19de` changed)

`dba19de` changes only the reader's or subscription's boundary argument,
`nil` (`[]int64`) to `0` (`int64`), for reads without
`FromLatestSchemaType`. No input or expected result changes.

| Go test | Status | Reason |
|---|---|---|
| `missedDeadlineReader` helper and the `TestMissedDeadline_*`, `TestAtDeadline_*`, `TestPrimaryBoundsIfUp_*`, `TestAwaitAtLeast_*`, `TestReplicaWalk_*` tests that use it; `TestMissedDeadline_GivenAStoreNotStarted_ThenTheMissIsLoggedOnceAtWarn` | not applicable | replica reads, phase G: `MAPPING.md` rows 586 (`NewWithEndpoints`, not yet mapped) and 938 ("Go's replica paths ... are phase G's"); and the changed line is the boundary argument's form, Go's 0 being Rust's `boundary: None` (rows 959 and 274; the Rust constructions changed likewise, e.g. `live_stream/tests.rs`) |
| `TestStart_GivenAnAtLeastWaitThatProvedAboveThePersistedWatermark_ThenTheReadStartsThereAnchored` | not applicable for LB1 | only the boundary argument's form changed (rows 959 and 274); nothing of LB1's behaviour to port |
| `TestSignalWithAPendingSignalReturnsAtOnce` | not applicable for LB1 | as above: `newSubscription(..., nil)` became `(..., 0)`; nothing of LB1's behaviour to port |

### `sse/handler_resume_latest_schema_test.go`

| Go test / table case | Status | Rust |
|---|---|---|
| `TestHandler_GivenAFromLatestSchemaTypeStreamOverTwoFilters_WhenSubscriberResumesAfterADeliveredEvent_ThenTheResumedStreamDeliversTheSameLaterEvents` | ported | `crates/gotoes-server/src/routes/stream/resume_latest_schema_tests.rs` `given_a_from_latest_schema_type_stream_over_two_filters_when_the_subscriber_resumes_after_a_delivered_event_...` |
| grant accepting the boundary type x cut after the first delivered event | ported | grant `&[]`, `starts_at_boundary` true, cut 0 |
| grant accepting the boundary type x cut after a later event | ported | cut 1 |
| grant without the boundary type x cut after the first delivered event | ported | grant `["quote_accepted_v1"]` (Go's `test_event_v1`, the type of every non-boundary event), cut 0 |
| grant without the boundary type x cut after a later event | ported | cut 1 |

Same seven events in the same order and owners, same first-id check
(`wantFirst`), same comparison of the resumed ids with
`original[cut+1:]`. Go sets the start in the handler's configuration; the
Rust query names it, as the file says. Each frame has a deadline
(`frame_past_heartbeats`), as Go's 2 s `frameReadDeadline`.

## Rust tests that assert behaviour no Go test asserts

None contradicts Go `8fb72a1`. Each rests on a founder decision:

- `latest_schema::resumed` (three cases), `resolved_start::latest_of_schema_type`,
  `query_rules/start_tests.rs`
  `given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_for_every_filter_list`,
  `routes/query_start_tests.rs` and `routes/stream/reported_start_tests.rs`
  (the start line and start frame for `from_latest_schema_type` with any
  filters): the reported start, one below the one boundary, `None` with no
  boundary or a boundary at sequence 1. Go's stores report no start; these
  rest on decisions 92, 103 and 106 (`MAPPING.md` rows 261 to 264, 1340).
  Their delivered events agree with Go's rule.
- `query_rules/boundaries_tests.rs`
  `given_overlapping_filters_then_the_read_stops_at_the_newest_revision`
  asserts how many events the boundary search reads (1). Go's memory store
  scans every event; this is a cost property of the Rust search
  (`TIDY.md` "2026-12-26, slice SR1" item 4), not a different result.
- The other new and changed tests in `boundaries_tests.rs`,
  `gotoes-memorystore/src/query/latest_schema_tests.rs` and
  `read_tests/basic_tests.rs` assert Go `8fb72a1`'s rule (one boundary, at
  or below `to_seq`, matched with schema types left out; the boundary
  event delivered only if the filters accept it).
- `contract/fault_tests/latest_schema_tests.rs`: the suite's own tests,
  which Go does not have.
