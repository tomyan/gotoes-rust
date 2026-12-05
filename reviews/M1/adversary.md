Commit: 352e30c04e0d21066bae8c9ab7d5f6067c89e23b
Verdict: pass

# Test adversary, slice M1, round 2 (the last), confirm pass

Reviewed 352e30c. This pass is not a new search. From ae93b3a to 352e30c,
`crates/` changes only in test files (`append/tests.rs`,
`append/seq_ref_tests.rs`); the library code is the same. The pass re-runs
every survivor of rounds 1 and 2 and of the confirm pass on the merge
(attempts 1 to 14). Each was applied alone in a scratch worktree and tested
with `cargo nextest run -p gotoes-memorystore` (122 tests). The baseline
passes.

Every attempt is now refused. No class (a) or (b) variant passes, and no
class (c) variant passed in any round, so the verdict is `pass`.

## Attempts 1 to 14, re-run

| Attempt | Class | Refused by |
|---|---|---|
| 1. AfterSeq ignores the filters | (a) | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| 2. Time and Interval starts ignore the filters | (a) | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned`, `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| 3. LatestN cuts before filtering | (a) | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| 4. One latest-schema boundary for every filter | (a) | `query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned` |
| 5. Stored repeat compared as written, not as patched | (a) | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` |
| 6. Live query from now returns an empty read | (a) | `query::tests::given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` |
| 7. Expiry `<=` changed to `<` | (b) | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |
| 8. Erasure: aggregate ID matched by prefix | (a) | `erasure::aggregate_tests::given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept` |
| 9. Erasure: owner, namespace or aggregate type matched by prefix (each alone) | (a) | same test |
| 10. Erasure: aggregate ID matched without regard to case | (b) | same test |
| 11. Latest-schema boundary: schema type matched by prefix | (a) | `query::latest_schema_tests::given_later_events_whose_schema_types_extend_or_differ_in_case_from_the_boundarys_then_neither_is_a_boundary` |
| 12. Latest-schema boundary: schema type matched without regard to case | (b) | same test |
| 13. `BatchContext` given `OffsetDateTime::UNIX_EPOCH` in place of the batch time | (a) | `append::tests::given_events_without_ids_when_appended_then_each_ids_time_is_the_appends` |
| 14. A `BatchContext` made for each event | (b) | `append::seq_ref_tests::given_a_marker_source_that_repeats_when_two_events_of_a_batch_each_carry_a_reference_then_the_second_is_refused` |

The diffs of attempts 1 to 7 are in the round-1 report (committed at
cc6738f), those of 8 to 12 in the round-2 report (committed in 9f51a75), and
those of 13 and 14 in the report on the merge (committed in 352e30c).

## Class (c) variants that passed

None, in any round.

## Equivalent attempts (passed, not wrong)

These were found in earlier rounds. None is a wrong implementation, because
each behaves the same for every input that can reach it:

- the `_` arm of the delivery refusal, and the `_` arm of `select`, which
  cannot be reached;
- `add_event` taking `.last()` of its one-element result;
- `next_seq` with `wrapping_add`, where the wrapped value is negative and
  `Seq::try_from` refuses it;
- a second `now_utc()` reading for the batch context's time;
- `{:?}` on an `i64` in an error message.
