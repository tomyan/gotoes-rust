Commit: 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8
Verdict: pass

# Fidelity review, slice P2

Base 90f0b05623aebb918657b48651e979de49fcba3f. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

Nothing is missing or weakened. Four findings follow the table; none of them changes the verdict, and findings 1 and 2 need a decision from the slice's owner.

## What was checked

- Every test function and table case of the seven Go test files was read against `crates/gotoes-postgres/src/filter_sql/tests.rs` and `crates/gotoes-postgres/src/error_class/tests.rs` as they are at the commit.
- `golden/postgres_query.json` was regenerated: the Go tree at 9bdd029 was exported to a scratch directory, `golden/gen/postgres_query_gen_test.go.txt` was copied in as `postgresstore/zz_gen_test.go` and run with the command in its header. The output is byte for byte the committed file (348 calls of `filterConditions`, 432 filter lists, 879 errors, 140 codes). The generator calls Go's `filterConditions`, `buildQueryAndArgsWithBoundaries`, `classifyReaderError`, `isWriteRefusal`, `isUnreachable` and `serverNotAcceptingConnections` themselves; it does not restate them.
- `cargo test -p gotoes-postgres` at the commit: 27 passed, 0 failed, 0 ignored.

Rust test names below are in `filter_sql::tests` (F) or `error_class::tests` (E).

## Go tests and their status

### `reader_error_class_test.go`

`TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures`: ported as E `classify_reader_error_sorts_unrecoverable_from_recoverable_failures`, 19 cases of 19, same names, same expected class. Each Go error is written as the `ErrorFacts` Go's probes find in it; the same 19 errors, built in Go as the Go test builds them, are rows of the golden file with the same facts, and E `given_each_error_when_classed_then_the_three_answers_are_gos` checks them too.

| Go case | Rust facts | Expected | Status |
|---|---|---|---|
| read-only transaction (25006) | `25006` | recoverable | ported |
| insufficient privilege (42501) | `42501` | recoverable | ported |
| undefined table (42P01) | `42P01` | unrecoverable | ported |
| a checkpoint row that does not decode | `MalformedCheckpoint` | unrecoverable | ported |
| a checkpoint row whose id and payload disagree | `MalformedCheckpoint` | unrecoverable | ported |
| an unrecoverable code wrapped twice | `42P01` | unrecoverable | ported; see finding 3 |
| an unrecoverable code inside a join | `42P01` | unrecoverable | ported; see finding 3 |
| lock not available (55P03) | `55P03` | recoverable | ported |
| admin shutdown (57P01) | `57P01` | recoverable | ported |
| connection failure (08006) | `08006` | recoverable | ported |
| too many connections (53300) | `53300` | recoverable | ported |
| serialization failure (40001) | `40001` | recoverable | ported |
| deadlock (40P01) | `40P01` | recoverable | ported |
| query canceled (57014) | `57014` | recoverable | ported |
| a bad pooled connection | `BadConnection` | recoverable | ported |
| a connection cut mid-reply | `UnexpectedEndOfFile` | recoverable | ported |
| a reset connection | `ConnectionReset, Network` | recoverable | ported |
| a deadline | `DeadlineExceeded, Network` | recoverable | ported |
| an error with no code | no code, no kind | recoverable | ported |

`TestReaderStep_IsFillForAGapFillAndReadOtherwise` (2 cases: a refused gap fill, a failed query): not applicable. MAPPING row "`readerStep`, `problemOf`, `refusedSource`", which names this test and defers it to slice E6.

### `endpoint_reachability_internal_test.go`

`TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount`: ported as E `given_each_sqlstate_then_only_the_connection_refusals_count`, 15 cases of 15, same codes, same answers.

| Code | Expected | Status |
|---|---|---|
| 57P01, 57P02, 57P03, 53300, 08000, 08006, 08001, 08004 | true | ported |
| 08P01, 28P01, 28000, 3D000, 42P01, 42501, 53200 | false | ported |

### `query_builder_latest_schema_test.go`

`TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr`: not applicable. MAPPING row "the rest of `query_builder.go`" leaves out the `FromLatestSchemaType` boundaries. The part of its expectation that is in the slice (`owner IN ($n) AND schema_type IN ($m)` inside each branch, branches joined with ` OR `, parameters numbered across branches) is covered by F `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`.

### `query_builder_time_test.go`

`TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter`: not applicable. Same MAPPING row: `FromTime` is left out.

### `query_match_test.go`

| Go test | Status |
|---|---|
| `TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows` (18 queries: no filters; namespace; namespace and schema types; owners; owner wildcard; owner system; aggregate type and ids; two branches; SinceSequence; ToSequence; SinceSequence and ToSequence with a filter; FromTime; FromTime equal to rows' created; FromTime 400 ns after; FromTime 600 ns after; FromLatestSchemaType with no filters; with two branches; of a type no row has) | not applicable. MAPPING rows "`matchesQuery` and the rest of `query_match.go`" (slice E5) and "the rest of `query_builder.go`" (the statement, slice E3). The test compares `matchesQuery` with the full statement run in a database; neither side is in the slice. |
| `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes` | not applicable. Same rows: it checks the fixture of the test above. |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_WhenReadLiveAndHistorically_ThenBothDeliverTheRowAtItsMicrosecond` | not applicable. Same rows: `roundFromTime`, `FromTime`, live and historical reads. |

### `query_builder_test.go`

| Go test | Status |
|---|---|
| `TestQueryBuilder_SingleFilter` (`AggregateIDs: ["a"]` selects one of three events) | not applicable, see finding 1. It runs `AddEvent` and `QueryEvents` on a database; MAPPING row "the rest of `query_builder.go`" leaves out the statement round the condition until the historical reader (slice E3). The text Go writes for one aggregate ID, `aggregate_id IN ($1)`, is checked by F `given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos`. |
| `TestQueryBuilder_MultipleAggregateIDs` (`AggregateIDs: ["id1", "id3"]` selects two of four events) | not applicable, see finding 1. Same row. The text for two aggregate IDs, `aggregate_id IN ($1, $2)`, is checked by the same Rust test and by the contract case "aggregate IDs". |

### `filter_contract_test.go`

| Go test | Status |
|---|---|
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents` (the 15 cases of `internal/filtercontract`) | not applicable, see finding 1. It appends and reads through a store on a database; MAPPING row "the rest of `query_builder.go`" (statement and historical reader, slice E3). For each of the 15 cases the condition and parameters Go builds are checked by F `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`, and F `given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go` checks that all 15 are in the table with the contract's filters. |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel` (the same 15 cases, live) | not applicable, see finding 1. MAPPING row "`matchesQuery` and the rest of `query_match.go`" (buffer and live streams, slice E5). |

The 15 contract cases, all present in the golden table with the SQL Go writes: no filters; empty filter; one owner; two owners; owner wildcard; owner and wildcard; owner matching nothing; empty owners with namespace; namespace; aggregate type; aggregate IDs; schema types; owner and schema type in one filter; owner and namespace in one filter; either of two filters.

### Go source in the slice with no Go test of its own

| Go | Rust test | Support |
|---|---|---|
| `queryArgs.add` | F `given_query_args_when_values_are_added_then_each_placeholder_is_its_position_from_one` | Go source: `$%d` of the length after the append. |
| `filterConditions` | F `given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos` (348 rows), F `given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter` | Golden rows written by Go; the wildcard case follows `containsString(filter.Owners, "*")`. |
| branch conditions of `buildQueryAndArgsWithBoundaries` | F `given_each_filter_list_...` (432 rows), F `given_no_filters_then_there_is_no_condition_and_an_empty_filter_is_true`, F `given_two_filters_then_they_are_joined_with_or_in_one_pair_of_parentheses` | Golden rows written by Go; the two written-out cases are the contract rows "no filters", "empty filter" and "either of two filters". |
| `isWriteRefusal` | E `given_each_error_when_classed_then_the_three_answers_are_gos` (879 rows), E `given_a_code_one_character_from_a_named_code_then_it_is_not_that_code` | Golden rows written by Go; Go looks the whole code up in a map, so a near code is not a refusal. |
| `isUnreachable` | E `given_each_error_...`, E `given_a_deadline_then_it_is_unreachable_only_when_the_check_ended_and_the_caller_did_not`, E `given_a_network_error_with_a_sqlstate_then_the_sqlstate_decides` | Golden rows written by Go under each of the four states of the two contexts; the two written-out tests follow the order of the conditions in the Go function. |
| `serverNotAcceptingConnections` | E `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos` (140 rows) | Golden rows written by Go, but see finding 2. |

The three tests E `given_the_golden_errors_then_...` assert only that the golden table holds each kind and each answer; they assert nothing about Rust behaviour.

## Findings

1. **Four Go tests that need a database are deferred without a MAPPING row that names them.** `TestQueryBuilder_SingleFilter`, `TestQueryBuilder_MultipleAggregateIDs` and the two `TestFilterContract_GivenAPostgresStore_...` tests are counted here as not applicable because the items they run (the `SELECT` statement, the historical reader, live streams) are rows of MAPPING left to slices E3 and E5. No row names these tests, as the `readerStep` row names `TestReaderStep_...` and the append section names `TestPrepareBatchEvent_...`. `PLAN.md` phase E item 9 covers the contract suites; nothing written covers the two `TestQueryBuilder_*` tests. Recommended: name the four tests, with the slice that ports each, in the rows "the rest of `query_builder.go`" and "`matchesQuery` and the rest of `query_match.go`", so that they are not lost when those slices start. Until those slices, the only check that the filter SQL selects the right rows is that its text equals Go's.

2. **One Rust test asserts behaviour Go does not have.** E `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos` asserts that `server_not_accepting_connections` returns `false` for `"8"`, `"0"`, `"5"` and `""`. Go panics for these (`pq.ErrorCode.Class` slices the first two bytes); the golden rows record `panics: true`, and the test asserts that these four are the only such rows. The difference is recorded in the MAPPING row for `serverNotAcceptingConnections` ("Reported as a Go finding"), with status `proposed`. `CLAUDE.md` says that where Go looks wrong the port stops and reports it and does not settle it in Rust; the choice of `false` here settles it, so the founder should confirm it when the row is approved.

3. **Two Go cases are the same Rust input as a third.** "an unrecoverable code wrapped twice" and "an unrecoverable code inside a join" test that `errors.As` finds the code through `%w` wrapping and through `errors.Join`. In Rust both are `code("42P01")`, the same facts as "undefined table (42P01)", because finding the code in a chain is not in this slice: MAPPING row "the error chain that `classifyReaderError`, `isWriteRefusal` and `isUnreachable` inspect" leaves the mapping from a driver error onto `ErrorFacts` to the driver's slice. The names and expected results are kept, so nothing is lost now; the slice that writes that mapping must port these two cases against real wrapped and joined errors. The same holds for the rule that the first PostgreSQL error in a chain decides (golden rows "SQLSTATE X joined before SQLSTATE Y").

4. **The ported error tests take Go's errors as facts written by hand.** The facts in `CLASSIFY_CASES` agree with what Go's own probes find in the same errors (the golden rows of the same names, regenerated in this review), including that `context.DeadlineExceeded` and a reset `net.OpError` are also a `net.Error`. No discrepancy found.
