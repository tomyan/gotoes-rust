Commit: d852cf72ee2352ceb2bf780601673d65209c48d7
Verdict: pass

Sixth confirm review of the SQ2 fidelity findings, at d852cf7. The earlier passes follow, newest first.

## Confirm at d852cf7

Since my pass at 6cb6949, the only change outside `reviews/` is commit d852cf7 (`git diff 6cb6949 d852cf7 -- . ':!reviews'`). It changes the module doc comment of `crates/gotoes-sqlite/src/erasure.rs` (5 lines added, 3 removed). The comment now says that the margin and `erasable_before` are copies of `gotoes::expired_erasure`. No code and no test changed, so I did not rebuild: the test results from 6cb6949 still apply.

The Go-test table below still holds. Findings: none.

## Earlier pass at 6cb6949 (verdict pass)


## Confirm at 6cb6949

`git diff 85c21d6 6cb6949 -- crates/gotoes-sqlite` is empty. T24 changed some shared files that gotoes-sqlite compiles or runs. None of the tests that the Go-test table cites changed:
- `crates/gotoes-memorystore/src/query/` (`tests.rs`, `latest_schema_tests.rs`, `start_tests.rs`, `at_least_tests.rs`): unchanged.
- `crates/gotoes-testkit/src/contract/latest_schema.rs` (`no_boundary`, `other_owner_no_boundary`) and `latest_schema/filter_list.rs` (`later_boundary`): unchanged.
- `golden/filter_contract.json`: unchanged.
- The shared test files that did change make no difference to the table:
  - `lifecycle/tests.rs` only takes `EXPIRED_ERASURE_INTERVAL` from its new home in `gotoes::expired_erasure`.
  - `live/reported_start_tests.rs` changes one doc-comment line.
  - The kit's `limit.rs` moves its `count` helper into `support`.
  - `latest_schema/delivery.rs` makes a helper `pub(super)`.
  - The rest of the kit changes add cases or restructure them. They do not touch the cases in the table.

On the merged tree, in a scratch worktree (now removed) with a separate target directory, I ran `cargo test -p gotoes-sqlite`. Every test binary passed: lib 254, contracts 10, and the rest 2, 2 and 6, with 0 failed. I also ran the cited tests by name, and all 14 passed:
- `reads_tests::given_a_filter_of_*` (the ports of `TestQueryBuilder_SingleFilter` and `TestQueryBuilder_MultipleAggregateIDs`);
- `select_tests::given_a_boundary*` (the tail-query and boundary tests);
- `query::tests::given_the_filter_contract_*`;
- `query::latest_schema_tests`.

I did not run `scripts/check`.

The Go-test table below still holds on the merged tree. Findings: none.

## Earlier pass at 85c21d6 (verdict pass)


## Confirm at 85c21d6

Since my pass at f0f23ea, the only change outside `reviews/` is commit 85c21d6 (`git diff f0f23ea 85c21d6 -- . ':!reviews'`). It adds two tests to `crates/gotoes-sqlite/src/storage_tests.rs`. No library code and no earlier test changed, so the Go-test table below still holds unchanged.

The two tests are `given_two_filters_and_the_oldest_row_unreadable_when_one_event_is_read_then_storage` and `given_two_filters_and_the_newest_row_unreadable_when_the_latest_is_read_then_storage`. Each sets up two filters, one per delivery. Then:
- the first spoils sequence 1 and reads with a limit of 1;
- the second spoils sequence 2 and reads with `LatestN(1)`.

Both expect `Error::Storage`. They check the store's own handling of a failed row in the merge, and assert the specific error kind, not just any error. No Go test covers this, and none is needed: it concerns this store's storage format. It is consistent with the store contract, under which a failed read is an error.

I ran `cargo test -p gotoes-sqlite` at 85c21d6 in a scratch worktree, now removed, with a separate target directory. Every test binary passed (lib: 254 passed, 0 failed). I did not run `scripts/check`.

Findings: none.

## Earlier pass at f0f23ea (verdict pass)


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
