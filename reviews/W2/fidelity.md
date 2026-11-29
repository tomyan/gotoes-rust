Commit: fa2e6d4248c5985cc4daf8c26679d51d3e364255
Verdict: pass

# Fidelity review of slice W2

Base: 70acd17f9dfe228262cb94f9247f354d32679c90. Reference: `PROTOCOL.md` of gotoesdev/gotoes-meta at 2cb2da4896c14cccef84c498187bd1bf3776fce7, sections 2, 6 and 7, and Go at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`internal/store/store.go`, `query_options.go`, `filter_match.go`).

Go has no wire protocol, so the rows below are the rules of `PROTOCOL.md` sections 2, 6 and 7 that the slice covers, not Go test functions.

This replaces the report on f2f778f8a21eac56a3cbd977b380a38ee8a4b603, whose verdict was fail.

How this was checked, in a separate worktree of the commit with its own target directory:

- Every source and test file of `crates/gotoes-protocol` was read, with `golden/protocol_query_examples.json`, the area B rows and findings of `MAPPING.md`, and the diff from f2f778f.
- `cargo test -p gotoes-protocol` was run: 77 unit tests and 9 in `tests/public_api.rs`, all passing, none ignored.
- The lines removed from the test files since f2f778f were read. Each removed assertion is replaced by a stricter one (listed below); no row of a table was removed.
- A scratch program outside the repository printed what `decode_query` answers for 14 bodies that are not rows of the tests, on both routes. Every refusal of a field's value began with the names of the fields down to it.
- The four refusal texts the tests hold as literals were compared with `internal/store/query_options.go` at the Go commit and with the `errors` list of `golden/query_options.json`. They are the same, and `golden/SOURCE` names the Go commit.

## What the earlier report found, at this commit

| Earlier finding | At fa2e6d4 |
|---|---|
| **Weakened:** section 2, a wrong value of a defined field is refused "naming the field". The 194-row test asserted only a non-empty message, and the messages did not hold the field's name. | **Fixed.** `decode.rs` now puts the names of the fields down to the value at the start of the message (`options: since_sequence: ...`, `filters: owners: ...`). `refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` asserts for every row that the message starts with that path; the table has 208 rows (14 added, none removed). `given_a_wrong_value_beside_valid_fields_then_it_is_still_refused` asserts the same with a valid field before and after. `shape_tests::given_a_value_of_the_wrong_type_then_the_message_names_the_field_and_what_was_expected` fixes eight whole messages. |
| Unsupported assertion not recorded as a finding: a shape refusal is reported before the store's refusal. | **Recorded.** `MAPPING.md`, finding 18. |
| Observation: shape refusal messages are serde's and hold Rust type names. | **Recorded.** `MAPPING.md`, finding 20. The tests now fix some of that text (see "Assertions the reference does not support", item 14). |

Assertions replaced since f2f778f:

- `assert!(!message.is_empty())` in the 194-row test: replaced by the starts-with-path assertion over 208 rows.
- `refused(...)` with its result unused in the beside-valid-fields test: the result is now checked for the path.
- `line::tests::given_another_field_when_decoded_then_the_refusal_names_it`: removed; its case is the first row of `REFUSALS` in `given_a_refused_line_then_the_message_says_why`, with the reversed order added.
- The three literal messages for `latest_n` and `from_time` in `shape_tests`: changed to the new wording, still compared whole.

## Rules and their tests

Test names are relative to `crates/gotoes-protocol/src` unless a path is given. Nothing is missing and nothing is weakened.

### Section 2, conventions

| Rule | Status | Rust test, or reason |
|---|---|---|
| A body that is not one JSON value of the stated shape is refused with kind `invalid_request` | ported | `query::shape_tests::given_text_that_is_not_one_json_object_then_it_is_refused` (22 texts, both routes, the variant asserted); `query::refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` (208 rows, both routes; `refused` asserts the variant and that `kind()` is `invalid_request`); `given_a_wrong_value_beside_valid_fields_then_it_is_still_refused` |
| A body with a field the document does not define is refused with kind `invalid_request`, naming the field | ported | `query::field_name_tests::given_a_field_the_document_does_not_define_then_it_is_refused_and_named` (19 rows and one nested); `given_each_field_under_another_spelling_then_it_is_refused_and_named` (more than 100 rows, alone and beside the right spelling); `tests/public_api.rs::given_only_public_items_then_a_shape_refusal_has_its_kind_and_message` |
| A wrong-shape value of a defined field is refused "naming the field" | ported | The three tests named in the table above: the path of field names is asserted at the start of the message for all 208 rows, and eight messages are compared whole. |
| Bodies are JSON in UTF-8 | ported | `shape_tests::given_text_that_is_not_one_json_object_then_it_is_refused` (a byte that is not UTF-8, a lone surrogate escape, a byte order mark); `parameter::tests::given_bytes_that_are_not_utf8_when_decoded_then_it_is_refused` |
| Sequences are JSON numbers holding integers | ported | `NOT_AN_INTEGER` rows of `refusal_tests` for `since_sequence`, `to_sequence`, `at_least_sequence` (strings, fractions, exponents, values outside 64 bits); `shape_tests::given_values_at_the_edges_of_each_field_then_they_decode` |
| Sequences are "from 1" | not applicable | `MAPPING.md`, area B, finding 2: the three sequence options take any 64-bit integer, because `since_sequence: 0` and a negative `at_least_sequence` must reach the store. |
| Times are RFC 3339 in UTC with up to nanosecond precision, as Go's `time.Time` encodes | ported | `utc_time::tests` (all seven tests: the document's example, one to nine fraction digits, 36 refused texts, Go's trimmed fraction, another offset written in UTC, years 0 and 9999, outside those years); `NOT_A_TIME` rows of `refusal_tests`; `query::encode_tests::given_a_from_time_at_another_offset_when_encoded_then_it_is_written_in_utc`; `given_a_from_time_to_the_nanosecond_when_encoded_then_every_digit_is_written_and_read` |
| Durations are integer milliseconds in fields ending `_ms` | ported | `query::encode_tests::given_an_interval_of_whole_milliseconds_when_encoded_then_it_is_written_as_their_count`; `given_an_interval_that_is_not_whole_milliseconds_when_encoded_then_it_is_refused`; `NOT_AN_INTERVAL` rows of `refusal_tests`; `shape_tests::given_the_longest_interval_and_the_earliest_time_then_they_decode` |
| An absent optional field is not set | ported | `query::shape_tests::given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set`; `given_a_query_without_options_on_the_stream_route_then_it_is_live` |
| A server must treat `null` as absent | ported | `query::refusal_tests::given_each_field_as_null_then_it_is_read_as_absent` (all 16 fields, both routes, and every field null at once, compared with the absent case and with a literal) |
| An empty string where a non-empty one is required is refused | not applicable | `MAPPING.md`, area B, finding 6: sections 6 and 7 name no string that must be non-empty. |

### Section 6, historical query

| Rule | Status | Rust test, or reason |
|---|---|---|
| The request object `{"filters": [...], "options": {...}}`, the document's example | ported | `query::example_tests::given_the_documents_query_bodies_then_each_decodes_and_encodes_to_the_same_json` (decodes to the stated filter and options, encodes to the same JSON value) |
| Filter fields `owners`, `namespace`, `aggregate_type`, `aggregate_ids`, `schema_types` under those names | ported | `query::encode_tests::given_every_field_set_when_encoded_then_each_is_under_the_documents_name`; `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |
| No filters is carried as no filters | ported | The round trip, with an empty list; `shape_tests::given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set` |
| `owners`, `aggregate_ids`, `schema_types`: absent or empty is the same; `namespace`: absent or empty is the same | ported | `query::shape_tests::given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set` (second half); `query::encode_tests::given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out` |
| `aggregate_type`: absent, or equal to the event's (so `""` is not absent, as Go's `*string`) | ported | `query::encode_tests::given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out`; the round trip, with `aggregate_type: Some("")` |
| `owners` containing `*` is carried | ported | The round trip, with `owners: ["*"]` |
| Which events a filter matches (`MatchesFilter`) | not applicable | `MAPPING.md`, area A, rows `store.MatchesFilter` and `store.MatchesFilters` (`gotoes` crate). W2 carries the filter unchanged, which the round trip asserts. |
| Each option maps to the `QueryOptions` field of the same name, with the type the table gives | ported | `query::encode_tests::given_every_field_set_when_encoded_then_each_is_under_the_documents_name` (all nine names); `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos` (2560 combinations written, read back and compared); the round trip; the type of each in the rows of `refusal_tests` |
| The meaning of each option (exclusive, inclusive) | not applicable | `MAPPING.md`, area A, the rows for `QueryOptions` and the stores. |
| `latest_n` is an integer, 1 to 100 | ported | `NOT_A_LATEST_N` rows of `refusal_tests` (0, 101, 102, 1000, negatives, fractions, values above 32 bits); `shape_tests::given_values_at_the_edges_of_each_field_then_they_decode` and `given_the_longest_interval_and_the_earliest_time_then_they_decode` (1 and 100); `given_a_refused_latest_n_or_from_time_then_the_message_names_the_field_and_the_value`; `encode_tests::given_a_latest_n_outside_1_to_100_when_encoded_then_it_is_refused`; `table_tests::given_a_latest_n_of_zero_when_encoded_then_the_wire_cannot_express_it` |
| At most one start selector, and none with `latest_n` | ported | `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos`; `query::tests::given_options_the_store_refuses_on_either_route_when_decoded_then_the_message_is_the_stores` |
| A request `ValidateQueryOptions` would refuse has kind `invalid_query_options` with the store's message | ported | The same two tests, and `tests/public_api.rs::given_only_public_items_then_an_options_refusal_has_its_kind_and_the_stores_message`: the kind and the whole text are asserted against Go's recorded text in `golden/query_options.json` and against literals for all four Go messages. Go's 512 cases with `LatestN` of 0 are not sent: `MAPPING.md`, area B, finding 3; the second table test asserts that each of the 512 is refused when encoded. |
| The object has no `stream` field | ported | `query::encode_tests::given_a_live_query_when_encoded_then_the_text_is_that_of_the_historical_one`; `field_name_tests` rows `(Top, "stream")` and `(Options, "stream")`; `table_tests::carried_text` |
| A line is one JSON value on one line | ported | `line::tests::given_a_payload_holding_spaces_or_an_escaped_line_feed_when_written_then_it_is_one_line`; `given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused` (nine payloads) |
| Each `event` line is `{"event": <event object>}`, the payload as stored | ported | `line::tests::given_an_event_line_then_the_event_is_under_event_and_its_payload_is_kept_as_written`; `given_the_documents_example_lines_then_each_decodes_and_encodes_to_the_same_json`; `tests/public_api.rs::given_only_public_items_then_an_event_line_is_written_and_read` |
| The final line `{"done":true}` | ported | `line::tests::given_a_done_line_then_its_text_is_the_documents_and_it_decodes`; the example-lines test; `tests/public_api.rs::given_only_public_items_then_a_done_line_is_written_and_read` |
| The final line `{"error":{...}}` in the form of section 10 | ported | `line::tests::given_an_error_line_then_kind_and_message_are_named_and_the_rest_is_in_fields`; `given_an_error_body_with_no_other_field_then_it_is_kind_and_message_only`; `given_an_error_field_that_is_null_then_it_is_kept_when_read_and_written`; the example-lines test; `tests/public_api.rs::given_only_public_items_then_an_error_line_is_written_and_read` |
| The last line is `done` or `error`; a response ending with neither was cut off, and a client must report it | not applicable | `MAPPING.md`, area B, row "section 6, the lines of the response": "That a response ending with neither final line was cut off is the client's rule". The client is not in W2. |

### Section 7, live stream

| Rule | Status | Rust test, or reason |
|---|---|---|
| `query` is the URL-encoded JSON object of section 6 | ported | `parameter::tests` (all twelve tests); `query::example_tests::given_the_documents_query_parameters_then_each_decodes_and_encodes_to_the_same_value`; `tests/public_api.rs::given_only_public_items_then_a_live_query_crosses_the_wire_in_the_parameter` |
| The stream is `QueryEvents` with `Stream` set | ported | `query::tests::given_the_route_when_decoded_then_stream_is_what_the_route_says`; `shape_tests::given_a_query_without_options_on_the_stream_route_then_it_is_live`; `given_flags_that_are_false_then_they_are_not_set` |
| `from_primary` and `at_least_sequence` are refused, as the store refuses them on a live query | ported | `query::tests::given_a_live_query_with_a_historical_only_option_when_decoded_then_the_stores_refusal_is_carried` (variant, kind and the whole Go text; accepted on the historical route; `false` and `null` not refused); the table test over every combination with the stream bit |
| Resuming with `Last-Event-ID` | not applicable | `MAPPING.md`, area B, row "section 7, `Last-Event-ID`", not yet mapped. |
| The header `GoToES-Heartbeat-Ms` | ported | `stream::tests::given_the_heartbeat_header_then_its_name_is_the_documents` |
| No frame for three heartbeat intervals is a closed connection | ported (the number) | `stream::tests::given_a_silent_connection_then_three_heartbeat_intervals_close_it`. The behaviour is the client's: `MAPPING.md`, area B, row "no frame for three heartbeat intervals". |
| Waits start at 100 ms and double to at most 5 s | ported (the numbers) | `stream::tests::given_the_reconnect_waits_then_they_start_at_100_ms_and_double_to_5_s`; `tests/public_api.rs::given_only_public_items_then_the_stream_numbers_are_the_documents`. The behaviour is the client's: `MAPPING.md`, area B, row "starting at 100 ms and doubling to at most 5 s". |

### Rules of sections 2, 6 and 7 the slice does not cover

These are not rows of the review: the launch instructions put HTTP, a server and a client outside W2. They are listed so that a later slice can find them. None has a `MAPPING.md` row except the filter limits (area B, "sections 3 and 11", not yet mapped).

- Section 2: paths begin `/v1` and an unknown path is 404 `not_found`; the status 400 of the refusals (the documentation of `QueryDecodeError` states it, and the crate holds no status); a server must not issue a sequence above 2^53 − 1.
- Section 6: `Content-Type: application/x-ndjson`; lines sent as the store's stream yields them; an error before the first event is an ordinary error response; a client must not buffer the whole response.
- Section 7: response headers, event frames, heartbeat frames, `gotoes.stream_end`, when the server closes; a client must reconnect, send `Last-Event-ID`, yield each event once and give up on an error response that is not 5xx. `golden/protocol_query_examples.json` lists the two frame examples under `not_in_slice`.

## Assertions the reference does not support

Each of these is asserted by a Rust test and is not stated by `PROTOCOL.md` or Go. Items 1 to 14 are recorded as findings for the founder in `MAPPING.md`, area B; items 15 to 17 are recorded only in a row's notes or not at all. None is a lost or weakened rule, so none changes the verdict.

1. A `from_time` with a numeric offset, including `+00:00`, a tenth fraction digit, a 60th second, or a date that does not exist is refused; Go's decoder accepts the first two (finding 1).
2. `since_sequence`, `to_sequence` and `at_least_sequence` accept 0, negatives and values above 2^53 − 1, against "integers from 1"; `-0` is refused, which Go's decoder accepts (finding 2).
3. `latest_n` outside 1 to 100 is `invalid_request` (finding 3).
4. A negative `from_interval_ms` is `invalid_request`, and any unsigned 64-bit count is accepted (finding 4).
5. `filters` and `options` may each be absent (finding 5).
6. A field written twice in a request is refused; Go's decoder takes the last (finding 7).
7. A body that is `null`, and `null` as a list element, are refused (finding 8).
8. `+` in the parameter decodes to a space; the encoder writes `%20` and `%2B` (finding 9).
9. `QueryLine::to_line` refuses an event whose payload holds a line feed or carriage return between tokens (finding 12).
10. A response line with another field, `{"done":false}`, or two of the three fields is refused (finding 13).
11. `stream` in the object is refused as an undefined field (finding 15).
12. `null` for `event`, `done` or `error` in a response line is refused (finding 17).
13. A request wrong in shape and in its options is answered `invalid_request`: `query::shape_tests::given_a_shape_refusal_and_options_the_store_would_refuse_then_the_shape_is_reported` (finding 18).
14. The whole text of eight shape refusals, including `serde_json`'s wording, its Rust type names (`expected i64`) and its line and column: `shape_tests::given_a_value_of_the_wrong_type_then_the_message_names_the_field_and_what_was_expected` (finding 20). A change of `serde_json`'s wording fails this test without any change in behaviour.
15. A field written twice in an error body, in the body or in any object inside it, is refused (`line::tests` rows of `NOT_LINES` and `REFUSALS`; `strict_value::tests`). Recorded in the `LineErrorBody` row of `MAPPING.md`; findings 7 and 13 do not name the error body.
16. `QueryEncodeError` and its three refusals, and the order in which they are reported (`encode_tests`): the document has no client-side refusal. Recorded in the `QueryEncodeError` row of `MAPPING.md`, as following from the limits above.
17. `disable_notifications` in the object is refused as an undefined field (`field_name_tests`). Section 6 gives Go's `DisableNotifications` no wire field, so this follows from the undefined-field rule; no row or finding names it.

## Other observations

- `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused` asserts for its 54 rows only that decoding fails. No rule of `PROTOCOL.md` states what a client refuses in a line, so there is no reference text to compare with; `given_a_refused_line_then_the_message_says_why` fixes how the message begins for 15 of the cases.
- `query::refusal_tests::given_each_field_with_a_value_it_accepts_then_the_query_decodes` asserts only that the result differs from the absent case. The value each field decodes to is asserted elsewhere (the round trip, the table test and the two edge tests), so this is not a gap.
- The stream parameter example in `golden/protocol_query_examples.json` is not a text of the document: section 7 writes `query=<JSON>` and gives no value. The file says so and says how the value was made. `example_tests` asserts that `encode_query` followed by `encode_query_parameter` gives that text, which holds only while `encode_query` writes object keys in sorted order.
- The messages of the store's refusals name Go identifiers (`QueryOptions.FromPrimary`, `Stream`), not wire field names. The tests assert Go's text, as section 6 requires (finding 14).
