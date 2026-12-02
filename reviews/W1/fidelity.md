Commit: 3b57524dd9bb524a77bd19053495b83ea8230f8a
Verdict: fail

# Fidelity review of slice W1 (`gotoes-protocol`)

Reviewed: branch `slice-W1-main`, commits `aec63b9` and `3b57524` on `origin/main` (`3fa1939`).
Reference: `PROTOCOL.md` of gotoes-meta at `0b2377b`, sections 2, 4, 5, 8, 9, 10, 11 and the decisions of section 12 that apply to them; Go `gotoesdev/gotoes` at `d9c89c7` where the protocol defers to Go.
Run: `timeout 300 cargo test -p gotoes-protocol`: 87 unit tests, 8 in `tests/public_api.rs`, 4 in `tests/examples.rs`, all pass. Some edge cases were also checked with a separate probe crate in the scratchpad (outside the worktree), which uses the crate as a path dependency.

The verdict is fail for findings F1 to F3: in F1 and F2 the crate does something `PROTOCOL.md` contradicts, and in F3 a rule has no test and no `MAPPING.md` row that defers it.

## Findings

**F1. A marker that is an integer but does not fit `i64` is refused as `invalid_request`, not `invalid_seq_ref` (section 5, W6, W7).** Section 5 refuses with `invalid_request` only a `marker` that is "not an integer in JSON number form"; a marker outside [10^15, 2^53 - 1] is `invalid_seq_ref`, and it is reported in request order. `SeqRef::marker` is `i64`, so decoding refuses `9223372036854775808` with "field `events[1].seq_refs[0].marker` must be an integer". `batch.rs` `seq_ref` does this, and the row `{"marker":9223372036854775808,...}` of `REFERENCE_REFUSALS` in `batch/tests.rs` asserts it. Because the refusal happens at decoding, it also breaks W7. The probe sent a batch whose `events[1].seq_refs[0]` has marker `5` (out of range, so `invalid_seq_ref` at position 1 by W7) and whose `seq_refs[1]` has marker `9223372036854775808`. The result was `field `events[1].seq_refs[1].marker` must be an integer`, which is the wrong kind and the wrong reference. The same holds for a `batch_index` above `usize::MAX`: section 5 says that "names ... a later one", which is `invalid_seq_ref`. A negative `batch_index` (`-1`, refused at decoding in `REFERENCE_REFUSALS`) is a case section 5 does not settle. Under the repository rule it should be reported, not decided in Rust. Fix: either read any integer-form marker or batch index and let `validate_seq_refs` refuse it as out of range or not earlier, or have the lead record a protocol decision that accepts the current behaviour.

**F2. Responses refuse a field written twice, an undefined field included (section 2, S7, W4).** Section 2 states the duplicate-field refusal for requests only (W1); for responses it says "A client must ignore a response field this document does not define". `Fields::read` refuses any repeated name, and all four response decoders use it. The probe showed that `{"seq":7,"x":1,"x":2}` is refused by `AppendResponse`, a health body with `"x"` twice is refused by `HealthResponse`, and `{"error":{...,"t":1,"t":2}}` is refused by `ErrorBody::decode`. No test covers a repeated undefined field in a response. Several tests assert a refusal for repeated *defined* fields in responses, which no rule of the protocol states:
- `{"seq":7,"seq":8}` in `append/response_tests.rs` `RESPONSE_REFUSALS`;
- `{"seqs":[1],"seqs":[1]}` in `batch/tests.rs` `RESPONSE_REFUSALS`;
- `state` twice and `reasons[1].condition` twice in `health/tests.rs`;
- `error.kind` twice and `error` twice in `error/decode_tests.rs` `SHAPE_REFUSALS`.

A repeated undefined field must be ignored. Whether a repeated defined field may be refused is open, and should be reported rather than settled here.

**F3. The range check on sequences in success responses does not cover the event object (sections 2, 8, 9; S5, W14).** Section 2 says "A client must refuse a success response that holds a sequence below 1 or above 2^53 - 1". `GET /v1/events/{seq}` answers 200 with an event object (section 9), and that object holds `metadata.seq`. The crate checks the range only in `AppendResponse` and `BatchResponse`. Section 8 is mapped to `gotoes::Event`, and the probe showed that `gotoes::Event` decodes `"seq":0` and `"seq":9007199254740992`. No test asserts the rule for the event object. No `MAPPING.md` row defers it either: the W14 item in "Open points" names only the two append responses. This needs either a test, or a row giving the later slice (client or stream) where it is checked.

## Lesser notes (not counted in the verdict)

- N1. `{"seq":7.0}` and `{"seqs":[-0]}` are refused. Section 2 says sequences are "JSON numbers holding integers"; whether `7.0` counts is not stated for responses. This is stricter than the text, and it is untested against any reference.
- N2. `given_a_413_from_a_proxy_without_an_error_body_then_it_is_refused` checks only `is_err()`. That is enough here, because `ErrorDecodeError` has no public field and the caller keeps the status (as the MAPPING row says), and `SHAPE_REFUSALS` asserts the messages for `""` and an HTML body. Section 10's "error that carries the status, the kind if any and the message or body" is the client's, in a later slice.
- N3. "A server that would return [a sequence above 2^53 - 1] answers with kind `internal` instead" (section 2) is not enforced by encoding: `AppendResponse { seq: 2^53 }` encodes. This is server behaviour, but no MAPPING row names the slice that does it.
- N4. The `LEDGER.md` row records Go `9bdd029`, while the commit message records `d9c89c7`. `internal/store/idempotency.go`, `internal/health/health.go`, `errors.go`, `authorise/filters.go`, `sse/config.go` and `internal/store/seq_ref_markers.go` are identical at the two commits, so the values are unaffected. The ledger should still name the commit the slice ported from.
- N5. `REASON_SCHEMA_TYPE_DIFFERS` and `REASON_PAYLOAD_DIFFERS` repeat the text of `gotoes::IdempotencyConflictReason`'s `Display`. Both match Go, but no test ties the two together.

## Values deferred to Go: checked against `d9c89c7`

| Protocol defers to | Go | Rust | Match |
|---|---|---|---|
| idempotency reasons | `store.IdempotencySchemaTypeReason` = `schema type differs`, `IdempotencyPayloadReason` = `payload differs` (`internal/store/idempotency.go`) | `REASON_SCHEMA_TYPE_DIFFERS`, `REASON_PAYLOAD_DIFFERS`; `error::tests::given_the_reasons_then_they_are_go_s_text` | yes |
| health states | `ok`, `degraded`, `failed` (`internal/health/health.go`) | held as text (W12); tests use Go's values; unknown values kept (`given_a_state_or_condition_go_does_not_define_then_it_is_kept_as_the_text_sent`) | yes |
| health conditions | 14 `HealthCondition` values | held as text (W12); `hole_open` and `reader_failing` in tests are Go's | yes |
| `ErrEventNotFound{Sequence int64}` | `event_not_found` + `sequence` | `EventNotFound { sequence: i64 }` | yes |
| `ErrIdempotencyConflict{Sequence, Reason}` | `idempotency_conflict` + `sequence`, `reason` | `IdempotencyConflict { sequence: i64, reason: String, position: Option<usize> }` | yes |
| `ErrEventAlreadyExists{Sequence}` | `event_already_exists` + `sequence` | `EventAlreadyExists { sequence: i64, position: Option<usize> }` | yes |
| `SequenceNotCommittedError{Wanted, Highest}` | `sequence_not_committed` + `wanted`, `highest` | `SequenceNotCommitted { wanted, highest }` | yes |
| `ErrNotSupported{Operation}` | `not_supported` + `operation` | `NotSupported { operation }` | yes |
| `ReplicaBehindError{Endpoint, Wanted, Reached}` | `replica_behind` + `endpoint`, `wanted`, `reached` | `ReplicaBehind { endpoint, wanted, reached }` | yes |
| `ErrStoreReadOnly`, `ErrPrimaryUnavailable`, `ErrStoreNotStarted`, `ErrStoreClosed` | no fields | unit variants | yes |
| marker range | `MinSeqRefMarker` = 10^15, `MaxSeqRefMarker` = 2^53 - 1 (`internal/store/seq_ref_markers.go`) | `MARKER_MIN`, `MARKER_MAX`; `given_the_range_of_section_5_then_the_constants_are_its_ends` | yes |
| filter limits | `authorise.MaxFilterBranches` = 64, `MaxSelectorValues` = 100 | `MAX_QUERY_FILTERS`, `MAX_FILTER_VALUES` | yes |
| live connection, write timeout | `sse.DefaultMaxConnectionDuration` = 5 min, `DefaultWriteTimeout` = 15 s | `MAX_LIVE_CONNECTION`, `FRAME_WRITE_TIMEOUT` | yes |

## JSON examples (W15)

All ten JSON examples of sections 4, 5, 8, 9 and 10 at `0b2377b` are in `golden/protocol_examples.json`. I compared each with the document by hand and they are the same. `tests/examples.rs::given_each_example_of_the_specification_then_it_decodes_and_encodes_to_the_same_json` pins the list, and each example decodes to its type and encodes back to the same value. The section 4 request, the section 4 response, the section 4 identical retry (409), the section 5 request, the section 5 response, the stored data (checked against the request and response by `given_the_batch_examples_then_the_stored_data_is_the_data_sent_with_the_marker_replaced`), the section 5 conflict, the section 8 event object, the section 9 health body and the section 10 error body: all ported. The status in `error_round_trip` is checked against the kind. The non-JSON samples of sections 6 and 7 are outside this slice.

## Rules and their tests

| Rule (section / decision) | Status | Rust test |
|---|---|---|
| §2 unknown path is 404 `not_found` | ported (status of kind) | `error::tests::given_the_table_of_section_10_then_each_kind_has_its_name_and_status` |
| §2 request not one JSON value refused | ported | `append::tests::given_a_body_that_is_not_one_json_object_then_it_is_refused`; batch `EVENTS_REFUSALS` |
| §2/S7 undefined request field refused, naming it | ported | `given_a_field_the_protocol_does_not_define_then_it_is_refused_by_name`, `given_two_unknown_fields_then_the_first_in_byte_order_is_named`, batch `ELEMENT_REFUSALS`, `given_an_undefined_field_in_a_reference_then_it_is_refused_with_its_path` |
| §2/W1 field written twice in a request refused, naming it | ported | `given_a_field_written_twice_then_it_is_refused_by_name`; batch element and reference rows |
| §2/W4/S7 response reads leniently: undefined fields ignored | weakened / diverges (F2) | single undefined fields: `append::response_tests::given_a_response_with_a_field_the_protocol_does_not_define_then_it_is_ignored`, `batch::tests::given_a_response_then_seqs_decode_and_encode_in_order`, `health::tests::given_a_field_the_protocol_does_not_define_then_it_is_ignored`, `error::tests::given_fields_the_kind_does_not_carry_then_they_are_ignored`; a repeated undefined field is refused, untested |
| §2/S5/W14 client refuses success sequence < 1 or > 2^53 - 1 | ported for the append responses; missing for the event object (F3) | `given_a_response_of_another_shape_or_out_of_range_then_it_is_refused_by_field`, `given_a_sequence_out_of_range_at_any_position_then_the_response_is_refused_naming_it`, `given_two_sequences_out_of_range_then_the_first_is_named` |
| §2/W14 error-body sequences not bounded (0, asked-for) | ported | `given_a_sequence_out_of_the_success_range_in_an_error_body_then_it_is_kept` |
| §2 server never issues > 2^53 - 1, answers `internal` | not applicable (server); no MAPPING row (N3) | constant only: `limits::tests::given_sections_2_and_11_...` |
| §2/W3 times: any offset accepted, instant kept | ported | `given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`, `health::tests::given_times_with_an_offset_...`, `time_text::tests::given_rfc_3339_text_then_it_parses_to_that_instant` |
| §2/W3 times written in UTC as Go encodes them, up to ns | ported | `time_text::tests::given_a_time_then_it_is_written_in_utc_without_trailing_zeros`; erasure and health encode tests |
| §2 durations in `_ms` | ported (only `timeout_ms` is in scope) | `limits::tests::given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped` |
| §2 `null` is absent | ported | `given_an_optional_string_then_absent_and_null_are_none_...`, `given_erasure_then_absent_null_and_empty_decode_...`, `given_seq_refs_absent_null_or_empty_...`, `given_extra_fields_that_are_null_or_empty_text_...` |
| §2/W2 empty `id`/`owner`/`namespace` means absent | ported (kept as sent; the store reads it as absent, per the MAPPING row) | `given_an_empty_string_in_an_optional_field_then_it_is_kept` |
| §2 empty string where required refused | ported | `given_a_required_string_then_absent_null_wrong_type_and_empty_are_refused_by_name`; batch, health and error `kind` rows |
| §4 fields, required ones, types | ported | append decode/encode tests (`given_every_field_...` x3, `given_only_the_required_fields_...`) |
| §4/E3 CR or LF in `schema_type` refused | ported | `given_a_schema_type_holding_a_carriage_return_or_a_line_feed_then_it_is_refused_by_name`, batch rows; negatives `given_other_control_or_separator_characters_...`, `given_a_line_feed_in_a_field_other_than_the_schema_type_...` |
| §4 `data` any JSON except `null`; E5 | ported | `given_data_absent_or_null_then_it_is_refused`, `given_data_of_any_other_json_type_then_it_is_kept_as_the_bytes_sent` |
| §4 `erasure.expires_at` | ported | erasure tests |
| §4/W5 no `origin`, no `seq_refs` on a single append | ported | `UNDEFINED_FIELDS` rows `origin`, `seq_refs` |
| §4 response `{"seq": n}`; S4 no `existing` | ported | `given_a_response_then_seq_decodes`, `given_a_response_then_it_encodes_as_seq_alone`, `existing` rows |
| §4/S4 identical retry: 409 `event_already_exists`, `sequence`, no `position` | ported | golden example; `given_the_conflict_examples_then_position_is_present_for_a_batch_only` |
| §4 conflict: 409 `idempotency_conflict`, `sequence`, `reason`, no `position` | ported | `error::tests` table rows `conflict(None)` |
| §4 idempotency comparison (EqualJSON, schema type and data only, E10) | not applicable: store; MAPPING area A rows `store.EqualJSON`, `store.IdempotencyConflictReason` | — |
| §4 reserved key → 400 `reserved_key` | kind/status ported; the rule itself is MAPPING area A `store.RefuseReservedKey` | table test |
| §5 batch request shape; `seq_refs` optional | ported | `given_a_batch_when_decoded_...`, `..._encoded_...`, `given_seq_refs_absent_null_or_empty_...`, shape refusal tests |
| §5/W8 empty batch accepted, `{"seqs": []}` | ported | `given_no_events_or_several_references_then_the_batch_decodes`, `given_a_response_then_seqs_decode_and_encode_in_order` |
| §5 marker range [10^15, 2^53 - 1] → `invalid_seq_ref` | ported for `i64` markers; diverges above `i64::MAX` (F1) | `given_a_marker_outside_the_range_then_the_batch_is_refused_with_the_events_position` |
| §5 marker repeated → `invalid_seq_ref`, at second use (W7) | ported | `given_a_marker_repeated_in_the_request_then_the_batch_is_refused_at_the_second_use` |
| §5 `batch_index` own or later → `invalid_seq_ref` | ported for `usize`; diverges above `usize::MAX`, negative is open (F1) | `given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused` |
| §5/W6 malformed `marker`/`batch_index` → `invalid_request`, naming the field | ported (over-applied; F1) | `given_a_wrong_field_in_a_reference_then_it_is_refused_with_its_path` |
| §5/W7 first reference in request order, structural rules | ported within the decoded batch (F1 breaks it across decoding) | `given_several_faults_then_the_first_reference_in_order_is_reported`, `given_one_reference_with_several_faults_...`, `given_an_out_of_range_marker_twice_...`, `given_a_marker_whose_first_use_names_a_later_event_...` |
| §5/E7 finding rules (not found, more than once, inside a token) and replacement | not applicable: MAPPING row "§5 ... structural rules" defers them to `gotoes` and the store | stored-data example checked by plain replacement |
| §5/S2 idempotency in a batch: `sequence` 0 for an in-batch repeat, `position` of the later copy | kind form ported | `error::tests` rows `exists(0, Some(0))`, `conflict(Some(0))`, `conflict(Some(2))`, `exists(9, Some(4))` |
| §5 stored form `{"batch_index": <sequence>}` | ported (example) | `given_the_batch_examples_then_the_stored_data_is_the_data_sent_with_the_marker_replaced` |
| §8 event object is Go `event.Event` JSON | ported through `gotoes::Event` (area A rows) | golden example; area A `event/tests.rs` covers the absent `erasure` and the empty `agent` |
| §9 `event_not_found` with the asked-for `sequence` | ported | table; `given_a_sequence_out_of_the_success_range_in_an_error_body_then_it_is_kept` |
| §9 `timeout_ms` default 5000, capped at 60000; 408 `wait_timeout` | ported | `given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped`; table |
| §9/W12 `state`, `condition` are text; unknown values accepted | ported | `given_a_state_or_condition_go_does_not_define_then_it_is_kept_as_the_text_sent` |
| §9/W13 `reasons` always written as an array; absent, `null` and `[]` read | ported | `given_no_reasons_then_the_list_is_empty_and_is_encoded_as_an_empty_array` |
| §9 status 200 for ok/degraded, 503 for failed | not applicable: MAPPING row "§9 health" defers it to a later slice | — |
| §10 body shape `{"error":{kind,message,extra}}` | ported | `given_each_kind_when_encoded_...`, `given_a_body_without_the_stated_shape_then_it_is_refused` |
| §10 table: 20 kinds, names, statuses, extra fields; W9 `body_too_large` 413 | ported | `given_the_table_of_section_10_...`, encode and decode table tests, `given_body_too_large_with_another_status_then_the_kind_decides` |
| §10 unknown kind: status, kind and message kept; no guess from status | ported | `given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_...`, `given_an_unknown_kind_when_encoded_...` |
| §10/W10 the kind decides; a missing or mistyped extra field is malformed | ported | `given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status`, `given_a_known_kind_without_its_extra_field_then_the_body_is_refused_by_name` |
| §10/W12 unknown `reason` not refused | ported | `given_extra_fields_that_are_null_or_empty_text_...` (empty reason), the table uses free text |
| §10/W11 `position` present for a batch only | ported | table rows; `given_the_conflict_examples_then_position_is_present_for_a_batch_only` |
| §10 a proxy's 413 with no body | ported (`is_err` only; N2) | `given_a_413_from_a_proxy_without_an_error_body_then_it_is_refused` |
| §10 `internal` messages hold no SQL or payload | not applicable: server | — |
| §11 limits (16 MiB, 1000, 64, 100, 60000, 5 min, 15 s, 15 s) | ported as constants; enforcement is the server's (MAPPING row "§2 sequences; §11 limits") | `limits::tests` x3, `public_api` limits tests |

## Rust tests asserting behaviour the reference does not support

- The `REFERENCE_REFUSALS` row with marker `9223372036854775808`, which section 5 contradicts (F1). The rows with `batch_index` `-1` settle a case section 5 leaves open (F1).
- Duplicate defined fields refused in responses: `{"seq":7,"seq":8}`, `{"seqs":[1],"seqs":[1]}`, health `state` twice and `reasons[1].condition` twice, error `kind` twice and `error` twice (F2).
- `{"seq":7.0}` refused, and `{"seqs":[-0]}` refused as not an integer (N1).
- `state` and `condition` refused when empty (`health/tests.rs`). Section 9 states nothing about an empty state; W12 says the client does not check these values. This is minor, but no rule supports it.
