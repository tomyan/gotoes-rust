Commit: f2f778f8a21eac56a3cbd977b380a38ee8a4b603
Verdict: fail

# Fidelity review of slice W2

Base: 70acd17f9dfe228262cb94f9247f354d32679c90. Reference: `PROTOCOL.md` of gotoesdev/gotoes-meta at 2cb2da4896c14cccef84c498187bd1bf3776fce7, sections 2, 6 and 7, and Go at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`internal/store/store.go`, `query_options.go`, `filter_match.go`).

Go has no wire protocol, so the rows below are the rules of `PROTOCOL.md` sections 2, 6 and 7 that the slice covers, not Go test functions.

How this was checked: every source and test file of `crates/gotoes-protocol` at the commit was read, with `golden/protocol_query_examples.json` and the `MAPPING.md` rows the commit adds. The crate's tests were run in a separate target directory: 69 unit tests and 9 in `tests/public_api.rs`, all passing. A scratch program outside the repository printed the refusal messages `decode_query` gives, which is where the one failing row comes from.

## Why the verdict is fail

One rule is weakened. Nothing is missing.

**Section 2: a body not of the stated shape is refused "naming the field".** The sentence is: "A server must refuse a request body that is not one JSON value of the stated shape, or that has a field this document does not define, with 400 and kind `invalid_request`, naming the field."

- For an undefined field and a field written twice, the tests assert that the message holds the field's name (`field_name_tests.rs`).
- For a defined field with a value of the wrong type or range, `refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` (194 rows) asserts the kind and only that the message is not empty. The header of that file quotes "naming the field" as the rule it tests.
- The code does not name the field in those cases. Messages observed at the commit:
  - `{"options":{"since_sequence":"100"}}` gives `invalid type: string "100", expected i64 at line 1 column 34`
  - `{"options":{"from_interval_ms":-1}}` gives `invalid value: integer `-1`, expected u64 at line 1 column 33`
  - `{"filters":[{"owners":"a"}]}` gives `invalid type: string "a", expected a sequence at line 1 column 25`
  - `{"options":{"from_now":1}}` gives `invalid type: integer `1`, expected a boolean at line 1 column 24`
- Only the two refusals the crate words itself name the field (`options.latest_n must be from 1 to 100`, `options.from_time must be an RFC 3339 time in UTC ending Z`), and `shape_tests::given_a_refused_latest_n_or_from_time_then_the_message_names_the_field_and_the_value` asserts those.

The sentence can be read so that "naming the field" applies only to an undefined field. That reading is not recorded: it is not among the seventeen findings in `MAPPING.md`, and the `decode_query` row says "(named in the message)" for an undefined field and a duplicate and says nothing for a wrong type. Either the tests assert the field's name for every wrong-value row (which needs a code change, since the messages are serde's), or the narrow reading goes to the founder as a finding and the row becomes ported under it.

## Rules and their tests

Test names are relative to `crates/gotoes-protocol/src` unless a path is given.

### Section 2, conventions

| Rule | Status | Rust test, or reason |
|---|---|---|
| Paths begin `/v1`; unknown path is 404 `not_found` | outside the slice | HTTP and the server are not in W2 (launch instructions). No `MAPPING.md` row names it. |
| A body that is not one JSON value of the stated shape is refused with kind `invalid_request` | ported | `query::shape_tests::given_text_that_is_not_one_json_object_then_it_is_refused` (22 texts, both routes); `query::refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` (194 rows, both routes, kind asserted in `refused`); `given_a_wrong_value_beside_valid_fields_then_it_is_still_refused` |
| A body with a field the document does not define is refused with kind `invalid_request`, naming the field | ported | `query::field_name_tests::given_a_field_the_document_does_not_define_then_it_is_refused_and_named` (19 rows and one nested); `given_each_field_under_another_spelling_then_it_is_refused_and_named`; `tests/public_api.rs::given_only_public_items_then_a_shape_refusal_has_its_kind_and_message` |
| A wrong-shape value of a defined field is refused "naming the field" | **weakened** | See above: the 194-row test asserts a non-empty message, and the message does not hold the field's name. |
| The status 400 of the refusals | outside the slice | The crate holds no status. The documentation of `QueryDecodeError` states 400; no test can assert it until a server exists. |
| Sequences are JSON numbers holding integers | ported | `NOT_AN_INTEGER` rows of `refusal_tests` for `since_sequence`, `to_sequence`, `at_least_sequence` (strings, fractions, exponents, values outside 64 bits); `shape_tests::given_values_at_the_edges_of_each_field_then_they_decode` |
| Sequences are "from 1" | not applicable | `MAPPING.md`, finding 2: the three sequence options take any 64-bit integer, because `since_sequence: 0` and a negative `at_least_sequence` must reach the store. The tests assert the built behaviour (see "Assertions the reference does not support"). |
| A server must not issue a sequence above 2^53 − 1 | outside the slice | A rule on the server's appends. |
| Times are RFC 3339 in UTC with up to nanosecond precision, as Go's `time.Time` encodes | ported | `utc_time::tests` (all seven tests: the document's example, one to nine fraction digits, 33 refused texts, Go's trimmed fraction, another offset written in UTC, years 0 and 9999, outside those years); `NOT_A_TIME` rows of `refusal_tests`; `query::encode_tests::given_a_from_time_at_another_offset_when_encoded_then_it_is_written_in_utc` |
| Durations are integer milliseconds in fields ending `_ms` | ported | `query::encode_tests::given_an_interval_of_whole_milliseconds_when_encoded_then_it_is_written_as_their_count`; `given_an_interval_that_is_not_whole_milliseconds_when_encoded_then_it_is_refused`; `NOT_AN_INTERVAL` rows of `refusal_tests` |
| An absent optional field is not set | ported | `query::shape_tests::given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set` |
| A server must treat `null` as absent | ported | `query::refusal_tests::given_each_field_as_null_then_it_is_read_as_absent` (all 16 fields, both routes, and every field null at once) |
| An empty string where a non-empty one is required is refused | not applicable | `MAPPING.md`, finding 6: sections 6 and 7 name no string that must be non-empty. |

### Section 6, historical query

| Rule | Status | Rust test, or reason |
|---|---|---|
| The request object `{"filters": [...], "options": {...}}`, the document's example | ported | `query::example_tests::given_the_documents_query_bodies_then_each_decodes_and_encodes_to_the_same_json` (decodes to the stated filter and options, encodes to the same JSON value) |
| Filter fields `owners`, `namespace`, `aggregate_type`, `aggregate_ids`, `schema_types` under those names | ported | `query::encode_tests::given_every_field_set_when_encoded_then_each_is_under_the_documents_name`; `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |
| `owners`, `aggregate_ids`, `schema_types`: absent or empty is the same; `namespace`: absent or empty is the same | ported | `query::shape_tests::given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set` (second half); `query::encode_tests::given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out` |
| `aggregate_type`: absent, or equal to the event's (so `""` is not absent, as Go's `*string`) | ported | `query::encode_tests::given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out`; the round trip, with `aggregate_type: Some("")` |
| `owners` containing `*` is carried | ported | the round trip, with `owners: ["*"]` |
| Which events a filter matches (`MatchesFilter`) | not applicable | `MAPPING.md`, rows `store.MatchesFilter` and `store.MatchesFilters` (slice A3, `gotoes` crate). W2 carries the filter unchanged, which the round trip asserts. |
| Each option maps to the `QueryOptions` field of the same name | ported | `query::encode_tests::given_every_field_set_when_encoded_then_each_is_under_the_documents_name` (all nine names); `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos` (2560 combinations written, read back and compared); the round trip |
| The meaning of each option (exclusive, inclusive) | not applicable | `MAPPING.md`, area A rows for `QueryOptions` (slice A4) and the stores. |
| `latest_n` is an integer, 1 to 100 | ported | `NOT_A_LATEST_N` rows of `refusal_tests` (0, 101, 102, 1000, negatives, fractions); `shape_tests::given_values_at_the_edges_of_each_field_then_they_decode` and `given_the_longest_interval_and_the_earliest_time_then_they_decode` (1 and 100); `encode_tests::given_a_latest_n_outside_1_to_100_when_encoded_then_it_is_refused`; `table_tests::given_a_latest_n_of_zero_when_encoded_then_the_wire_cannot_express_it` |
| At most one start selector, and none with `latest_n` | ported | `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos`; `query::tests::given_options_the_store_refuses_on_either_route_when_decoded_then_the_message_is_the_stores` |
| A request `ValidateQueryOptions` would refuse has kind `invalid_query_options` with the store's message | ported | The same two tests: the kind and the exact text are asserted against Go's recorded text in `golden/query_options.json` and against literals for all four Go messages. Go's 512 cases with `LatestN` of 0 are not sent: `MAPPING.md`, finding 3. |
| The object has no `stream` field | ported | `query::encode_tests::given_a_live_query_when_encoded_then_the_text_is_that_of_the_historical_one`; `field_name_tests` rows `(Top, "stream")` and `(Options, "stream")`; `table_tests::carried_text` |
| A line is one JSON value on one line | ported | `line::tests::given_a_payload_holding_spaces_or_an_escaped_line_feed_when_written_then_it_is_one_line`; `given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused` |
| Each `event` line is `{"event": <event object>}` | ported | `line::tests::given_an_event_line_then_the_event_is_under_event_and_its_payload_is_kept_as_written`; `given_the_documents_example_lines_then_each_decodes_and_encodes_to_the_same_json`; `tests/public_api.rs::given_only_public_items_then_an_event_line_is_written_and_read` |
| The final line `{"done":true}` | ported | `line::tests::given_a_done_line_then_its_text_is_the_documents_and_it_decodes`; the example-lines test |
| The final line `{"error":{...}}` in the form of section 10 | ported | `line::tests::given_an_error_line_then_kind_and_message_are_named_and_the_rest_is_in_fields`; `given_an_error_body_with_no_other_field_then_it_is_kind_and_message_only`; the example-lines test |
| The last line is `done` or `error`; a response ending with neither was cut off, and a client must report it | not applicable | `MAPPING.md`, row `QueryLine`: "That a response ending with neither final line was cut off is the client's rule". The client is not in W2. |
| An error before the first event is an ordinary error response | outside the slice | Server. |
| `Content-Type: application/x-ndjson`; lines sent as the stream yields them; a client must not buffer the whole response | outside the slice | HTTP, server and client. |

### Section 7, live stream

| Rule | Status | Rust test, or reason |
|---|---|---|
| `query` is the URL-encoded JSON object of section 6 | ported | `parameter::tests` (all eleven tests); `query::example_tests::given_the_documents_query_parameters_then_each_decodes_and_encodes_to_the_same_value`; `tests/public_api.rs::given_only_public_items_then_a_live_query_crosses_the_wire_in_the_parameter` |
| The stream is `QueryEvents` with `Stream` set | ported | `query::tests::given_the_route_when_decoded_then_stream_is_what_the_route_says`; `shape_tests::given_flags_that_are_false_then_they_are_not_set` |
| `from_primary` and `at_least_sequence` are refused, as the store refuses them on a live query | ported | `query::tests::given_a_live_query_with_a_historical_only_option_when_decoded_then_the_stores_refusal_is_carried` (variant, kind and exact Go text; accepted on the historical route; `false` and `null` not refused); the table test over every combination with the stream bit |
| Resuming with `Last-Event-ID` | not applicable | `MAPPING.md`, row "section 7, `Last-Event-ID`", not yet mapped. |
| Response headers, event frames, heartbeat frames, `gotoes.stream_end`, when the server closes | outside the slice | Server. No `MAPPING.md` row names frames; `golden/protocol_query_examples.json` lists the two frame examples under `not_in_slice`. |
| The header `GoToES-Heartbeat-Ms` | ported | `stream::tests::given_the_heartbeat_header_then_its_name_is_the_documents` |
| No frame for three heartbeat intervals is a closed connection | ported (the number) | `stream::tests::given_a_silent_connection_then_three_heartbeat_intervals_close_it`. The behaviour is the client's: `MAPPING.md`, row "no frame for three heartbeat intervals". |
| Waits start at 100 ms and double to at most 5 s | ported (the numbers) | `stream::tests::given_the_reconnect_waits_then_they_start_at_100_ms_and_double_to_5_s`; `tests/public_api.rs::given_only_public_items_then_the_stream_numbers_are_the_documents`. The behaviour is the client's: `MAPPING.md`, row "starting at 100 ms and doubling to at most 5 s". |
| A client must reconnect, send `Last-Event-ID`, yield each event once, give up on a non-5xx error | outside the slice | Client. |

## Assertions the reference does not support

Each of these is asserted by a Rust test and is not stated by `PROTOCOL.md` or Go. All but the first are recorded as findings for the founder in `MAPPING.md`.

1. **A shape refusal is reported before the store's refusal, and this one is not a finding.** `query::shape_tests::given_a_shape_refusal_and_options_the_store_would_refuse_then_the_shape_is_reported` asserts that `{"options":{"since_sequence":1,"from_now":true,"latest_n":0}}` is `invalid_request`. Section 6 says a request `ValidateQueryOptions` would refuse is answered with `invalid_query_options` and the store's message, and Go refuses this one (two start selectors). The order is stated in the `QueryDecodeError` row of `MAPPING.md` but is not among the findings.
2. `latest_n` outside 1 to 100 is `invalid_request` (finding 3).
3. `since_sequence`, `to_sequence` and `at_least_sequence` accept 0, negatives and values above 2^53 − 1, against "integers from 1" (finding 2).
4. A `from_time` with a numeric offset, including `+00:00`, or a tenth fraction digit is refused; Go's decoder accepts all of them (finding 1).
5. A negative `from_interval_ms` is `invalid_request`, and any unsigned 64-bit count is accepted (finding 4).
6. `filters` and `options` may each be absent (finding 5).
7. A field written twice is refused; Go's decoder takes the last (finding 7).
8. A body that is `null`, and `null` as a list element, are refused (finding 8).
9. `+` in the parameter decodes to a space; the encoder writes `%20` and `%2B` (finding 9).
10. `QueryLine::to_line` refuses an event whose payload holds a line feed or carriage return between tokens (finding 12).
11. A response line with another field, `{"done":false}`, or a field twice is refused (finding 13).
12. `stream` and `disable_notifications` in the object are refused as undefined fields (finding 15 for `stream`; Go's `DisableNotifications` has no wire field in section 6).
13. `QueryEncodeError` and its three refusals (`encode_tests`): the document has no client-side refusal; they follow from the limits above (the `QueryEncodeError` row of `MAPPING.md`).

## Other observations

- Shape refusal messages are serde's and hold Rust names (`expected struct WireQuery`, `expected i64`, `expected u32`). No test fixes their text, so nothing here is weakened by it, but a remote caller sees them.
- `given_each_field_with_a_value_it_accepts_then_the_query_decodes` asserts only that the result differs from the absent case. The value each field decodes to is asserted elsewhere (the round trip, the table test and the two edge tests), so this is not a gap.
- The rows marked "outside the slice" have no `MAPPING.md` row apart from `Last-Event-ID` and the filter limits. They are left out on the launch instructions, not on a mapping row.
