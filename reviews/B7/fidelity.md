Commit: e145133e2fcbfff739ec26435780e626dbe9e61a
Verdict: pass

# Fidelity review, slice B7 (start frame with an empty `id`)

Base 741cdd34324dc2ecaa9c5249f1981418e47baa53. Go reference `/home/user/gotoes` at d9c89c7. Protocol text: gotoes-meta `PROTOCOL.md` section 7 at 091048a.

Go has no test of the start frame. Go's `sse` handler writes none, and `internal/eventclient` is a long-poll client. So no Go test covers what this slice changes. The check here is that the Rust ports of Go's `sse` tests about resuming and the first frames are unchanged and still pass, and that every new test is backed by section 7.

Tests run, all passing at e145133:
- `cargo nextest run -p gotoes-server -E 'test(/start|resume|last_event_id|precedence|unstarted|heartbeat/)'`: 58 passed.
- `cargo nextest run -p gotoes-client -E 'test(/frame|empty_start|live_timing|start/)'`: 50 passed.

The PostgreSQL test in `served_start_tests.rs` was read but not run, because it needs a database.

## Go tests bearing on resume and the first frames

| Go test (file) | Case | Status | Rust test | Changed by the diff? |
|---|---|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` (`sse/handler_resume_test.go`) | SinceSequence | ported | `routes/stream/request_tests.rs::given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it` | no |
| same | FromNow | ported | same | no |
| same | FromTime | ported | same. It still asserts start frame `id: 1`, then `id: 3`, and one query `AfterSeq(1)`. The new `starts_at_sequence` runs on the options after `Last-Event-ID` has replaced the start, so the resume still sends the sequence. | no |
| same | FromInterval | ported | same, as for FromTime | no |
| same | FromLatestSchemaType | ported | same, as for FromTime | no |
| same | LatestN | ported | same | no |
| same | FromNow with a ToSequence upper bound | ported | same (`to_seq == Some(1000)`) | no |
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/request_tests.rs::given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence` | no |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_idle_stream_when_the_heartbeat_elapses_then_a_comment_frame_is_sent`; `frame/tests.rs` (heartbeat frame) | no |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_open_stream_when_an_event_is_appended_then_it_is_delivered`; `frame/tests.rs` | no |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_open_stream_when_the_response_is_dropped_then_the_stores_stream_is_dropped` | no |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_a_stored_event_then_the_frames_and_headers_are_the_protocols`; `frame/tests.rs` | no |
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` (`sse/handler_unstarted_store_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends`; `routes/stream/close_reason_tests.rs::given_an_unstarted_store_then_the_connection_closes_as_stream_error`; `tests/stream/live.rs::given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect` | no. The only change in `close_reason_tests.rs` is the type in `given_frames_when_polled_then_each_is_handed_over_whole`: the opening is now `Ok((StartFrame::After(None), events))` instead of `Ok((None, events))`. It is the same start, and the test's assertions are unchanged. |
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` (`sse/handler_authorisation_test.go`) | - | ported | `resume/tests.rs::given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text`; `routes/stream/request_tests.rs::given_an_invalid_last_event_id_then_it_is_refused_before_any_query`; `routes/stream/authorised_tests.rs::given_an_invalid_last_event_id_when_a_caller_connects_then_it_is_refused_before_a_query` | no |

There are no `sse/*last_event*` test files. `sse/handler_test.go` does not exist at d9c89c7. Its tests are the `handler_*_test.go` files covered above. The rest of `handler_authorisation_test.go` and `handler_hardening_test.go` does not touch the start frame or resuming before the first event, and the diff does not touch their Rust ports (slice C3).

Missing: none. Weakened: none.

## Ported or earlier tests whose assertions the diff changed

These are changes of expectation that founder decision 78 and section 7 require. None is a weakening. Each still compares exact bytes or values.

- `crates/gotoes-server/src/routes/stream/start_tests.rs`:
  - `given_a_start_time_then_the_start_frame_has_an_empty_id_and_the_stream_delivers_from_the_time` (renamed). For `from_time` in the past, `from_interval_ms` and `from_time` in the future, it compares the frame exactly with `"id:\n\n"` instead of `"id: 0\n\n"`. It still asserts the next frame is `id: 2` and that 3 queries were made. Section 7 requires this change ("the `id:` line has an empty value").
  - `given_from_latest_schema_type_then_the_start_frame_has_an_empty_id_and_the_stream_delivers_from_its_newest_event` (renamed). The same exact comparison with `"id:\n\n"`, and the rest is unchanged.
  - These tests were "New" tests, not ports of Go tests: Go writes no start frame.
- `crates/gotoes-client/src/stream/frame/tests.rs`:
  - `Frame::Start(n)` became `Frame::Start(Some(n))` in three tests. The values are the same.
  - In `given_frames_of_no_form_then_each_is_malformed`, the last case was `id\n\n` (expected malformed, empty id). It is now `id:  \n\n` (two spaces, so the value is `" "`), still expected malformed with the exact message. An empty id is now valid under decision 78. The test still has five malformed cases, each with its exact text, and the non-integer start-id path is still covered by `id: x` and `id:  `. Not weakened.

## New tests, and what supports them

All are marked "New" and cite decision 78 or 79. Section 7 at 091048a supports each:

- `crates/gotoes-server/src/routes/stream/start_tests.rs::given_a_last_event_id_on_a_query_from_a_time_an_interval_or_a_schema_type_then_the_start_frame_has_its_sequence`. Section 7 "Resuming" replaces the selectors with `since_sequence`, and the start frame's value is the sequence the stream starts after. `Last-Event-ID: 0` gives `id: 0`.
- `crates/gotoes-server/tests/stream/unsequenced_start.rs::given_a_stream_from_a_time_cut_before_its_first_event_then_the_reconnect_yields_only_the_events_from_the_time`, and `crates/gotoes-postgres/src/database_tests/served_start_tests.rs::given_a_stream_from_a_time_cut_before_its_first_event_through_the_server_then_the_reconnect_yields_only_the_events_from_the_time`. Supported by section 7: "a reconnect before the first event repeats the request without `Last-Event-ID` and the start is applied again".
- `crates/gotoes-client/tests/client/live_empty_start.rs`:
  - `given_a_start_frame_with_an_empty_id_then_the_stream_reports_no_start_and_delivers_events`
  - `given_a_connection_closed_after_an_empty_start_frame_then_the_reconnect_repeats_the_request_without_last_event_id`
  - `given_an_event_after_an_empty_start_frame_then_the_reconnect_sends_its_id`
  - `given_an_empty_start_frame_then_a_reconnect_with_a_sequence_then_the_stream_resumes_after_it`
  - `given_heartbeats_then_gotoes_error_in_place_of_the_start_frame_then_it_is_the_error_and_no_reconnect` (decision 79)

  Section 7's Client paragraph supports these ("none after a start frame with an empty `id:` and no event since"; on `gotoes.error`, do not reconnect), as does its start-frame paragraph ("Heartbeats may come before the start frame ... or a `gotoes.error` frame in its place").
- `given_a_start_frame_of_an_id_field_with_no_colon_then_it_is_a_start_at_no_sequence`, and `frame/tests.rs::given_a_start_frame_with_an_empty_id_then_it_is_a_start_at_no_sequence`. The Server-Sent Events field rules support these. Section 7 uses that format: a line with no colon is a field with an empty value, one leading space is removed, and the last value of a field in a frame wins. The last rule matches the existing `given_a_field_written_twice_in_a_frame_then_its_last_value_is_read`.
- `given_an_empty_start_frame_then_the_first_event_may_have_any_sequence`. A start with no sequence sets no lower bound, and section 7 requires only strictly increasing order. It follows from the text.

## Tests asserting behaviour neither Go nor section 7 states

Both are declared as lead choices in `TIDY.md` "2026-12-13, slice B7" item 1. They do not affect the verdict (nothing is missing or weakened), but they settle points that section 7 leaves open:

1. `live_empty_start.rs::given_reconnects_that_send_only_an_empty_start_frame_then_each_waits_100_ms_again` (TIDY item 1(c)). Section 7 says only "waits, starting at 100 ms and doubling to at most 5 s". It does not say that a start frame resets the wait, with or without an id. The test extends an earlier Rust rule (`live_timing.rs::given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again`), which is itself not in section 7, to the empty start frame. CLAUDE.md says to stop and report where the reference leaves a behaviour open, so the founder should confirm this, or section 7 should state it.
2. `live_empty_start.rs::given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error` (TIDY item 1(d)). It asserts `Error::Response` with the text "a start frame with an empty id is not the Last-Event-ID sent, 3". Section 7 implies a resumed stream's start frame holds the resumed sequence ("Resuming" plus "Its value is the sequence the stream starts after"), so an empty id contradicts it. Section 7 does not say how a client should treat that, so treating it as malformed is a Rust choice. It is consistent with the earlier rule for a start frame with a different sequence. Low risk, but noted.
