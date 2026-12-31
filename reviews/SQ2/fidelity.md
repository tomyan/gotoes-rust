Commit: 8b9b838a301291ce24d3838a50fd41011c660626
Verdict: pass

Confirm review of the SQ2 fidelity findings. The first round, at 7bad5a9, failed. I read the fixes in `git diff 7bad5a9 8b9b838` against Go at `/home/user/gotoes` (8fb72a1): `postgresstore/query_builder_test.go`, `query_builder_latest_schema_test.go` and `query_builder_time_test.go`. In a scratch worktree, since removed, with a separate target directory, I ran `cargo test -p gotoes-sqlite --lib -- reads_tests select_tests`: 33 passed, 0 failed.

## Go tests and their status

| Go test | Status | Rust test |
|---|---|---|
| `TestQueryBuilder_SingleFilter` | ported | `reads_tests::given_a_filter_of_one_aggregate_id_then_only_its_event_is_read`. Go's inputs: aggregates `a`, `b`, `c`, filter `[a]`. It asserts that exactly the event of `a` is returned, with nothing after it. |
| `TestQueryBuilder_MultipleAggregateIDs` | ported | `reads_tests::given_a_filter_of_two_aggregate_ids_then_the_events_of_both_are_read`. Go's inputs: `id1`..`id4`, filter `[id1, id3]`. It asserts that exactly those two events are returned, in sequence order. Go checks only set membership plus a count of two, so this assertion is stricter than Go's. |
| `TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters` | ported | `select_tests::given_a_boundary_and_two_filters_then_the_tail_of_each_starts_after_it`. Both filter statements carry `seq > ?3` with the bound, and each filter's parameters follow in order. Here each filter is its own statement, where Go ORs the filters in one statement. Behaviour is also covered by kit `latest_schema::filter_list::later_boundary` and shared `latest_schema_tests::given_two_filters_then_an_event_below_the_later_ones_boundary_is_not_returned`. |
| `TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected` | ported | `select_tests::given_a_boundary_and_no_filters_then_the_tail_is_every_row_after_it`. There is one statement whose only condition besides the expiry check is `seq > ?3`, and its only parameter besides the expiry time is the bound. Go's `seq >= b` is the same as this store's `seq > b-1` (`query_rules::Boundaries::start_after`). |
| `TestBuildQuery_GivenNoBoundaryWhenBuildingTheQueryThenOnlyTheFiltersSelect` | ported | Kit `latest_schema::no_boundary` and `other_owner_no_boundary` check the behaviour. `select_tests::given_two_filters_then_a_statement_for_each` checks the SQL: no `seq` condition when there is no lower bound. Unchanged since the first round. |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | ported | `select_tests::given_every_bound_then_each_condition_in_order_with_its_parameters`, plus `reads_tests::given_a_time_start_then_events_created_at_that_instant_in_any_offset_are_read` and the new `given_a_clock_west_of_utc_then_a_time_start_compares_instants`. |

## First-round findings

1. **Closed.** `TestQueryBuilder_SingleFilter` is ported as a store read with Go's inputs.
2. **Closed.** `TestQueryBuilder_MultipleAggregateIDs` is ported as a store read with Go's inputs.
3. **Closed.**
   - The two boundary-statement tests now cite gotoes-postgres's boundary-query test and Go's `query_builder_latest_schema.go`. They no longer cite the tail-query tests.
   - The new tail tests check that every statement carries the lower bound. The first-round mutation (no bound on the second filter's statement, or on the no-filter statement) would now fail a SQL-text test.

## Remaining note (does not affect the verdict)

`select_tests.rs` lines 98 and 140 still say "Go: TestQueryBuilder_SingleFilter" and "Go: TestQueryBuilder_MultipleAggregateIDs" on the SQL-text tests. Each Go test is now ported by a store read in `reads_tests.rs`, so these comments only point to a related check. Changing them to "see also" would make the record exact.

## Rust tests with no Go basis

The tests added in this round follow `gotoes::query_rules` and the store contract and contradict no Go behaviour:
- the boundary read with `to_seq`;
- the boundary read with an owner filter;
- a limit counted after a filter;
- a limit counted from a `Time` start;
- a clock west of UTC;
- the row check for an expiry stored without an erasure;
- the 12-parameter cap.

The first round's assessment of the plan and prepare-once tests still holds: requirements 1 and 2 of the slice support them.
