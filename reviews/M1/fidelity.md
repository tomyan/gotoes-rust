Commit: a5995525df700b938b8bbc894e0ab73cc0495539
Verdict: fail

# Fidelity review, slice M1 (`crates/gotoes-memorystore`)

Base 795ec5c. Go reference `/home/user/gotoes` at d9c89c7. The tests
were run with
`CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-memorystore`:
108 run, 108 passed.

Rust paths below are relative to `crates/gotoes-memorystore/src/`.

The verdict is fail because two ported tests check less than their Go
originals (items W1 and W2). There are also three gaps in `MAPPING.md`
(M-a to M-c) and two test-quality notes (Q1, Q2).

## Weakened

**W1. `RunSeqRefEncodingContract`, "Given a long batch of random payloads
with random references when appended with random markers then nothing is
refused and every reference reads back".**
Rust: `append/seq_ref_tests.rs`,
`given_a_long_batch_with_references_to_random_earlier_events_then_every_reference_reads_back`.
Go's payload (`internal/testutil/seq_ref_random.go`, `SeqRefRandom`)
holds:
- 0 to 3 references in a list, and a reference nested in a map;
- up to 19 each of integers, floats and digit strings, made by
  `randomMarkerLikeInt`: a number in the marker range, a 15- to 17-digit
  number near it, or any `int64`;
- markers drawn from the same seeded generator over the production range.

Go then checks that every reference reads back as its target's sequence,
and that the integers, floats and strings read back unchanged.

The Rust payload holds one reference per event in a flat field, and a note
`"event N"`. It has no number or digit string that looks like a marker, no
second or nested reference, and it does not check that the other fields
are unchanged. So the property Go tests is not tested: data that looks
like a marker is neither refused as a repeat nor patched. Go's single
fixed-marker case (repeated digits) is ported. The random case that
checks no false refusal or false patch happens is not.

**W2. `TestMemoryStore_BasicOperations` (`memorystore/store_test.go`).**
Rust: `append/tests.rs`,
`given_an_event_when_appended_then_it_takes_sequence_1_and_reads_back`.
Go reads the event back with the filter `{Namespace: "test"}`. Rust reads
with no filter (`all_events`). The namespace filter is tested elsewhere
(`TestStore_EventMatchesSingleFilter`, the filter contract), but this test
no longer uses the same input. This is minor; the fix is to read with
`Filter::default().with_namespace("quotes")`.

## Gaps in `MAPPING.md`

**M-a.** `RunReservedKeyContract` has three append paths. The "ported"
row names its `AddEvent` and `AddEventBatch` cases. The two
`AppendEventFromSnapshot` cases (aggregate types `watermark` and `system`)
are not named in the "not yet mapped" row. That row names only
`TestSnapshotAppendContract` and "the snapshot append" in general. It
should name `TestReservedKeyContract`'s `AppendEventFromSnapshot` cases.

**M-b.** The row "`ErrEventAlreadyExists.Error`, …" cites
`errors_classify_test.go`, but it does not say why most of its table
cases have no Rust form:
- wrapped value, wrapped pointer, twice wrapped, joined with an unrelated
  error;
- nil error, typed nil pointer, wrapped typed nil pointer;
- `TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer`;
- the `assert.Same` and nil-error subtests of `TestIsEventAlreadyExists`.

These Go constructs have no Rust form: no `error` interface, no nil, no
`errors.Join` or `%w` chain on this enum. The row needs to say so, so
that each case has a row giving its reason.

**M-c.** The "not yet mapped" row puts all of "the lifecycle ...
contracts" in a later slice. But `RunStoreLifecycleContract`
(`internal/testutil/store_lifecycle_cases.go`) has cases that need no
`Start`, and this slice implements and tests them:
- "Given an unstarted store, when a live *selector* stream is read, then
  Next returns ErrStoreNotStarted";
- "Given an unstarted store, when events are appended and read
  historically, then both work".

`query/tests.rs` `given_a_live_query_then_it_is_refused_as_the_store_is_not_started`
tests the first for the plain selector, but has no Go comment. The row
should either list these cases as ported (and the test should name them),
or say they wait for `Start`.

## Test-quality notes (no effect on the verdict)

**Q1. Missing Go comment.** The Go case of `RunFromLatestSchemaTypeContract`
"Given the boundary type is absent from the tail filter … then the
boundary and later tail types are returned" is ported, with Go's inputs
and result, by `query/latest_schema_tests.rs`
`given_a_filter_whose_schema_types_leave_out_the_boundarys_then_later_tails_are_returned`.
That test has no Go comment. The Go comment is instead on
`..._then_the_boundary_and_tail_are_returned`, which adds a fourth event
(`b-boundary`) and expects `["b-boundary"]`. Go's `eventMatchesQuery`
supports that result (a filter's boundary is selected whatever its schema
types), but it is not the Go case. Move the comment to the test that
ports the case.

**Q2. A test that does not test what its name says.**
`append/idempotency_tests.rs`
`given_the_same_payload_with_keys_reordered_and_a_number_spelled_otherwise_when_retried_then_it_already_exists`
builds both payloads through `serde_json::Value`. The workspace enables
neither `preserve_order` nor `arbitrary_precision`. So both payloads
serialise to the same bytes, `{"carrier":"acme","price":12.5}`, and the
key order and number spelling never reach the store's comparison. The
behaviour is Go's (`store.EqualJSON` compares decoded values, and numbers
as `big.Rat`), but this test does not exercise it. Use a payload that
writes raw JSON, for example a `Box<RawValue>` field, or test the
comparison in `gotoes`.

## Go tests and their status

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `store_test.go` `TestMemoryStore_BasicOperations` | weakened (W2) | `append/tests.rs` `given_an_event_when_appended_then_it_takes_sequence_1_and_reads_back` |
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
| same: "boundary type is absent from the tail filter …" | ported (comment misplaced, Q1) | `given_a_filter_whose_schema_types_leave_out_the_boundarys_then_later_tails_are_returned` |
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
| same: "long batch of random payloads with random references …" | **weakened (W1)** | `given_a_long_batch_with_references_to_random_earlier_events_...` |
| `stream_ordering_test.go` `TestReservedKeyContract`, `AddEvent` × {watermark, system} | ported | `append/seq_ref_tests.rs` `given_an_event_under_a_reserved_key_...` |
| same, `AddEventBatch` × {watermark, system} | ported | same test |
| same, `AppendEventFromSnapshot` × {watermark, system} | not yet mapped, but not named in the row (M-a) | snapshot append |
| `stream_ordering_test.go` `TestStreamOrderingContract`, `TestSnapshotAppendContract` | not yet mapped | MAPPING row |
| `payload_isolation_test.go` `TestPayloadIsolationContract`, `TestPayloadDecodeContract`, `TestExternalRegistryContract` | not applicable | MAPPING row: the store decodes nothing; returned events are owned copies (`query/tests.rs` `given_a_read_then_each_event_returned_is_a_copy_...`) |
| `payload_unregistered_test.go` `TestGetEventBySeq_GivenASchemaTypeTheRegistryCannotDecode_*` | not applicable | MAPPING row |
| `stream_decode_failure_test.go` (2 tests) | not applicable | MAPPING row |
| `append_cost_test.go` `TestAddEvent_GivenSixteenTimesTheHistory_*` | not applicable | MAPPING row |
| `errors_test.go` `TestErrEventAlreadyExists` "error message" (42), "zero sequence" | ported | `error/tests.rs` `given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0` |
| same, "negative sequence" | not applicable | MAPPING row: no negative `Seq` |
| `errors_test.go` `TestIsEventAlreadyExists` "with ErrEventAlreadyExists" | ported | `given_each_error_then_exactly_its_own_classification_answers_true` (`assert.Same`: no Rust form, not stated, M-b) |
| same, "with different error type" | ported | same test (`EventNotFound` is not `is_event_already_exists`) |
| same, "with nil error" | not applicable, not stated (M-b) | no nil error in Rust |
| `errors_test.go` `TestErrIdempotencyConflict_GivenASequenceAndReason_*` | ported | `given_a_conflict_then_the_text_names_its_sequence_and_reason` |
| `errors_test.go` `TestIsIdempotencyConflict_GivenAConflict_*` | ported | `given_each_error_then_exactly_its_own_classification_answers_true` |
| `errors_test.go` `TestErrEventEvicted`, `TestErrorConstants` | out of slice | MAPPING row "error types of `errors.go`" (not this store's errors) |
| `errors_classify_test.go` `TestIsEventAlreadyExists_GivenDirectWrappedOrUnrelatedErrors_*`: direct value / direct pointer | ported | `given_each_error_then_exactly_its_own_classification_answers_true` |
| same: "the other idempotency error", "unrelated error" | ported | same test |
| same: wrapped value, wrapped pointer, twice wrapped, joined, nil, typed nil, wrapped typed nil | not applicable, reason not stated (M-b) | Go error wrapping and nil |
| `errors_classify_test.go` `TestIsIdempotencyConflict_GivenDirectWrappedOrUnrelatedErrors_*` | as the row above | as the row above |
| `errors_classify_test.go` `TestIsEventAlreadyExists_GivenAWrappedPointer_*` | not applicable, reason not stated (M-b) | pointer identity |
| `store_lifecycle_test.go` "unstarted store, live *selector* read → ErrStoreNotStarted"; "unstarted store, append and historical read work" | not yet mapped, but tested here without a Go comment (M-c) | `query/tests.rs` `given_a_live_query_then_it_is_refused_as_the_store_is_not_started` |
| `live_stream_test.go`, `stream_test.go`, `subscription_test.go`, `behind_consumer_test.go`, `erase_expired_sweep_test.go`, `health_test.go`, `stream_lifecycle_test.go`, the rest of `store_lifecycle_test.go`, `read_bench_test.go` | not yet mapped | MAPPING row |

## Rust tests with no Go test

Each of these was checked against the Go source. All are supported by Go
behaviour, or by a `MAPPING.md` row that records a deliberate difference:

- `append/tests.rs`: sequential sequences; defaults (`default` owner and
  namespace, a ULID, a UTC `created`): `PrepareBatchEvent`. Every field
  stored; an erasure without expiry stored as none (`append.go` l.128);
  the preparation error passed through.
- `append/tests.rs`: `SequencesExhausted` (2 tests) and `PatchedData` in
  `error/tests.rs`. These have no Go form and are recorded in the MAPPING
  error row.
- `append/tests.rs`: sequences after erasure follow the highest assigned.
  This is Go's `nextSeq`, which erasure does not lower, and is the same
  rule as `TestAtLeastSequence_GivenTheTipsEventErased`.
- `append/tests.rs`: clone and `Debug`; default store (MAPPING store row).
- `append/batch_tests.rs`: an in-batch repeat with the same payload is
  `EventAlreadyExists` at 0, as Go's `appendBatchLocked` and the
  seq-ref contract's duplicate case. Also: references to each earlier
  event; one `created` per batch (Go reads the time once per batch); a
  lazy iterator.
- `append/idempotency_tests.rs`: a key that differs in any one part is a
  new event (`eventKey`). The keys-reordered test is Go's `EqualJSON`
  behaviour, but see Q2.
- `append/seq_ref_tests.rs`: a stored referencing event retried with
  another target conflicts; a repeat whose literal equals the stored
  sequence already exists. Both are Go's comparison on patched stored data.
- `query/tests.rs`: live query refused with `StoreNotStarted` (Go's
  lifecycle contract, M-c); events returned are copies; an expiry later
  than now is still read.
- `query/start_tests.rs`: an `AfterSeq` at the highest sequence;
  `to_seq` alone; `LatestN` with fewer events, with `to_seq`, and above
  100 (not capped, MAPPING `query_events` row). Go's `store.go`
  `QueryEvents` and `eventMatchesRange` support these.
- `query/latest_schema_tests.rs`: two boundaries; an upper bound below the
  last boundary; an expired last boundary. These are
  `resolveLatestSchemaBoundaries` with `eventMatchesRange`, which checks
  expiry and `ToSequence`.
- `query/at_least_tests.rs`: an empty store refused with no highest (Go's
  0); a `Now` start answered before the at-least check (`store.go` l.95
  before l.106).
- `erasure/aggregate_tests.rs`: reads by sequence after erasure in the
  middle of the store.
- `erasure/expired_tests.rs`: exactly at the margin is kept (`Before`,
  strict); `erase_expired_events` on demand (MAPPING row).
- `erasure/tests.rs`: margin edge cases at the limits of `OffsetDateTime`,
  and the empty-scope order. These are private copies of the P8 rule, and
  the order is Go's `ValidateEraseScope`.

No Rust test asserts behaviour that Go contradicts.

## To pass

1. W1: port the random property as Go writes it. Each event has 0 to 3
   references plus one nested in a map, and integers, floats and digit
   strings that look like markers. Markers come from a seeded source over
   the production range, through `store_with_marker`'s private
   constructor. Check that the non-reference fields read back unchanged.
2. W2: read with the namespace filter, as Go does.
3. M-a, M-b, M-c: complete the `MAPPING.md` rows as described above.
4. Q1 and Q2 are recommended.
