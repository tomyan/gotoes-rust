Commit: 8a4326674174b5dd8d9124ce65cd85a904636c3a
Verdict: pass

# Fidelity review, slice P2

Base 90f0b05. The slice is commits 895257a and 8a43266. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. This report replaces the one on 895257a.

Nothing is missing or weakened. The three findings of the earlier report that asked for a change are fixed in this commit. Three notes follow the tables; none changes the verdict.

## What was checked

- Every test function and table case of the seven Go test files was read against `crates/gotoes-postgres/src/filter_sql/tests.rs` and `crates/gotoes-postgres/src/error_class/tests.rs` as they are at the commit.
- `golden/postgres_query.json` was regenerated: the Go tree at 9bdd029 was exported to a scratch directory, `golden/gen/postgres_query_gen_test.go.txt` (as at the commit) was copied in as `postgresstore/zz_gen_test.go` and run with the command in its header. The output is byte for byte the committed file: 396 calls of `filterConditions`, 490 filter lists, 957 errors, 142 codes. The generator calls Go's `filterConditions`, `buildQueryAndArgsWithBoundaries`, `classifyReaderError`, `isWriteRefusal`, `isUnreachable` and `serverNotAcceptingConnections` themselves, and finds each error's SQLSTATE and kinds with the same `errors.As` and `errors.Is` probes the Go functions use; it does not restate them.
- The 19 cases of `TestClassifyReaderError` were looked up in the regenerated table by name: the facts written by hand in `CLASSIFY_CASES` equal the facts Go's probes find, and the class equals Go's, for all 19.
- `cargo test -p gotoes-postgres` at the commit (HEAD of the working tree is the commit, with no local change): 37 unit tests passed, 0 failed, 0 ignored; 21 of them are this slice's (14 in `error_class::tests`, 7 in `filter_sql::tests`).
- The Go checkout was not modified.

Rust test names below are in `filter_sql::tests` (F) or `error_class::tests` (E).

## Go tests and their status

### `reader_error_class_test.go`

`TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures`: ported as E `classify_reader_error_sorts_unrecoverable_from_recoverable_failures`, 19 cases of 19, same names, same expected class, compared with `assert_eq!`. The same 19 errors, built in Go as the Go test builds them, are rows of the golden table, and E `given_each_error_when_classed_then_the_three_answers_are_gos` checks them too.

| Go case | Rust facts | Expected | Status |
|---|---|---|---|
| read-only transaction (25006) | `25006` | recoverable | ported |
| insufficient privilege (42501) | `42501` | recoverable | ported |
| undefined table (42P01) | `42P01` | unrecoverable | ported |
| a checkpoint row that does not decode | `MalformedCheckpoint` | unrecoverable | ported |
| a checkpoint row whose id and payload disagree | `MalformedCheckpoint` | unrecoverable | ported |
| an unrecoverable code wrapped twice | `42P01` | unrecoverable | ported for the class; the search through `%w` is not applicable here, see note 1 |
| an unrecoverable code inside a join | `42P01` | unrecoverable | ported for the class; the search through `errors.Join` is not applicable here, see note 1 |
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

`TestReaderStep_IsFillForAGapFillAndReadOtherwise` (2 cases: a refused gap fill, a failed query): not applicable. MAPPING row "`readerStep`, `problemOf`, `refusedSource`", which names this test and leaves it to slice E6.

### `endpoint_reachability_internal_test.go`

`TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount`: ported as E `given_each_sqlstate_then_only_the_connection_refusals_count`, 15 cases of 15, same codes, same answers. The function now returns `Result<bool, SqlStateTooShort>`; each case is compared with `Ok(wanted)`, which is as strict as Go's `require.Equal`.

| Code | Expected | Status |
|---|---|---|
| 57P01, 57P02, 57P03, 53300, 08000, 08006, 08001, 08004 | true | ported |
| 08P01, 28P01, 28000, 3D000, 42P01, 42501, 53200 | false | ported |

### `query_builder_latest_schema_test.go`

`TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr`: not applicable. MAPPING row "the rest of `query_builder.go`" leaves out the `FromLatestSchemaType` boundaries and names this test as ported with start positions. The part of its expectation that is in the slice (`owner IN ($n) AND schema_type IN ($m)` inside each branch, branches joined with ` OR `, parameters numbered across branches) is covered by F `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`.

### `query_builder_time_test.go`

`TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter`: not applicable. Same MAPPING row, which names this test: `FromTime` is left out.

### `query_match_test.go`

| Go test | Status |
|---|---|
| `TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows` (18 queries: no filters; namespace; namespace and schema types; owners; owner wildcard; owner system; aggregate type and ids; two branches; SinceSequence; ToSequence; SinceSequence and ToSequence with a filter; FromTime; FromTime equal to rows' created; FromTime 400 ns after; FromTime 600 ns after; FromLatestSchemaType with no filters; with two branches; of a type no row has) | not applicable. MAPPING row "`matchesQuery` and the rest of `query_match.go`" names the three `TestQueryMatch_*` tests and leaves them to slice E5. The test compares `matchesQuery` with the full statement run in a database; neither side is in the slice. |
| `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes` | not applicable. Same row: it checks the fixture of the test above. |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_WhenReadLiveAndHistorically_ThenBothDeliverTheRowAtItsMicrosecond` | not applicable. Same row: `roundFromTime`, `FromTime`, live and historical reads. |

### `query_builder_test.go`

| Go test | Status |
|---|---|
| `TestQueryBuilder_SingleFilter` (`AggregateIDs: ["a"]` selects one of three events) | not applicable. It runs `AddEvent` and `QueryEvents` on a database; MAPPING row "the rest of `query_builder.go`" now names it and leaves it to the historical reader (slice E3). The text Go writes for one aggregate ID, `aggregate_id IN ($1)`, is checked by F `given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos` (row "fields set: aggregate IDs"). |
| `TestQueryBuilder_MultipleAggregateIDs` (`AggregateIDs: ["id1", "id3"]` selects two of four events) | not applicable. Same row, which names it. The text for two aggregate IDs, `aggregate_id IN ($1, $2)`, is checked by the same Rust test (row "two aggregate IDs") and by the contract case "aggregate IDs". |

### `filter_contract_test.go`

| Go test | Status |
|---|---|
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents` (the 15 cases of `internal/filtercontract`) | not applicable. It appends and reads through a store on a database; MAPPING row "`matchesQuery` and the rest of `query_match.go`" now names it and leaves it to the historical reader (slice E3). For each of the 15 cases the condition and parameters Go builds are checked by F `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`, and F `given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go` checks that all 15 are in the table with the contract's filters. |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel` (the same 15 cases, live) | not applicable. Same row, which names it and leaves it to live streams (slice E5). |

The 15 contract cases, all present in the golden table with the SQL Go writes: no filters; empty filter; one owner; two owners; owner wildcard; owner and wildcard; owner matching nothing; empty owners with namespace; namespace; aggregate type; aggregate IDs; schema types; owner and schema type in one filter; owner and namespace in one filter; either of two filters.

## Rust tests with no Go test of their own, and what supports each

| Rust test | Support |
|---|---|
| F `given_query_args_when_values_are_added_then_each_placeholder_is_its_position_from_one` | Go source, `queryArgs.add`: `$%d` of the length after the append. |
| F `given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos` (396 rows) | Golden rows written by Go's `filterConditions`. |
| F `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos` (490 rows) | Golden rows written by Go's `buildQueryAndArgsWithBoundaries` with no options. |
| F `given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go` | Compares two golden files; asserts nothing about Rust behaviour. |
| F `given_no_filters_then_there_is_no_condition_and_an_empty_filter_is_true` | Golden rows "filter contract: no filters" (no condition) and "filter contract: empty filter" (`(TRUE)`). |
| F `given_two_filters_then_they_are_joined_with_or_in_one_pair_of_parentheses` | Golden row "filter contract: either of two filters": `(owner IN ($1) OR namespace = $2 AND aggregate_id IN ($3))`, parameters `review`, `payments`, `p-2`. |
| F `given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter` | Go source: `containsString(filter.Owners, "*")` suppresses the owner condition before any owner is added; the namespace is then `$1`. Golden row "the wildcard in the middle of owners" gives no condition for the same owners. |
| E `given_each_error_when_classed_then_the_three_answers_are_gos` (957 rows, each with its kinds in two orders) | Golden rows written by Go's three functions. Go's probes do not depend on an order of kinds, so the reversed order asserts nothing Go does not. |
| E `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos` (142 rows) | Golden rows written by Go; see note 2 for the four rows where Go panics. |
| E `given_a_sqlstate_shorter_than_two_bytes_then_there_is_no_answer_unless_a_kind_decides_first` | Golden rows `SQLSTATE ""` and `SQLSTATE "8"`, alone and joined with a DNS error, a deadline and `io.EOF`, under the states of the two contexts; see note 2. |
| E `given_a_sqlstate_shorter_than_two_bytes_then_it_is_recoverable_and_no_write_refusal` | Go source: both functions look the whole code up in a map and do not call `Class`. Golden rows `SQLSTATE ""` and `SQLSTATE "8"`. |
| E `given_a_malformed_checkpoint_with_other_kinds_then_it_is_unrecoverable` | Go source: `errors.As` for `*malformedCheckpointError` is the first test of `classifyReaderError`. Golden rows "a checkpoint row that does not decode because ...". |
| E `given_an_unreachable_kind_among_others_and_a_sqlstate_then_it_is_unreachable` | Go source: the `errors.Is` tests of `isUnreachable` come before the SQLSTATE. Golden rows "SQLSTATE 28P01 joined with a deadline and a bad connection" and the like. |
| E `given_a_code_one_character_from_a_named_code_then_it_is_not_that_code` | Go source: map lookups of the whole code. |
| E `given_a_deadline_then_it_is_unreachable_only_when_the_check_ended_and_the_caller_did_not` | Go source: `errors.Is(err, context.DeadlineExceeded) && checkCtx.Err() != nil && callerCtx.Err() == nil`, then `28P01` answers false. |
| E `given_a_network_error_with_a_sqlstate_then_the_sqlstate_decides` | Go source: `errors.As(err, &pqErr)` returns before the `net.Error` test. |
| E `given_the_golden_errors_then_every_kind_occurs`, `..._every_reader_failure_occurs_with_and_without_a_write_refusal`, `..._both_answers_on_reachability_occur_under_each_state_of_the_contexts` | They assert only what the golden table holds; nothing about Rust behaviour. |

No Rust test asserts behaviour that neither a Go test nor the Go source supports, with the one recorded difference in note 2.

## Findings of the earlier report

| Earlier finding | State at this commit |
|---|---|
| 1. Four Go tests that need a database were deferred without a MAPPING row naming them. | Fixed. The rows "the rest of `query_builder.go`" and "`matchesQuery` and the rest of `query_match.go`" name `TestQueryBuilder_SingleFilter`, `TestQueryBuilder_MultipleAggregateIDs` and the two `TestFilterContract_GivenAPostgresStore_*` tests, with the slice that ports each (E3, E5). |
| 2. A Rust test asserted `false` where Go panics. | Fixed. `server_not_accepting_connections` and `is_unreachable` return `Err(SqlStateTooShort)` exactly where Go panics; the generator records `isUnreachable`'s panics (`unreachable_panics`, 30 rows over 8 errors) as well as the four codes; the tests assert `Err` for those rows and `Ok` of Go's answer for every other. |
| 3. Two Go cases are the same Rust input as a third. | Recorded. The MAPPING row for the error chain says the driver slice ports the two chain cases against real wrapped and joined errors, and the rule that the first PostgreSQL error in a chain decides. |
| 4. The ported error tests take Go's errors as facts written by hand. | Checked again against the regenerated table; no discrepancy. |

## Notes

1. **Two cases of `TestClassifyReaderError` test in Go what this slice cannot hold.** "an unrecoverable code wrapped twice" and "an unrecoverable code inside a join" check that `errors.As` finds the code through `%w` and through `errors.Join`. In Rust both are `code("42P01")`, the facts of "undefined table (42P01)". The class is ported; the search of the chain is not applicable under the MAPPING row "the error chain that `classifyReaderError`, `isWriteRefusal` and `isUnreachable` inspect", which names both cases and gives them to the driver's slice. That slice owes them.

2. **Where Go panics, Rust returns an error.** For a SQLSTATE shorter than two bytes that reaches `pq.ErrorCode.Class`, Go panics; the Rust tests assert `Err(SqlStateTooShort)` there. This is a Go construct with a different Rust form, recorded in the MAPPING rows for `serverNotAcceptingConnections` and `isUnreachable` (status `proposed`, "Reported as a Go finding"). The places agree with Go one for one: the golden rows with `panics` or `unreachable_panics` are exactly the rows for which Rust returns the error, and no other row does.

3. **Until slices E3 and E5, the only check that the filter SQL selects the right events is that its text equals Go's.** The six Go tests that run the SQL on a database are deferred by MAPPING rows that name them. Those slices must port them, including all 15 contract cases in both the historical and the live form.
