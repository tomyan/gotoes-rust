Commit: 9f51a75982ba8f07deee78a7fb599e6934914c16
Verdict: pass

# Test adversary, slice M1, round 2 (the last), confirm pass

Reviewed 9f51a75. The round-2 search was made at f365067. From f365067 to
9f51a75, `crates/` changes only in test files
(`erasure/aggregate_tests.rs`, `query/latest_schema_tests.rs`,
`query/tests.rs`); the library code is the same. This pass is not a new
search. It re-runs every survivor of rounds 1 and 2 against 9f51a75, each
applied alone in a scratch worktree and tested with
`cargo nextest run -p gotoes-memorystore` (120 tests). The baseline passes.

Every survivor is now refused, so no class (a) or (b) variant passes, and no
class (c) variant passed in either round. The verdict is `pass`.

## Round-2 survivors (search at f365067)

| Attempt | Class | Diff | Now refused by |
|---|---|---|---|
| 8. Erasure matches the aggregate ID by prefix | (a) | `metadata.aggregate_id == scope.aggregate_id` changed to `metadata.aggregate_id.starts_with(scope.aggregate_id)` | `erasure::aggregate_tests::given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept` |
| 9. Erasure matches every scope part by prefix (all four together, and owner, namespace and aggregate type each alone) | (a) | `==` changed to `starts_with` on the part or parts | same test |
| 10. Erasure matches the aggregate ID without regard to case | (b) | `==` changed to `eq_ignore_ascii_case` | same test |
| 11. Latest-schema boundary matches the schema type by prefix | (a) | `event.metadata.schema_type == schema_type` changed to `event.metadata.schema_type.starts_with(schema_type)` | `query::latest_schema_tests::given_later_events_whose_schema_types_extend_or_differ_in_case_from_the_boundarys_then_neither_is_a_boundary` |
| 12. Latest-schema boundary matches the schema type without regard to case | (b) | `==` changed to `eq_ignore_ascii_case` | same test |

## Round-1 survivors (search at a599552)

| Attempt | Class | Now refused by |
|---|---|---|
| 1. AfterSeq ignores the filters | (a) | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| 2. Time and Interval starts ignore the filters | (a) | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned`, `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| 3. LatestN cuts before filtering | (a) | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| 4. One latest-schema boundary for every filter | (a) | `query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned` |
| 5. Stored repeat compared as written, not as patched | (a) | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` |
| 6. Live query from now returns an empty read | (a) | `query::tests::given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` |
| 7. Expiry `<=` changed to `<` | (b) | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |

The diffs of attempts 1 to 7 are in the round-1 report (committed at
cc6738f), and those of attempts 8 to 12 in the round-2 report (committed in
9f51a75).

## Class (c) variants that passed

None, in either round.

## Equivalent attempts (passed, not wrong)

These were found in rounds 1 and 2. None is a wrong implementation, because
each behaves the same for every input that can reach it:

- the `_` arm of the delivery refusal, and the `_` arm of `select`, which
  cannot be reached;
- `add_event` taking `.last()` of its one-element result;
- `next_seq` with `wrapping_add`, where the wrapped value is negative and
  `Seq::try_from` refuses it, giving `SequencesExhausted` as before;
- one clock reading per event, which only seeds ULIDs;
- `{:?}` on an `i64` in an error message.
