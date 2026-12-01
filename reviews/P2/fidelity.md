Commit: 989e468736c5ceee61173aee29c4254c217c2849
Verdict: pass

# Fidelity review, slice P2 (on main)

- Reviewed: `989e468736c5ceee61173aee29c4254c217c2849`. The next commit on the branch, `3401fcd`, changes only `reviews/P2/*`.
- Base: `edab7bfbfb5fd6131edee032765e23acb60ad4c3` (P3's reviewed head).
- Previous fidelity reviews: `d880b751e64490fd40aa42a7807c0ed51080ac28`, pass, and `66b2c3d5ab336e6b730d7107eba673e5021a7801`, pass.
- Go reference: `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`golden/SOURCE`).
  - Source: `postgresstore/query_builder.go`, `reader_error_class.go`, and `endpoint_reachability.go` (`isUnreachable`, `serverNotAcceptingConnections`).
  - Tests: `query_builder_test.go`, `query_builder_latest_schema_test.go`, `query_builder_time_test.go`, `reader_error_class_test.go`, `endpoint_reachability_internal_test.go`. I also checked `filter_contract_test.go` and `query_match_test.go`, which run the filter SQL against a database. At 9bdd029, `git grep` finds no other Go test that calls these functions directly.

## What changed since 66b2c3d

Outside `reviews/`, `git diff 66b2c3d 989e468` changes only two files:
- `PLAN.md`: one line, which names the parts of phase E that P2 takes.
- `crates/gotoes-postgres/src/filter_sql/tests.rs`: the doc comment of `generated_value`, which now says what the generator draws. The function's code is unchanged.

`git diff --quiet` confirms that `golden/`, `error_class.rs`, `filter_sql.rs`, `error_class/tests.rs` and `MAPPING.md` are the same as at 66b2c3d. The golden table's sha256 is still `fab92244…fc757`, so the byte-for-byte regeneration from Go 9bdd029 recorded below holds at this commit. No assertion was added, removed or loosened.

At 989e468, `cargo test -p gotoes-postgres --offline` (timeout 500 s) passes: 40 passed, 0 failed.

## What changed between d880b75 and 66b2c3d

`git diff d880b75 66b2c3d` touches these files:
- `PLAN.md`: one line.
- `error_class/tests.rs`: comments, table counts, and the list of codes for which Go panics.
- `filter_sql/tests.rs`: one comment and one new property test.
- The generator.
- The golden table.

No library code changed: `error_class.rs`, `filter_sql.rs`, `lib.rs` and `MAPPING.md` are the same as at d880b75. The hand-ported Go cases (`CLASSIFY_CASES` and the 15 codes of `given_each_sqlstate_…`) are unchanged.

## Golden table regeneration

I made a clean detached worktree of `/home/user/gotoes` at 9bdd029, with no local changes, and copied in the generator from 66b2c3d as `postgresstore/zz_gen_test.go`. Then I ran the header's command with go1.24.7 and a timeout:
`env -u DATABASE_URL POSTGRES_QUERY_GOLDEN=<scratch> go test ./postgresstore -run 'TestZZWritePostgresQueryGolden' -count=1 -timeout 60s`
It passed. Its output is byte for byte the same as `golden/postgres_query.json` at 66b2c3d: `cmp` reports no difference, and both files have sha256 `fab92244…fc757`. I removed the worktree afterwards.

The new table keeps every row of the d880b75 table. I compared each row as JSON with sorted keys, and none of the old rows is missing:

| Section | Rows at d880b75 | Rows at 66b2c3d |
|---|---|---|
| filter_conditions | 396 | 396 |
| filter_lists | 490 | 490 |
| errors | 957 | 1810 |
| codes | 142 | 997 |

The codes for which Go panics are `8`, `0`, `P`, `a`, `5` and the empty text, as the Rust test asserts. 30 error rows have `unreachable_panics`, the same number as before.

The generator change only adds inputs. `zzCodeTexts` keeps every code of `zzCodes` and adds:
- each code with a space, a tab or a newline before it or after it;
- every text of one or two characters over 0, 8, P, a and é.

`"5"` and `""` are still appended. The answers still come from Go's own functions, with panics recovered and recorded.

## The property test

`filter_sql::tests::given_generated_filters_then_the_parameters_are_the_field_values_unchanged_in_gos_order` builds 3000 filters from a fixed seed. For each one, it compares `filter_conditions` with an oracle, `gos_fields` and `gos_conditions`, that states Go's rule from `filterConditions` and `placeholders`:

- **Owners:** a condition when the list is non-empty and no owner is exactly `*`.
- **Namespace:** a condition when it is not empty.
- **Aggregate type:** a condition whenever it is set (`!= nil` in Go), even when it is empty.
- **Aggregate IDs:** a condition when the list is non-empty.
- **Schema types:** a condition only when included and the list is non-empty.
- **Placeholders:** numbered on from the earlier parameters, with each value passed unchanged.
- **Text:** `column IN ($n, …)` for a list field and `column = $n` for a single field, in Go's order.

That is exactly Go's rule. The oracle does not trim, normalise or compare case, so the test asserts nothing that Go does not do. It is extra checking and replaces no ported case. It passes.

## Rust tests run

`cargo test -p gotoes-postgres --offline` (timeout 500 s) at 66b2c3d: 40 passed, 0 failed. All 19 tests in `error_class` and `filter_sql` pass, including the golden tests with the new counts (1810 errors, 997 codes).

## Go tests and their status

| Go test / case | Status | Rust test or reason |
|---|---|---|
| `TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures` (19 cases) | ported | `error_class::tests::classify_reader_error_sorts_unrecoverable_from_recoverable_failures`. It has all 19 rows by name with the same expected class, unchanged since d880b75. The golden error table also holds the same Go errors, and `given_each_error_when_classed_then_the_three_answers_are_gos` checks them. The golden kinds and SQLSTATE of each case match the hand-written `ErrorFacts`. |
| … "read-only transaction (25006)", "insufficient privilege (42501)", "undefined table (42P01)", "lock not available (55P03)", "admin shutdown (57P01)", "connection failure (08006)", "too many connections (53300)", "serialization failure (40001)", "deadlock (40P01)", "query canceled (57014)" | ported | as above |
| … "a checkpoint row that does not decode", "a checkpoint row whose id and payload disagree" | ported | `kinds(&[MalformedCheckpoint])` gives Unrecoverable. The error values and their text are out of scope under the MAPPING.md row `malformedCheckpointError` (slice E4). |
| … "a bad pooled connection", "a connection cut mid-reply", "a reset connection", "a deadline", "an error with no code" | ported | as above |
| … "an unrecoverable code wrapped twice", "an unrecoverable code inside a join" | ported for the class; walking the chain is not applicable | Here both are `code("42P01")`, which gives Unrecoverable. The golden table holds the real Go chains. The `ErrorFacts` row of MAPPING.md names both cases and defers the chain rule to the driver slice. |
| `TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount` (15 codes) | ported | `error_class::tests::given_each_sqlstate_then_only_the_connection_refusals_count`. It has the same 15 codes and the same answers, compared as `Ok(wanted)`. The golden code table also holds all 15. |
| `TestReaderStep_IsFillForAGapFillAndReadOtherwise` (2 cases) | not applicable | The MAPPING.md row "`readerStep`, `problemOf`, `refusedSource`" names it (slice E6). |
| `TestQueryBuilder_SingleFilter` | not applicable | It needs a database. The MAPPING.md row "the rest of `query_builder.go`" names it (slice E3). |
| `TestQueryBuilder_MultipleAggregateIDs` | not applicable | It needs a database. The same row names it (slice E3). |
| `TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr` | not applicable | It tests `FromLatestSchemaType` boundaries, which are not ported. The same row names it. |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | not applicable | It tests `FromTime`, which is not ported. The same row names it. |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents` | not applicable | It needs a database. The MAPPING.md row "`matchesQuery` and the rest of `query_match.go`" names it (slice E3). The SQL of all 15 contract cases is in the golden table, and `given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go` checks this. |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel` | not applicable | It needs a database and live streams. The same row names it (slice E5). |
| `TestQueryMatch_GivenEveryKindOfRow_…`, `TestQueryMatch_GivenTheFixture_…`, `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_…` | not applicable | The same row covers them as "the three `TestQueryMatch_*` tests" (slice E5). |

Missing: none. Weakened: none. Since d880b75, no assertion was removed or loosened: the only changes to existing tests are higher counts and a longer list of codes for which Go panics, and both are taken from Go's output.

## Rust tests beyond the Go tests

Every other Rust test asserts behaviour that the Go source or the generated Go table supports:
- the golden table tests;
- the property test above, which states only Go's rule;
- the hand-written cases, each of which matches a golden row or follows directly from the Go source.

One point to note, unchanged since d880b75: where Go panics on a SQLSTATE shorter than two bytes, Rust returns `Err(SqlStateTooShort)`. This is the Rust form of a Go panic, not an answer Go gives. The tests require it exactly at the rows where the generator recorded a Go panic, and nowhere else. MAPPING.md records the choice ("proposed") and reports it as a Go finding. Approving it is for the founder.
