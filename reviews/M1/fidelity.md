Commit: f365067235189ae5ce45b1a3e6c00ea81936fd75
Verdict: fail

# Fidelity review, slice M1 (`crates/gotoes-memorystore`), second round

This is the confirm pass of commit f365067. The first-round report was
committed at cc6738f, against a599552. I read the changes with
`git diff a599552 f365067`. The Go reference is `/home/user/gotoes` at
d9c89c7.

Tests: `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-memorystore`
ran 118 tests and all passed.

Rust paths below are relative to `crates/gotoes-memorystore/src/`.

Every first-round finding is fixed. The verdict is fail because one test
added in this round, porting a case I asked for in M-c, checks less than
its Go case (W3).

## Still weakened

**W3. `RunStoreLifecycleContract`, "Given an unstarted store, when events
are appended and read historically, then both work"**
(`internal/testutil/store_lifecycle_cases.go` l.101).
Rust: `query/tests.rs`
`given_an_unstarted_store_when_events_are_appended_and_read_historically_then_both_work`.

Go checks the read with `requireHistoricalRead`
(`store_lifecycle_contract.go`), which does three things:
1. checks the historical query returns exactly the events at the
   sequences;
2. checks the query then ends;
3. calls `GetEventBySeq(seqs[0])` and checks it returns the first event.

The Rust test checks 1 and 2, through `all_events`. It never calls
`event_by_seq`. To fix it, add
`assert_eq!(store.event_by_seq(first).map(|event| event.metadata.seq), Ok(first));`.

## First-round findings: checked

- **W1, fixed.** `append/random_seq_ref_tests.rs` ports the random case
  whole:
  - Go's `SeqRefRandom` shape: `refs`, `Nested` (Go has no tag, so the
    key is `Nested`), `ints`, `floats`, `strings`.
  - Go's `randomSeqRefPayload` draws: 0 to 3 references from position 1,
    one nested in half the events, and up to 19 each of integers, floats
    and strings.
  - `randomMarkerLikeInt`'s three branches: the marker range, below
    10^17, and a non-negative `i64` (Go's `Int63`).
  - Markers drawn over `MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER` from a
    generator seeded from the clock, with the seed in every failure
    message.
  - A batch of 200.
  - Every field checked as Go's `requireRandomReferencesReadBack` checks
    it. Floats are compared as stored JSON text, which is stricter.

  One difference has no effect on what is tested: an empty list is
  written `[]`, where Go writes a nil slice as `null`.
- **W2, fixed.** The basic test reads with
  `Filter::default().with_namespace("quotes")`.
- **M-a, fixed.** The "not yet mapped" row names the two
  `AppendEventFromSnapshot` cases of `TestReservedKeyContract`.
- **M-b, fixed.** The error-text row gives the reason the wrapped,
  joined, nil, typed-nil and `assert.Same` cases have no Rust form.
- **M-c, fixed in `MAPPING.md`.** The contract row lists the
  unstarted-store cases as ported. The invalid-options case is stated to
  have no form, which is correct: Go's case combines `FromNow` with
  `SinceSequence`, and `Start` cannot hold both. The "not yet mapped" row
  keeps the started- and closed-store cases. The live-refusal test covers
  every one of Go's `liveSelectors`. The historical-read test is W3.
- **Q1, fixed.** The Go comment is on the test with Go's inputs.
- **Q2, fixed.** The test now uses `Box<RawValue>`. The two texts,
  `{"carrier":"acme","price":12.5}` and
  `{"price":1.250e1, "carrier":"acme"}`, differ in bytes, key order and
  number spelling, and the test checks the stored text is the first.
  This is Go's `EqualJSON` behaviour (decoded values, numbers compared as
  `big.Rat`).

## Library changes in this round

`add_event` now returns the single sequence that `append_locked` gives.
Before, it checked for exhaustion before preparing the event. So an
event that cannot be prepared, or whose key is already stored, is now
refused for that reason even when no sequence is left. This is the order
of Go's `AddEvent`, a batch of one through `appendBatchLocked`:
1. prepare the event;
2. compare its key;
3. give it a sequence.

Two new tests in `append/tests.rs` check this. The other changes in
`error.rs`, `store.rs` and `lib.rs` are to documentation only.

## New Rust tests with no Go test

Each was checked against the Go source and is supported by it:

- `append/tests.rs`: a retry at the highest sequence already exists, and
  a refused event at the highest sequence returns its preparation error.
  Both follow `appendBatchLocked`'s order.
- `append/seq_ref_tests.rs`:
  `given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts`.
  A stored key is compared on the data patched with the batch's
  sequences so far (`appendBatchLocked`, MAPPING `AddEventBatch` row).
- `query/latest_schema_tests.rs`: an event of one filter between another
  filter's boundary and its own boundary is not returned. Go's
  `eventMatchesQuery` checks each filter against its own boundary.
- `query/start_tests.rs`: `AfterSeq`, `Time`, `Interval` and `LatestN`
  starts, each combined with a filter. The `LatestN` window is taken over
  the events the filter accepts (`store.go` l.112-125).
- `query/tests.rs`: expiry boundary: an event is hidden from its expiry
  instant on, and an erasure without an expiry hides nothing. Go's
  `eventMatchesRange` uses `!ExpiresAt.After(now)`.

No Rust test asserts behaviour that Go contradicts. The first-round list
of Rust tests with no Go test still holds.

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
| same: "FromInterval then only the current window" | ported | `given_events_outside_and_inside_an_interval_...` (100 ms / 150 ms as Go) |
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
| `store_lifecycle_test.go` "Given an unstarted store, when events are appended and read historically, then both work" | **weakened (W3)** | `query/tests.rs` `given_an_unstarted_store_when_events_are_appended_and_read_historically_then_both_work` |
| `store_lifecycle_test.go` "Given an unstarted store, when a live query carries invalid options, then Next reports the options, not the lifecycle" | not applicable | MAPPING row: `Start` holds one selector, so the options cannot be invalid |
| `live_stream_test.go`, `stream_test.go`, `subscription_test.go`, `behind_consumer_test.go`, `erase_expired_sweep_test.go`, `health_test.go`, `stream_lifecycle_test.go`, the started- and closed-store cases of `store_lifecycle_test.go`, `read_bench_test.go` | not yet mapped | MAPPING row |

## To pass

Add the `event_by_seq` check to the unstarted-store historical-read test
(W3).
