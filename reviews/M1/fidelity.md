Commit: 7c0c599f9cb793c3e7ff72386df5b0e9538da52d
Verdict: pass

# Fidelity review, slice M1 (`crates/gotoes-memorystore`): commit 7c0c599

This confirms commit 7c0c599, read with `git diff 352e30c 7c0c599`. The
Go reference is `/home/user/gotoes` at d9c89c7.

Tests: `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-memorystore`
ran 122 tests and all passed. That is the same 122 `#[test]` functions as
at 352e30c.

Rust paths below are relative to `crates/gotoes-memorystore/src/`.

## What the commit changes

### The two interval tests (`query/start_tests.rs`)

**1. The ported test:**
`given_events_outside_and_inside_an_interval_when_read_then_only_the_window_is_returned`.
It ports Go's case in `RunStartPositionContract` (`runTimeStartContract`):
"Given events outside and inside an interval when queried FromInterval
then only the current window is returned".

Go's case:
1. append `outside`;
2. sleep `intervalCaseSleep` (150 ms);
3. append `inside`;
4. read with `FromInterval` = `intervalCaseWindow` (100 ms) and no
   filter;
5. require the read to return exactly `["inside"]`.

The Rust test now does the same with `INTERVAL_WAIT` (1.5 s) and
`INTERVAL_WINDOW` (1 s). The events, their order, the filters (none), the
start (`Start::Interval`) and the expected result (`["inside"]`, compared
exactly) are unchanged.

What Go's case asserts is that the window excludes an event older than
the interval and includes one inside it. The Rust test still asserts
exactly this:
- The wait is more than the window (1.5 s against 1 s), so `outside` is
  older than the window at any read, however fast. Go's wait is also
  more than its window (150 ms against 100 ms), and the comment on Go's
  constants gives this reason.
- `inside` is returned only if the read comes within the window of its
  append, as in Go.

The ratio of wait to window is unchanged (3:2). The only change is the
time scale, so the test still assumes the read comes within the window
of the last append. That assumption now holds on a loaded machine, with
1 s to spare instead of 50 ms. The test fails in the same cases as
before: if `outside` were returned, or `inside` missing, it fails. It is
not weakened.

The reason for the change is in the constants' comments and in
`TIDY.md` "2026-12-05, slice M1" item 10. The store reads its own clock,
a test-only clock in library code is not allowed, and slice A8's clock
will remove the wait.

**2. The test with no Go case:**
`given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned`.
It has the same change and still asserts exactly `["a-inside"]`.

The suite took about 2 s, under the 30 s limit in `CLAUDE.md`.

### `impl Default for MemoryStore` (`store.rs`)

`default()` now builds the store directly, with `state: Arc::default()`
and `markers: Arc::new(random_seq_ref_marker)`. This is the same value
that `new()` builds through `with_marker_source(Arc::new(random_seq_ref_marker))`.
Behaviour is unchanged, and
`append/tests.rs` `given_a_default_store_then_it_is_empty_and_appends_from_sequence_1`
still checks it.

### `TIDY.md`

Item 10 is added. It changes no `MAPPING.md` row: the "Store core
(slice M1)" section is unchanged.

## Earlier rounds

Every finding is still fixed:
- first round: W1, W2, M-a, M-b, M-c, Q1, Q2, fixed in f365067;
- second round: W3, fixed in 9f51a75;
- the merge ae93b3a and commit 352e30c were confirmed.

Nothing is missing or weakened. No Rust test asserts behaviour that Go
contradicts. The ULID-time assertion of 352e30c still rests on the
recorded difference in `MAPPING.md` (the `BatchContext` row, decision
46).

## Go tests and their status

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `store_test.go` `TestMemoryStore_BasicOperations` | ported (W2 fixed: reads with the namespace filter) | `append/tests.rs` `given_an_event_when_appended_then_it_takes_sequence_1_and_reads_back` |
| `store_test.go` `TestMemoryStore_Idempotency` | ported | `append/tests.rs` `given_an_event_with_an_id_when_appended_twice_then_the_second_reports_the_first_sequence` |
| `store_test.go` `TestMemoryStore_LiveStreaming` | not yet mapped (live) | MAPPING "not yet mapped" row |
| `batch_test.go` `TestAddEventBatch_GivenAnEmptyBatch_*` | ported | `append/batch_tests.rs` `given_an_empty_batch_when_appended_then_it_returns_no_sequences` |
| `batch_test.go` `TestAddEventBatch_GivenALaterValidationFailure_*` | ported | `..._given_a_later_event_that_is_refused_when_appended_then_nothing_is_stored_and_sequences_are_unchanged` |
| `batch_test.go` `TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_*` | ported | `given_an_id_repeated_with_another_payload_within_the_batch_...` (asserts the exact variant, stronger) |
| `batch_test.go` `TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_*` | ported | `given_an_id_already_stored_with_another_payload_when_a_batch_repeats_it_...` |
| `batch_test.go` `TestAddEventBatch_GivenAReferenceToAnEarlierEvent_*` | ported | `given_a_reference_to_an_earlier_event_when_appended_then_it_reads_back_as_that_events_sequence` (one payload type per batch: MAPPING `AddEventBatch` row) |
| `batch_test.go` `TestAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_*` | ported | `given_one_event_when_appended_alone_or_as_a_batch_then_the_stored_events_are_the_same` |
| `idempotency_conflict_test.go` `TestMemoryAppend_GivenAnIdenticalEventKeyAndContent_*` | ported | `append/idempotency_tests.rs` `given_an_identical_key_and_content_when_retried_...` (Go's returned sequence beside the error is in the error: MAPPING `AddEvent` row) |
| `idempotency_conflict_test.go` `TestMemoryAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_*` | ported | `given_an_identical_key_and_payload_with_another_origin_...` |
| `idempotency_conflict_test.go` `TestMemoryAppend_GivenAnIdenticalEventKeyWithDifferentContent_*`, case "different payload" | ported | `given_an_identical_key_with_another_payload_when_retried_...` (`require.Zero(retrySeq)`: no Rust form, sequence is in the error) |
| same, case "different schema type" | ported | `given_an_identical_key_with_another_schema_type_when_retried_...` |
| `idempotency_conflict_test.go` `TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_*` | ported | `given_a_batch_holding_a_conflicting_stored_key_...` |
| `get_by_seq_test.go` `TestGetEventBySeq_GivenAStoredEvent_*` | ported | `query/tests.rs` `given_a_stored_event_when_read_by_sequence_then_it_is_returned` |
| `get_by_seq_test.go` `TestGetEventBySeq_GivenAMissingSequence_*` | ported | `given_a_missing_sequence_when_read_then_it_is_not_found` |
| `get_by_seq_test.go` `TestGetEventBySeq_GivenAnExpiredEvent_*` | ported | `given_an_expired_event_when_read_by_sequence_then_it_is_not_found` |
| `erase_aggregate_test.go` `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate` | ported | `erasure/aggregate_tests.rs` `given_an_aggregate_and_neighbours_differing_by_one_part_...` |
| `erase_aggregate_test.go` `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` (4 cases) | ported | `given_a_scope_with_an_empty_part_when_erased_...` (all 4 cases, plus 3; Go's `count == 0` beside the error has no Rust form, `Result`) |
| `erase_aggregate_test.go` `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | ported | `given_an_erased_event_when_its_id_is_appended_again_...` |
| `erase_aggregate_test.go` `TestEraseAggregateEventsReturnsZeroWhenNothingMatches` | ported | `given_no_event_of_the_aggregate_when_erased_then_none_are_removed` |
| `erase_aggregate_test.go` `var _ gotoes.EraserStore` | not yet mapped | store traits, slice A8 (MAPPING `EraseAggregateEvents` row) |
| `erase_expired_test.go` `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_*` | ported | `erasure/expired_tests.rs` `given_events_expired_before_and_within_the_margin_and_unexpired_...` and `erasure/tests.rs` (margin rule) |
| `erase_expired_test.go` `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | ported | `erasure/expired_tests.rs` `given_a_removed_event_then_its_id_can_be_appended_again` |
| `erase_expired_test.go` `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_*` | not yet mapped (live) | MAPPING "not yet mapped" row |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenASequenceTheStoreHolds_*` | ported | `query/at_least_tests.rs` `given_a_sequence_the_store_holds_...` |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenANegativeValue_*` | not applicable | MAPPING row: `Seq` cannot be negative |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenASequenceAboveEveryCommittedOne_*` | ported | `given_a_sequence_above_every_assigned_one_then_the_read_is_refused_naming_both` |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenToSequenceAtTheTipAndAnAtLeastSequenceAboveIt_*` | ported | `given_an_upper_bound_at_the_highest_and_at_least_above_it_...` |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenALiveQuery_*` | not applicable | MAPPING row: `at_least` is a field of `Delivery::Historical` |
| `at_least_sequence_test.go` `TestAtLeastSequence_GivenTheTipsEventErased_*` | ported | `given_the_highest_event_erased_when_a_read_asks_for_its_sequence_...` |
| `from_primary_test.go` `TestFromPrimary_GivenAHistoricalQuery_ThenItReadsAsWithout` | ported | `query/tests.rs` `given_a_read_from_the_primary_then_it_reads_as_without` |
| `from_primary_test.go` `TestFromPrimary_GivenALiveQuery_*` | not applicable | MAPPING row: `from_primary` is a field of `Delivery::Historical` |
| `store_extended_test.go` `TestStore_WaitForSequence` | not yet mapped | MAPPING row |
| `store_extended_test.go` `TestStore_EventMatchesSingleFilter` (9 cases) | ported | `query/tests.rs` `given_two_events_when_read_with_each_filter_...` (all 9 cases, same filters and expectations) |
| `store_extended_test.go` `TestLiveStream_GetChannel`, `TestLiveStream_GetChannelWithOptions` | not yet mapped (live) | MAPPING row |
| `store_extended_test.go` `TestHistoricalStream_GetChannel` | not yet mapped | MAPPING row (stream type, slice A8) |
| `store_extended_test.go` `TestStore_AddEvent_Errors` | not applicable | MAPPING row: a payload type without a schema name does not compile |
| `store_extended_test.go` `TestQueryEvents_MultipleFilters` | ported | `given_two_filters_when_read_then_events_either_accepts_are_returned_in_order` (one aggregate type for the three events instead of three; irrelevant to the namespace filters; also asserts order) |
| `filter_contract_test.go` `TestFilterContract_GivenAMemoryStore_WhenQueriedHistorically_*` (15 cases of `internal/filtercontract`) | ported | `given_the_filter_contract_when_each_case_is_read_historically_...` against `golden/filter_contract.json`; the golden's fixtures and 15 cases match `filtercontract.go` |
| `filter_contract_test.go` `..._WhenStreamed_*` | not yet mapped (live) | MAPPING row |
| `start_position_test.go` `TestStartPositionContract`: "queried without a selector … from the beginning" | ported | `query/start_tests.rs` `given_no_start_when_read_then_the_scope_is_returned_from_the_beginning` |
| same: "queried since that sequence …" | ported | `given_a_start_after_a_sequence_when_read_then_only_later_events_are_returned` |
| same: "live query starts from now …" | not yet mapped (live) | MAPPING row |
| same: "concurrent appends around query setup …" | not yet mapped (live) | MAPPING row |
| same: "historical query starts from now …" | ported | `given_a_start_from_now_when_read_historically_then_nothing_is_returned` |
| same: "LatestN … initial window is retained" (`Stream: true`) | not yet mapped (live) | MAPPING row; the historical `LatestN` cut is tested by `given_more_events_than_the_latest_window_...` |
| same: "live LatestN stream …", "live FromLatestSchemaType stream …" | not yet mapped (live) | MAPPING row |
| same: "lower and upper sequence bounds …" | ported | `given_lower_and_upper_sequence_bounds_when_read_then_the_upper_bound_is_inclusive` |
| same, `runTimeStartContract`: "FromTime … boundary is inclusive" | ported | `given_a_start_at_an_events_creation_time_in_another_zone_...` |
| same: "time boundary when a live query catches up …" | not yet mapped (live) | MAPPING row |
| same: "FromInterval then only the current window" | ported | `given_events_outside_and_inside_an_interval_...` (Go's 100 ms window and 150 ms wait, scaled to `INTERVAL_WINDOW` 1 s and `INTERVAL_WAIT` 1.5 s; same events, same read, same expected `["inside"]`) |
| same: "interval … live stream later … does not slide" | not yet mapped (live) | MAPPING row |
| same, `runStartSelectorRejectionContract` (10 pairs + 5 `LatestN` pairs) | not applicable | MAPPING row: `Start` holds one selector |
| `start_position_test.go` `TestTimeErasureContract`: "expired event expressed in a non-UTC location …" | ported | `query/tests.rs` `given_an_expired_event_written_in_another_zone_...` |
| `from_latest_schema_type_test.go`: "one scope with a boundary …" | ported | `query/latest_schema_tests.rs` `given_one_scope_with_a_boundary_...` |
| same: "scope without a boundary …" | ported | `given_a_scope_without_a_boundary_...` |
| same: "another owner's events and no boundary …" | ported | `given_another_owners_events_and_no_boundary_...` |
| same: "another owner's events after the boundary …" | ported | `given_another_owners_events_after_the_boundary_...` |
| same: "scopes with different boundaries …" | ported | `given_scopes_with_different_boundaries_...` |
| same: "overlapping branches …" | ported | `given_overlapping_filters_...` |
| same: "boundary type is absent from the tail filter …" | ported (Q1 fixed: the comment is on this test) | `given_a_filter_whose_schema_types_leave_out_the_boundarys_then_later_tails_are_returned` |
| same: "live rewind query …" | not yet mapped (live) | MAPPING row |
| same: 4 rejection cases with `FromLatestSchemaType` | not applicable | MAPPING row: `Start` holds one selector |
| `seq_ref_encoding_test.go` `RunSeqRefEncodingContract`: hidden by `json:"-"`, hidden by `MarshalJSON` | not applicable | MAPPING row, decision 34 (`PLAN.md`) |
| same: "marker's digits in another field … repeated" | ported | `append/seq_ref_tests.rs` `given_a_marker_whose_digits_are_in_another_field_...` (exact text) |
| same: "shows its reference …" | ported | `given_a_shown_reference_when_appended_...` |
| same: "embeds its reference beside other fields …" | ported | `given_an_embedded_reference_when_appended_...` (exact JSON) |
| same: "shown reference appended twice … identical retry" | ported | `given_a_batch_with_a_reference_appended_twice_...` |
| same: "repeats a referencing event's key with the same payload …" | ported | `given_a_referencing_events_key_repeated_with_the_same_payload_...` |
| same: "… with a different payload …" | ported | `given_a_referencing_events_key_repeated_with_another_payload_...` |
| same: "… literal equal to the reference as written …" | ported | `given_a_repeat_whose_literal_equals_the_reference_as_written_...` |
| same: "… literal equal to the sequence it would take …" | ported | `given_a_repeat_whose_literal_equals_the_sequence_it_would_take_...` |
| same: "long batch of random payloads with random references …" | ported (W1 fixed) | `append/random_seq_ref_tests.rs` `given_a_long_batch_of_random_content_and_references_with_random_markers_then_nothing_is_refused_and_every_reference_reads_back` |
| `stream_ordering_test.go` `TestReservedKeyContract`, `AddEvent` × {watermark, system} | ported | `append/seq_ref_tests.rs` `given_an_event_under_a_reserved_key_...` |
| same, `AddEventBatch` × {watermark, system} | ported | same test |
| same, `AppendEventFromSnapshot` × {watermark, system} | not yet mapped | MAPPING "not yet mapped" row names them (M-a fixed) |
| `stream_ordering_test.go` `TestStreamOrderingContract`, `TestSnapshotAppendContract` | not yet mapped | MAPPING row |
| `payload_isolation_test.go` `TestPayloadIsolationContract`, `TestPayloadDecodeContract`, `TestExternalRegistryContract` | not applicable | MAPPING row: the store decodes nothing; returned events are owned copies (`query/tests.rs` `given_a_read_then_each_event_returned_is_a_copy_...`) |
| `payload_unregistered_test.go` `TestGetEventBySeq_GivenASchemaTypeTheRegistryCannotDecode_*` | not applicable | MAPPING row |
| `stream_decode_failure_test.go` (2 tests) | not applicable | MAPPING row |
| `append_cost_test.go` `TestAddEvent_GivenSixteenTimesTheHistory_*` | not applicable | MAPPING row |
| `errors_test.go` `TestErrEventAlreadyExists` "error message" (42), "zero sequence" | ported | `error/tests.rs` `given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0` |
| same, "negative sequence" | not applicable | MAPPING row: no negative `Seq` |
| `errors_test.go` `TestIsEventAlreadyExists` "with ErrEventAlreadyExists" | ported | `given_each_error_then_exactly_its_own_classification_answers_true` (`assert.Same`: no Rust form, MAPPING error-text row) |
| same, "with different error type" | ported | same test (`EventNotFound` is not `is_event_already_exists`) |
| same, "with nil error" | not applicable | MAPPING error-text row: there is no `nil` error |
| `errors_test.go` `TestErrIdempotencyConflict_GivenASequenceAndReason_*` | ported | `given_a_conflict_then_the_text_names_its_sequence_and_reason` |
| `errors_test.go` `TestIsIdempotencyConflict_GivenAConflict_*` | ported | `given_each_error_then_exactly_its_own_classification_answers_true` |
| `errors_test.go` `TestErrEventEvicted`, `TestErrorConstants` | out of slice | MAPPING row "error types of `errors.go`" (not this store's errors) |
| `errors_classify_test.go` `TestIsEventAlreadyExists_GivenDirectWrappedOrUnrelatedErrors_*`: direct value / direct pointer | ported | `given_each_error_then_exactly_its_own_classification_answers_true` |
| same: "the other idempotency error", "unrelated error" | ported | same test |
| same: wrapped value, wrapped pointer, twice wrapped, joined, nil, typed nil, wrapped typed nil | not applicable | MAPPING error-text row (M-b fixed) |
| `errors_classify_test.go` `TestIsIdempotencyConflict_GivenDirectWrappedOrUnrelatedErrors_*` | as the row above | as the row above |
| `errors_classify_test.go` `TestIsEventAlreadyExists_GivenAWrappedPointer_*` | not applicable | MAPPING error-text row (`assert.Same`) |
| `store_lifecycle_test.go` "Given an unstarted store, when a live *selector* stream is read, then Next returns ErrStoreNotStarted" (6 selectors) | ported | `query/tests.rs` `given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` (all 6 of Go's `liveSelectors`, plus `Interval`; Go reads `Next` twice to show the refusal persists, which has no form: `query_events` returns once) |
| `store_lifecycle_test.go` "Given an unstarted store, when events are appended and read historically, then both work" | ported (W3 fixed: also reads the first event by sequence) | `query/tests.rs` `given_an_unstarted_store_when_events_are_appended_and_read_historically_then_both_work` |
| `store_lifecycle_test.go` "Given an unstarted store, when a live query carries invalid options, then Next reports the options, not the lifecycle" | not applicable | MAPPING row: `Start` holds one selector, so the options cannot be invalid |
| `live_stream_test.go`, `stream_test.go`, `subscription_test.go`, `behind_consumer_test.go`, `erase_expired_sweep_test.go`, `health_test.go`, `stream_lifecycle_test.go`, the started- and closed-store cases of `store_lifecycle_test.go`, `read_bench_test.go` | not yet mapped | MAPPING row |

