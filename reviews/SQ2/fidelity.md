Commit: f0f23ea75816b5489fac8d98c8b47dd2e4e989f8
Verdict: pass

Third confirm review of the SQ2 fidelity findings, at f0f23ea. The history of the earlier passes is below.

## Confirm at f0f23ea

The only code change since my pass at f3e1543 is the `refactor:` commit f0f23ea (`git diff c4bf89e f0f23ea`, `crates/gotoes-sqlite/src/sql/merge.rs`). It changes no test, so the Go-test table below still holds unchanged.

`Merged::first` is rewritten from a loop to `min_by_key` over `Order::rank`. I compared the old and new forms:
- **Order:** in the old form `Order::before(a, b)` is `a < b` (`Oldest`) or `a > b` (`Newest`). The new `rank` is `seq` or `-seq`, which gives the same order. A sequence is at least 1, so no rank overflows.
- **Ties on one sequence:** the old form replaced the held statement only on a strict `before`, so the first statement listed won. `Iterator::min_by_key` also returns the first of equal minima.
- **Failed rows:** the old form returned the first failed statement in list order straight away. The new form ranks every failed row `i64::MIN`, below every sequence, so the first failed statement in list order still wins. The only difference is that the new form peeks every statement first, so later statements may read ahead by one row. `Peekable` keeps that row and yields it in its proper turn, so no read returns anything different.

I ran `cargo test -p gotoes-sqlite` at f0f23ea in a scratch worktree, now removed, with a separate target directory. Every test binary passed (lib: 252 passed, 0 failed). I did not run `scripts/check`.

Findings: none.

## Earlier pass at f3e1543 (verdict pass)


This is the second confirm review of the SQ2 fidelity findings. The first round was at 7bad5a9 and failed; the first confirm was at 8b9b838 and passed. I read the code changed since 8b9b838 in `git diff 8b9b838 f3e1543 -- . ':!reviews'`. It touches only test files: `reads_tests.rs`, `sql/row_tests.rs` and `sql/select_tests.rs`. The Go reference is `/home/user/gotoes` at 8fb72a1. In a scratch worktree, now removed, with a separate target directory, I ran `cargo test -p gotoes-sqlite --lib -- reads_tests select_tests row_tests`: 39 passed, 0 failed. I did not run the rest of the suite or `scripts/check`.

## Go tests and their status

| Go test | Status | Rust test |
|---|---|---|
| `TestQueryBuilder_SingleFilter` | ported | `reads_tests::given_a_filter_of_one_aggregate_id_then_only_its_event_is_read`. Go's inputs: aggregates `a`, `b`, `c`, filtered on `a`. Unchanged since 8b9b838. |
| `TestQueryBuilder_MultipleAggregateIDs` | ported | `reads_tests::given_a_filter_of_two_aggregate_ids_then_the_events_of_both_are_read`. Go's inputs: `id1` to `id4`, filtered on `[id1, id3]`. Unchanged. |
| `TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters` | ported | `select_tests::given_a_boundary_and_two_filters_then_the_tail_of_each_starts_after_it`. Unchanged. The behaviour is also covered by the kit's `latest_schema::filter_list::later_boundary`. |
| `TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected` | ported | `select_tests::given_a_boundary_and_no_filters_then_the_tail_is_every_row_after_it`. Unchanged. |
| `TestBuildQuery_GivenNoBoundaryWhenBuildingTheQueryThenOnlyTheFiltersSelect` | ported | The kit's `latest_schema::no_boundary` and `other_owner_no_boundary`, and `select_tests::given_two_filters_then_a_statement_for_each`. Unchanged. |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | ported | `select_tests::given_every_bound_then_each_condition_in_order_with_its_parameters`, and the `reads_tests` time-start tests. Unchanged. |

## Changes since 8b9b838

1. **Comments.** The comments on `given_every_field_of_a_filter_...` and `given_many_aggregate_ids_...` now say "see also" and point to the store-read ports. This closes the note from the 8b9b838 review.
2. **Corrected Go citation.** The boundary-statement test now cites `postgresstore/latest_schema.go`, `latestOfSchemaTypeInBranch`. That function exists in Go 8fb72a1 (line 60) and finds one branch's boundary, so the citation is correct.
3. **New test.** `reads_tests::given_a_limit_and_each_filter_field_leaving_out_the_first_event_then_the_limit_counts_its_events` checks one case per field (owners, namespace, aggregate type, schema types). In each case a limit of 2 counts only the events the filter accepts. This follows `Filter::matches` and the limit rule of `gotoes::query_rules`, and contradicts no Go behaviour.
4. **Row tests.** The cases of `row_tests::given_a_row_the_store_did_not_write_then_its_read_is_storage` moved into a constant, `NOT_WRITTEN_BY_THE_STORE`. All 12 earlier cases are kept with the same expected detail, and two cases were added (an expiry stored without an erasure, with some expiry columns null). No case was removed or loosened. These checks are about this store's own storage format and have no Go counterpart.

## Findings

None. No ported test is missing or weakened. No new Rust test asserts behaviour without support from Go, the store contract or the slice requirements.
