Commit: 8c0e0262fac5e616cf42edc24df25139a2e82770
Verdict: fail

# Fidelity review of slice W1 (`gotoes-protocol`), second pass

Reviewed: branch `slice-W1-main` at `8c0e026`, the rework of `3b57524` after the first review (`4436119`).
Reference: `PROTOCOL.md` of gotoes-meta at `095fe02`, which adds decisions W17 and W18 to `0b2377b`. Sections 2, 4, 5, 8, 9, 10 and 11, and the section 12 decisions that apply to them, were checked. Go `gotoesdev/gotoes` at `d9c89c7` was used where the protocol defers to Go.
Run: `timeout 300 cargo test -p gotoes-protocol`. 94 unit tests, 4 in `tests/examples.rs` and 9 in `tests/public_api.rs` pass (107, as the commit message says). Some edge cases were checked with a separate probe crate in the scratchpad (`fidW1r2`, outside the worktree), which uses the crates as path dependencies.

The verdict is fail because of F4 and F5. F1 and F2 are resolved. F3 is deferred, but not to a named slice (F5).

## The first review's findings

**F1 (markers and indexes beyond the Rust integer types): resolved, by W17.** `SeqRef::batch_index` and `SeqRefProblem::NotEarlier::batch_index` are now `i64`. These tests cover it:
- `batch::tests` `REFERENCE_REFUSALS` refuses, as `invalid_request` and naming the field with the text "must be an integer from -9223372036854775808 to 9223372036854775807", a `marker` of `9223372036854775808`, `-9223372036854775809` or `99999999999999999999`, and a `batch_index` of `9223372036854775808`, `-9223372036854775809` or `18446744073709551616`. The rows for a non-integer value (`"1"`, `1.5`, `1e15`, `1000000000000000.0`, `[1]`, `true`, `0.0`, `"0"`, `[0]`, `false`) are kept.
- `given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` (`-1` and `i64::MIN`): the index decodes, then `validate_seq_refs` gives `NotEarlier` at the event's position. This is W17, and Go's `PrepareBatchEvent` (`internal/store/prepare_batch_event.go:27`, `batchIndex < 0 || batchIndex >= position`) refuses it the same way.
- `seq_ref::tests::given_a_marker_outside_the_range_...` already covers integer markers that fit 64 bits and fall outside [10^15, 2^53 - 1], including `i64::MAX` and `i64::MIN`.

The first review's probe batch (marker `5`, then `9223372036854775808`) now gives `invalid_request` on `events[1].seq_refs[1].marker`. W17 makes a value beyond 64 bits malformed, so this is the decided behaviour.

**F2 (repeated fields in responses): resolved, by W18.** All four response decoders read through `Fields::read_response`, and the objects nested inside a response are read the same way.
- `fields::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts_at_every_depth` covers the top level, a nested object and an array element. `given_a_request_with_a_field_written_twice_inside_an_object_then_it_is_refused_by_path` checks that W1 still holds for requests.
- `append::response_tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts` covers `seq` twice (the last wins, even when the first is out of range), `x` twice and a nested `y` twice. The `RESPONSE_REFUSALS` row `{"seq":7,"seq":0}` gives the range refusal, so only the last value is checked.
- `batch::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts` covers `seqs` and `x` twice, and the last `seqs` being out of range.
- `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes` covers `state`, `detail` inside `reasons[0]`, and `x`.
- `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes` covers `error` twice, `kind` and `message` twice inside it, and undefined `x` and `y` twice.

The first review listed tests that refused a defined field written twice in a response. They are removed or inverted. The refusals of an empty `state`, `condition` and `kind` are removed too, and the empty values are now asserted to decode, which follows W12 and section 10.

**F3 (the event object's sequence range): deferred, but not to a named slice.** See F5.

## Findings

**F4. W18 does not hold for the event object, and nothing tests or defers it (sections 2, 8, 9; W18).** The event object of section 8 is the body of the 200 response of `GET /v1/events/{seq}` (section 9). By section 2 and W18, a client must read a defined field written twice in it as its last value. The `MAPPING.md` row for section 8 maps the object to `gotoes::Event` "with the decoding rules of area A". Area A's row "decoding JSON with a field written twice" refuses such a field. The probe confirmed this:
- `{"metadata":{...},"data":{...}}` with `data` written twice gives `duplicate field `data``.
- The same with `metadata` written twice gives `duplicate field `metadata``.

(An undefined field written twice is ignored, and `metadata.seq` written twice decodes without error.) No Rust test asserts W18 for the event object. Neither the section 8 row nor the open-points list mentions W18 for it: note 4 of the list covers only "unknown fields in a response", and the section 8 row names only the absent field and `null`. This is the same gap as F3, for another rule. Fix: either test W18 for the event object in this slice, or extend the deferral (F5) to cover it.

**F5. The F3 deferral names no slice, and is not in the section 8 row.** Note 14 of "Open points of `PROTOCOL.md` (slice W1)" now says "the client slice checks `metadata.seq` there, and the server slice answers `internal` rather than issue a sequence above 2^53 - 1". Every other deferral in `MAPPING.md` names a slice ID (for example "slice E3" and "slice P4"). No slice is called "the client slice" or "the server slice": phase B of `PLAN.md` spreads client work over items 1 (append and query), 3 (streams) and 4 (`GetEventBySeq`). The rule is therefore deferred to no identifiable slice. The section 8 row, which is where a reader of the event object's mapping looks, still says nothing of the range check. Fix: give the deferral, covering the range (S5, W14) and W18 for the event object, in the section 8 row, and name the slice (or the `PLAN.md` phase B item) that does it for `GET /v1/events/{seq}` and for stream frames. Do the same for the server's `internal` answer (N3 of the first review).

## Lesser notes (not counted in the verdict)

- N1 (carried over). `{"seq":7.0}`, `{"seq":1e0}` and `{"seqs":[-0]}` are still refused. Section 2 says sequences in success responses are "JSON numbers holding integers". Whether `7.0` holds one is not settled for a response. The behaviour is stricter than the text and has no reference to test it against.
- N6. The commit message says `given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string` uses "escaped field names in the requests", but its JSON has no escapes. The probe showed that escaped names work: `{"seq":7}` decodes, and `data` next to `data` is refused as `data` written twice. No test asserts this.
- N7. The `source` of `golden/protocol_examples.json` still names gotoes-meta `0b2377b`. `095fe02` changes no example, so the content is right.
- N8 (area A, outside this slice). `metadata.seq` written twice decodes in `gotoes::Event`, while area A's row says a field written twice is refused. This seems to come from the buffering of `#[serde(remote = "Self")]`. Report it to the owner of area A.

## JSON examples (W15)

`golden/protocol_examples.json` still holds the ten examples of sections 4, 5, 8, 9 and 10. `095fe02` changes no example: its diff from `0b2377b` touches only section 2, section 5's two rules and section 12. `tests/examples.rs` passes. It pins the list, decodes and encodes each example, checks the status against the kind, and checks the stored data, now through `usize::try_from(batch_index)`. The section 6 query example is left out, as the commit message says, because the query options are not this slice's types.

## Rules and their tests

Only rows that changed since the first review are restated. All other rows of the first review's table stand as they were (ported), and their tests still pass.

| Rule (section / decision) | Status | Rust test |
|---|---|---|
| §2/W4/S7 response: undefined field ignored | ported | as before, plus the W18 tests below |
| §2/W18 response: undefined field written twice ignored | ported for `AppendResponse`, `BatchResponse`, `HealthResponse`, `ErrorBody`; missing for the event object (F4) | `append::response_tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts`, `batch::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts`, `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes`, `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes`, `fields::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts_at_every_depth` |
| §2/W18 response: defined field written twice read as its last value | ported for the four types; missing for the event object (F4) | same tests |
| §2/W1 request: field written twice refused, at any depth | ported | `given_a_field_written_twice_then_it_is_refused_by_name`, `fields::tests::given_a_request_with_a_field_written_twice_inside_an_object_then_it_is_refused_by_path`, batch element and reference rows |
| §2/S5/W14 client refuses a success sequence below 1 or above 2^53 - 1 | ported for the append responses; for the event object, deferred to an unnamed slice (F5) | `given_a_response_of_another_shape_or_out_of_range_then_it_is_refused_by_field`, `given_a_sequence_out_of_range_at_any_position_...`, `given_two_sequences_out_of_range_then_the_first_is_named` |
| §2 server answers `internal` rather than issue a sequence above 2^53 - 1 | deferred to "the server slice", no ID (F5, N3) | none |
| §5/W6/W17 `marker` or `batch_index` not an integer, or not fitting 64 signed bits: `invalid_request`, naming the field | ported | `batch::tests::given_a_wrong_field_in_a_reference_then_it_is_refused_with_its_path` (`REFERENCE_REFUSALS`) |
| §5/W17 negative `batch_index`: `invalid_seq_ref` | ported | `batch::tests::given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` |
| §5 marker outside [10^15, 2^53 - 1]: `invalid_seq_ref` | ported | `seq_ref::tests::given_a_marker_outside_the_range_then_the_batch_is_refused_with_the_events_position` |
| §5 `batch_index` own or later: `invalid_seq_ref` | ported | `seq_ref::tests::given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused` |
| §9/W12 `state`, `condition` are text, empty one kept | ported | `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes` |
| §10 a kind the client does not know (an empty one too) is kept | ported | `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes`, `given_a_kind_the_table_does_not_hold_...` |
| §8 event object | ported (example); W18 missing (F4); range deferred (F5) | `tests/examples.rs` |

## Values deferred to Go: checked against `d9c89c7`

The values are unchanged since the first review's table, and all match. `LEDGER.md` and `MAPPING.md` now name Go `d9c89c7` and gotoes-meta `095fe02` (N4 of the first review is resolved). The new W17 reference, Go's `PrepareBatchEvent` refusal of a negative index, is at `internal/store/prepare_batch_event.go:27`.

## Rust tests asserting behaviour the reference does not support

- `{"seq":7.0}` refused (`append/response_tests.rs`) and `{"seqs":[-0]}` refused (`batch/tests.rs`): N1, as before.
- Nothing else. The tests that the first review listed under F1 and F2 are gone or now assert W17 and W18.
