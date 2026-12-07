Commit: 5f67c5e5722751599969ac3adfbd671bcf1af40d
Verdict: fail

# Test adversary, slice B5, round 1

Base 4937d00. The slice adds only tests: the protocol suite
(`crates/gotoes-server/tests/protocol/`) and the client contract runs
(`crates/gotoes-client/tests/contracts/`). The behaviour under test is the
existing library code of the server's routes and frames, of the client, and
of `gotoes-protocol` as both use it. Each wrong implementation below was
applied alone to a worktree at the reviewed commit and run with
`CARGO_BUILD_JOBS=4 timeout 400 cargo nextest run -p gotoes-server -p gotoes-client --no-fail-fast`.
For edits to `gotoes-protocol`, `-p gotoes-protocol` was added when the two
crates' tests let the edit through, because that crate's own older tests
count as refusing it.

46 attempts: 45 refused, 1 passed (class (a)).

## The survivor

### s22: the stream route's refusal of a malformed `query` does not name the field (class (a))

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -139,7 +139,7 @@ fn read_request(
     let json = parameter(query_string, "query")?
         .ok_or_else(|| refused("the request has no `query` parameter"))?;
     let request: QueryRequest = serde_json::from_slice(&json)
-        .map_err(|error| ErrorBody::new(ErrorKind::InvalidRequest, error.to_string()))?;
+        .map_err(|_e| ErrorBody::new(ErrorKind::InvalidRequest, "the query parameter is malformed"))?;
```

Result: 433 tests run, 433 passed.

The same edit on the body routes (s21 below) is refused by the protocol
suite and by older unit tests; on the stream route nothing checks the
message. `refused_streams` in `tests/protocol/streams.rs` checks only
the kind for `{"carriers": []}`. `integers_written_otherwise` in
`tests/protocol/conventions.rs` checks naming on `POST /v1/events/query`
only. No test in `routes/stream/request_tests.rs` checks that the message
names a field. PROTOCOL.md section 2's integer rule ("a request that holds
one in an integer field ... naming the field") covers every request, and
section 7's `query` is section 6's object. A client whose JSON encoder writes
`since_sequence` as `7.0` meets this rule. The mistake is easy to make
without meaning to: a generic message written where a parameter is read,
not a body.

Test needed: in the protocol suite, `GET /v1/events/stream?query=` with
`{"carriers": []}` is refused naming `carriers`, and with
`{"options": {"since_sequence": 7.0}}` (also `1e0`, `-0`) is refused naming
`since_sequence`. For example, run `names_field` on the responses
`refused_streams` already reads, and add a stream case to
`integers_written_otherwise`.

## Refused attempts

Each line gives the wrong implementation (diff in prose; every one is a
single edit) and one or two of the tests that refused it.

Server (`crates/gotoes-server/src`):

- s01: `X-Accel-Buffering` header not set on the stream. Refused by
  `routes::stream::frames_tests::given_a_stored_event_then_the_frames_and_headers_are_the_protocols`,
  `protocol streams::given_a_stream_then_the_start_frame_comes_first_and_each_event_frame_in_order`.
- s02: `Cache-Control: no-cache` in place of `no-cache, no-transform`. Refused by the same two tests.
- s03: `STREAM_END_FRAME` written with `data: null`. Refused by
  `frames_tests::given_a_to_sequence_when_it_is_reached_then_stream_end_is_sent_and_the_body_ends`,
  `protocol streams::given_a_to_sequence_then_the_stream_ends_with_gotoes_stream_end`.
- s04: start frame always `id: 0`. Refused by
  `request_tests::given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence`
  and others.
- s05: `method_not_allowed_fallback(not_found)` removed (axum's 405 with no body). Refused by
  `append_tests::given_an_unknown_path_or_another_method_then_it_is_not_found`,
  `protocol conventions::given_a_method_a_path_does_not_serve_then_the_answer_has_the_error_body`.
- s06: stream route queries the store with no filters. Refused by
  `contracts suites::given_the_stream_ordering_contract_then_the_client_keeps_it`,
  `frames_tests::given_to_sequence_held_by_an_event_the_query_does_not_match_then_the_stream_stays_open`.
- s07: `position` sent on the single append's 409 (the `.filter(|_| batch)` dropped). Refused by
  `error_body_tests::given_an_existing_event_then_its_sequence_is_sent_and_its_position_only_on_a_batch`.
- s08: batch limit compared with `>=`. Refused by
  `batch_tests::given_more_events_than_the_limit_then_it_is_invalid_request_and_the_limit_itself_is_accepted`.
- s09: wait answers 200 in place of 204. Refused by
  `wait_tests::given_an_appended_sequence_then_it_is_204_with_no_body`,
  `protocol reads::given_a_visible_sequence_then_the_wait_is_204`.
- s10: query answered with `application/json` in place of `application/x-ndjson`. Refused by
  `contracts all_stores::given_five_events_of_a_namespace_on_every_store_then_a_query_returns_them_in_order`
  and every contract suite that queries.
- s11: health `degraded` answered 503. Refused by `health_tests::given_each_state_then_the_status_is_200_or_503`.
- s12: a store error as the query's first item written as a 200 with an error line. Refused by
  `query_tests::given_an_error_as_the_first_item_then_it_is_an_error_response`,
  `protocol queries::given_a_query_the_store_refuses_then_it_is_an_error_response`.
- s13: JSON responses sent without `Content-Type`. Refused by many `append_tests`.
- s14: wait ignores `timeout_ms`. Refused by `wait_tests::given_a_timeout_above_the_cap_then_the_wait_is_the_cap` and others.
- s15: `GoToES-Heartbeat-Ms` written in whole seconds. Refused by
  `frames_tests::the_heartbeat_header_is_whole_milliseconds_rounded_up`,
  `protocol streams::given_an_idle_stream_then_a_heartbeat_comes_within_three_intervals`.
- s16: the start frame's first-event lookup made without the filters. Refused by
  `start_tests::given_a_start_time_then_the_stream_starts_below_the_first_event_selected`.
- s17: `not_found` written with an empty message. Refused only by the new suite:
  `protocol conventions::given_an_unknown_path_then_it_is_404_not_found`,
  `protocol conventions::given_a_method_a_path_does_not_serve_then_the_answer_has_the_error_body`.
- s18: `GET /v1/events/0` answered `invalid_request` in place of `event_not_found`. Refused by
  `read_tests::given_a_sequence_below_one_then_it_is_not_found_without_asking_the_store`.
- s19: `StoreNotStarted` mapped to wire kind `store_closed`. Refused by
  `contracts lifecycle::given_the_store_lifecycle_contract_then_the_client_fails_only_where_the_wire_has_no_stream_closed`,
  `error_body_tests::given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it`.
- s20: `sequence_not_committed.highest` always 0. Refused by
  `error_body_detail_tests::given_a_sequence_not_committed_then_both_sequences_are_sent_and_none_is_0`.
- s21: body routes refuse with a generic message that names no field. Refused by
  `append_tests::given_a_body_the_section_refuses_then_it_is_invalid_request_naming_the_field`,
  `protocol conventions::given_an_undefined_or_repeated_field_then_it_is_refused_naming_it`.

`gotoes-protocol` (`crates/gotoes-protocol/src/error_body/kind.rs`):

- p01: `wait_timeout` given status 504. Refused by `wait_tests::given_a_timeout_above_the_cap_then_the_wait_is_the_cap` and others.
- p02: `store_read_only` given status 409. Passed `-p gotoes-server -p gotoes-client`; refused by
  `gotoes-protocol error_body::tests::given_the_table_of_section_10_then_each_kind_has_its_name_and_status`.
  The memory store never reports a read-only store, so neither new suite reaches this row.
- p03: `body_too_large` given status 400. Refused by `append_tests::given_a_body_longer_than_the_limit_then_it_is_body_too_large`.
- p04: `reserved_key` mapped to `StoreErrorKind::Other`. Refused by
  `client errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for`.

Client (`crates/gotoes-client/src`):

- c01, c02, c03: the filter's `aggregate_ids`, `owners` or `schema_types` dropped from the wire. Refused by
  `client query_request::given_each_field_of_a_filter_then_it_is_written_as_section_6_names_it`;
  c02 also by `contracts suites::given_the_latest_schema_type_contract_then_the_client_keeps_it`.
- c04: `to_sequence` dropped. Refused by `client live::given_filters_and_a_start_then_the_query_parameter_is_section_6s_object`,
  `contracts suites::given_the_start_position_contract_then_the_client_keeps_it`.
- c05, c06: `from_primary` or `at_least_sequence` dropped. Refused by
  `client query_request::given_a_historical_read_from_the_primary_at_least_a_sequence_then_both_are_written`.
- c07: `existing_seq` of `idempotency_conflict` returns `None`. Refused by
  `client append::given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence`.
- c08: `conflict_reason` returns `None`. Refused by `client details::given_a_conflict_then_its_reason_and_position_are_given`,
  `contracts suites::given_the_seq_ref_encoding_contract_then_the_client_keeps_it`.
- c09: `batch_position` of `idempotency_conflict` returns `None`. Refused by
  `client details::given_each_kind_with_a_position_then_it_is_the_batch_position`.
- c10: the error's kind taken from a 404 status, not the body. Refused by
  `client errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for`.
- c11: the erasure dropped from an append. Refused by
  `contracts suites::given_the_time_erasure_contract_then_the_client_keeps_it` and client append tests.
- c12: an event frame whose id equals the last id accepted (`<` for `<=`). Refused by
  `client live::given_an_event_not_above_the_last_id_then_it_is_a_response_error`.
- c13: an unknown control frame ends the stream. Refused by
  `client live::given_a_control_frame_of_another_name_and_other_fields_then_they_are_skipped`.
- c14: `Last-Event-ID` not sent on a reconnect. Refused by
  `client live::given_a_connection_that_closes_then_the_client_reconnects_from_the_last_id`.
- c15: `from_interval_ms` rounded down. Refused by
  `query::tests::given_intervals_then_each_is_whole_milliseconds_rounded_up_at_most_i64_max`.
- c16: the stream position left without the event's sequence. Refused by
  `client query::given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields`.
- c17: a historical line ends the stream on any `done` value. Refused by
  `client query::given_lines_that_are_not_of_section_6_then_each_is_a_response_error`.
- c18: a resumed start frame below the id sent accepted. Refused by
  `client live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error`.

## Class (c) variants that passed

None.

## Note

In the run for p02 with `-p gotoes-protocol` (600 tests, more load),
`gotoes-client::client retry::given_no_server_until_later_then_the_request_is_sent_once_it_listens`
failed as well. The edit (a status in `gotoes-protocol`) does not touch what
that test exercises, so the test looks timing-sensitive under load. Recorded
for the founder; it does not bear on the verdict.
