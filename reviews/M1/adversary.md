Commit: 4ebe992fee8211424c26768f18d5f6899ce165d5
Verdict: pass

# Test adversary, slice M1, round 2 (the last), confirm pass

Reviewed 4ebe992. This pass is not a new search. From 7c0c599 to 4ebe992,
`crates/` changes in two files:

- `store.rs`: `with_marker_source` now builds
  `Self { markers, ..Self::default() }`. Every store therefore starts from
  `Default`'s body, and `Default` calls no other constructor.
- `append/tests.rs`: one new test,
  `given_two_default_stores_then_each_holds_its_own_events_and_resolves_references`.

The pass re-runs attempts 1 to 17 and checks the changed lines. Each attempt
was applied alone in a scratch worktree and tested with
`cargo nextest run -p gotoes-memorystore` (123 tests). The baseline passes.

Every attempt is refused, and the changed lines open no wrong implementation
the tests accept. No class (a) or (b) variant passes, and no class (c)
variant passed in any round, so the verdict is `pass`.

## Changed lines

| Attempt | Result |
|---|---|
| `with_marker_source` ignores its argument (`let _ = markers; Self::default()`) | Refused by `append::seq_ref_tests::given_a_marker_source_that_repeats_when_two_events_of_a_batch_each_carry_a_reference_then_the_second_is_refused` and `append::seq_ref_tests::given_a_marker_whose_digits_are_in_another_field_when_appended_then_it_is_refused_and_nothing_is_stored` |
| `new` returns `Self::default()` | Equivalent: `Default` builds the store `new` builds, with `random_seq_ref_marker`. |

## Attempts 1 to 17, re-run

| Attempt | Class | Refused by |
|---|---|---|
| 1. AfterSeq ignores the filters | (a) | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| 2. Time and Interval starts ignore the filters | (a) | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned`, `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| 3. LatestN cuts before filtering | (a) | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| 4. One latest-schema boundary for every filter | (a) | `query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned` |
| 5. Stored repeat compared as written | (a) | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` |
| 6. Live query from now returns an empty read | (a) | `query::tests::given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` |
| 7. Expiry `<=` changed to `<` | (b) | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |
| 8. Erasure: aggregate ID matched by prefix | (a) | `erasure::aggregate_tests::given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept` |
| 9. Erasure: owner, namespace or aggregate type matched by prefix (each alone) | (a) | same test |
| 10. Erasure: aggregate ID matched without regard to case | (b) | same test |
| 11. Latest-schema boundary: schema type matched by prefix | (a) | `query::latest_schema_tests::given_later_events_whose_schema_types_extend_or_differ_in_case_from_the_boundarys_then_neither_is_a_boundary` |
| 12. Latest-schema boundary: schema type matched without regard to case | (b) | same test |
| 13. `BatchContext` given `UNIX_EPOCH` in place of the batch time | (a) | `append::tests::given_events_without_ids_when_appended_then_each_ids_time_is_the_appends` |
| 14. A `BatchContext` made for each event | (b) | `append::seq_ref_tests::given_a_marker_source_that_repeats_when_two_events_of_a_batch_each_carry_a_reference_then_the_second_is_refused` |
| 15. `Default` with a marker source that fails | (a) | `append::tests::given_two_default_stores_then_each_holds_its_own_events_and_resolves_references` |
| 16. `Default` with a constant marker source | (a) | same test |
| 17. `Default` hands out one shared state | (a) | same test, and `append::batch_tests::given_one_event_when_appended_alone_or_as_a_batch_then_the_stored_events_are_the_same`, `erasure::aggregate_tests::given_a_scope_with_an_empty_part_when_erased_then_it_is_refused_naming_it_and_nothing_goes` |

The diffs of the attempts are in the earlier reports: attempts 1 to 7 in
round 1 (cc6738f), 8 to 12 in round 2 (9f51a75), 13 and 14 in the report on
the merge (352e30c), and 15 to 17 in the report on 7c0c599 (4ebe992).

## Class (c) variants that passed

None, in any round.

## Equivalent attempts (passed, not wrong)

None of these is a wrong implementation, because each behaves the same for
every input that can reach it:

- the `_` arm of the delivery refusal, and the `_` arm of `select`, which
  cannot be reached;
- `add_event` taking `.last()` of its one-element result;
- `next_seq` with `wrapping_add`, where the wrapped value is negative and
  `Seq::try_from` refuses it;
- a second `now_utc()` reading for the batch context's time;
- `{:?}` on an `i64` in an error message;
- `new` returning `Self::default()`.
