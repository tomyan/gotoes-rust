Commit: d880b751e64490fd40aa42a7807c0ed51080ac28
Verdict: pass

# Fidelity review, slice P2 (on main)

- Reviewed: `d880b751e64490fd40aa42a7807c0ed51080ac28`. The commits after it on the branch (`f117285`, `cf15e22`) change only `reviews/P2/*`.
- Base: `edab7bfbfb5fd6131edee032765e23acb60ad4c3` (P3's reviewed head).
- Go reference: `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`golden/SOURCE`). The files: `postgresstore/query_builder.go`, `reader_error_class.go`, `endpoint_reachability.go` (`isUnreachable`, `serverNotAcceptingConnections`).
- Go test files in scope: `query_builder_test.go`, `query_builder_latest_schema_test.go`, `query_builder_time_test.go`, `reader_error_class_test.go`, `endpoint_reachability_internal_test.go`. Also checked are `filter_contract_test.go` and `query_match_test.go`, which run the filter SQL against a database. `git grep` at 9bdd029 finds no other Go test that calls `filterConditions`, `classifyReaderError`, `isWriteRefusal`, `isUnreachable` or `serverNotAcceptingConnections` directly.

## Golden table regeneration

I made a clean detached worktree of `/home/user/gotoes` at 9bdd029 and copied `golden/gen/postgres_query_gen_test.go.txt` (from d880b75) to `postgresstore/zz_gen_test.go`. Then I ran the header's command:
`env -u DATABASE_URL POSTGRES_QUERY_GOLDEN=<scratch> go test ./postgresstore -run 'TestZZWritePostgresQueryGolden' -count=1 -timeout 60s` (go1.24.7). The test passed. The output matches `golden/postgres_query.json` at d880b75 byte for byte (`cmp` is silent; sha256 `5a0e8601…0951` for both). The table holds 396 filterConditions calls, 490 filter lists, 957 errors and 142 codes. These are the counts the Rust tests assert.

The generator records a SQLSTATE and kinds for each error with the same `errors.As`/`errors.Is` probes Go's predicates use. It takes the answers from the Go functions themselves, panics included. So the table is Go's output and not a copy of the Rust model.

## Rust tests run

`cargo test -p gotoes-postgres --offline` (timeout 500 s) gave 39 passed and 0 failed. All 18 tests in `error_class` and `filter_sql` pass.

## Go tests and their status

| Go test / case | Status | Rust test or reason |
|---|---|---|
| `TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures` (19 cases) | ported | `error_class::tests::classify_reader_error_sorts_unrecoverable_from_recoverable_failures` (`CLASSIFY_CASES`, all 19 rows by name, same expected class). All 19 Go errors are also in the golden error table (generator `zzErrors`/`zzPlainErrors`), and `given_each_error_when_classed_then_the_three_answers_are_gos` checks them. I compared the golden kinds and SQLSTATE for each case with the hand-written `ErrorFacts`, and they agree. Example: "a reset connection" is `[connection_reset, network]` and "a deadline" is `[deadline_exceeded, network]`. |
| … "read-only transaction (25006)", "insufficient privilege (42501)", "undefined table (42P01)", "lock not available (55P03)", "admin shutdown (57P01)", "connection failure (08006)", "too many connections (53300)", "serialization failure (40001)", "deadlock (40P01)", "query canceled (57014)" | ported | as above: `code("…")` with the same expected class |
| … "a checkpoint row that does not decode", "a checkpoint row whose id and payload disagree" | ported | as above: `kinds(&[MalformedCheckpoint])` → Unrecoverable. The error values and their text are left out by a row in MAPPING.md (`malformedCheckpointError`… slice E4). |
| … "a bad pooled connection", "a connection cut mid-reply", "a reset connection", "a deadline", "an error with no code" | ported | as above |
| … "an unrecoverable code wrapped twice", "an unrecoverable code inside a join" | ported (class); chain-walking not applicable | Both are `code("42P01")` → Unrecoverable here, and the golden table holds the real Go wrapped and joined errors. A row in MAPPING.md (the `ErrorFacts` row) defers the rule that the first PostgreSQL error in a real chain decides to the driver slice, and names these two cases. |
| `TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount` (15 codes) | ported | `error_class::tests::given_each_sqlstate_then_only_the_connection_refusals_count`. It has the same 15 codes and the same booleans, compared exactly as `Ok(wanted)`. All 15 are also golden rows that `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos` checks. |
| `TestReaderStep_IsFillForAGapFillAndReadOtherwise` (2 cases) | not applicable | MAPPING.md row "`readerStep`, `problemOf`, `refusedSource`" defers it to slice E6 and names the test. |
| `TestQueryBuilder_SingleFilter` | not applicable | Needs a database. The MAPPING.md row "the rest of `query_builder.go`" names it for slice E3. The SQL for a one-aggregate-ID filter is in the golden table. |
| `TestQueryBuilder_MultipleAggregateIDs` | not applicable | Needs a database. Same MAPPING.md row, slice E3. The SQL for a two-aggregate-ID filter is in the golden table. |
| `TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr` | not applicable | Tests `FromLatestSchemaType` boundaries, which are not ported. The same MAPPING.md row names it ("ported with start positions"). |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | not applicable | Tests `FromTime`, which is not ported. The same MAPPING.md row names it. |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents` | not applicable | Needs a database. The MAPPING.md row "`matchesQuery` and the rest of `query_match.go`" names it (slice E3). The SQL of all 15 contract cases is held to Go's by the golden list table, and `given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go` checks that no case is missing. |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel` | not applicable | Needs a database and live streams. Same MAPPING.md row (slice E5). |
| `TestQueryMatch_GivenEveryKindOfRow_…`, `TestQueryMatch_GivenTheFixture_…`, `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_…` | not applicable | The same MAPPING.md row covers them as "the three `TestQueryMatch_*` tests" (slice E5): the Go predicate on buffered rows, ranges and boundaries. |

Missing: none. Weakened: none.

## Rust tests beyond the Go tests

Each of these tests asserts behaviour that the Go source or the generated Go table supports:

- `given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos` and `given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos` compare whole text and parameters with Go's output.
- `given_each_error_when_classed_then_the_three_answers_are_gos` and `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos` compare with Go's answers, panics included.
- `given_query_args_…` matches `queryArgs.add`.
- The hand-written cases match golden rows or follow from the Go source:
  - `given_two_filters_…` is the golden row "filter contract: either of two filters".
  - `given_no_filters_…` matches the rows "an empty list that is not nil" and "one filter: no field set".
  - `given_the_wildcard_among_owners_…` follows from `containsString(filter.Owners, "*")`.
  - The deadline, network and near-code tests follow from the order in `isUnreachable` and from the whole-code map lookups.
- The three coverage tests (`given_the_golden_errors_then_…`) assert only facts about the table itself.

One point to note: `server_not_accepting_connections` and `is_unreachable` return `Err(SqlStateTooShort)` where Go panics, which is a SQLSTATE shorter than two bytes. Go gives no answer there, so this is a Rust form for a Go panic rather than a Go behaviour. The generator records exactly where the panics happen (`panics` and `unreachable_panics`), and the Rust tests require `Err` at those rows and only there. MAPPING.md records the choice and reports it as a Go finding, with status "proposed". The tests do not settle an answer that Go does not give. Whether to approve that public-surface row is for the founder, not for this review.
