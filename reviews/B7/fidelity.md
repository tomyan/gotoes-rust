Commit: 6c5756d9170121c268d10148ec2addc659f29393
Verdict: pass

# Fidelity review, slice B7 (start frame with an empty `id`), round 2

Base 741cdd34324dc2ecaa9c5249f1981418e47baa53. Go reference `/home/user/gotoes` at d9c89c7. Protocol text: gotoes-meta `PROTOCOL.md` section 7 at 091048a. The previous round passed at e145133; this round reviews `git diff e145133 6c5756d` and carries the table forward.

Go has no test of the start frame: Go's `sse` handler writes none, and `internal/eventclient` is a long-poll client. So no Go test covers what this slice changes, nor the round-2 changes (one start frame a connection; the mismatch message's wording). The check is that the Rust ports of Go's `sse` tests about resuming and the first frames are unchanged and still pass, and that every new test is backed by section 7 or recorded for the founder.

## What changed since e145133

- `crates/gotoes-client/src/stream/live.rs`, `stream/live/start.rs`: library changes (a second start frame on one connection is a malformed response; the mismatch message names "the Last-Event-ID sent" or "the last id received").
- Tests: only additions. `live_empty_start.rs` +51 lines (two tests), `reported_start_tests.rs` +34 lines (one test). No existing test line was changed or removed (`git diff --numstat`: 51/0 and 34/0). The earlier exact message "a start frame with an empty id is not the Last-Event-ID sent, 3" still holds for a reconnect that sent `Last-Event-ID: 3`, and its test passes unchanged.
- `MAPPING.md`: one row's note (the client's live stream). `TIDY.md`: "2026-12-13, slice B7" reorganised; item 2 is now a founder item.

Tests run at 6c5756d, all passing:
- `cargo nextest run -p gotoes-client -E 'test(/frame|empty_start|live_timing|start|resum/)'`: 52 passed.
- `cargo nextest run -p gotoes-client -E 'test(/live/)'`: 67 passed.
- `cargo nextest run -p gotoes-server -E 'test(/start|resume|last_event_id|precedence|unstarted|heartbeat/)'`: 59 passed.

The PostgreSQL test in `served_start_tests.rs` was read but not run (needs a database); it is unchanged since e145133.

## Go tests bearing on resume and the first frames

| Go test (file) | Case | Status | Rust test | Changed since e145133? |
|---|---|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` (`sse/handler_resume_test.go`) | SinceSequence | ported | `routes/stream/request_tests.rs::given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it` | no |
| same | FromNow | ported | same | no |
| same | FromTime | ported | same (start frame `id: 1`, then `id: 3`, one query `AfterSeq(1)`) | no |
| same | FromInterval | ported | same | no |
| same | FromLatestSchemaType | ported | same | no |
| same | LatestN | ported | same | no |
| same | FromNow with a ToSequence upper bound | ported | same (`to_seq == Some(1000)`) | no |
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/request_tests.rs::given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence` | no |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_idle_stream_when_the_heartbeat_elapses_then_a_comment_frame_is_sent`; `frame/tests.rs` | no |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_open_stream_when_an_event_is_appended_then_it_is_delivered`; `frame/tests.rs` | no |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_open_stream_when_the_response_is_dropped_then_the_stores_stream_is_dropped` | no |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` (`sse/handler_stream_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_a_stored_event_then_the_frames_and_headers_are_the_protocols`; `frame/tests.rs` | no |
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` (`sse/handler_unstarted_store_test.go`) | - | ported | `routes/stream/frames_tests.rs::given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends`; `routes/stream/close_reason_tests.rs::given_an_unstarted_store_then_the_connection_closes_as_stream_error`; `gotoes-server/tests/stream/live.rs::given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect` | no |
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` (`sse/handler_authorisation_test.go`) | - | ported | `resume/tests.rs::given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text`; `routes/stream/request_tests.rs::given_an_invalid_last_event_id_then_it_is_refused_before_any_query`; `routes/stream/authorised_tests.rs::given_an_invalid_last_event_id_when_a_caller_connects_then_it_is_refused_before_a_query` | no |

The rest of `handler_authorisation_test.go` and `handler_hardening_test.go` does not touch the start frame or resuming, and the diff does not touch their ports.

Missing: none. Weakened: none.

The round-1 changes of expectation (exact `"id:\n\n"` in `start_tests.rs`; `Frame::Start(Some(n))`; the `id:  ` malformed case in `frame/tests.rs`) are unchanged since e145133 and were found not weakened in round 1.

## New tests since e145133, and what supports them

1. `crates/gotoes-server/src/routes/stream/reported_start_tests.rs::given_a_start_at_no_sequence_then_the_frame_has_an_empty_id_whatever_the_store_reports_and_a_start_too_high_is_refused`. For `from_time`, `from_interval_ms` and `from_latest_schema_type`, with the store reporting 2 or `MAX_SEQUENCE`, it compares the frame exactly with `"id:\n\n"`. Supported by section 7 ("the `id:` line has an empty value" for those starts, not dependent on what the store reports). The second half (a reported start of `MAX_SEQUENCE + 1` gives `gotoes.error` of kind `internal` and the body ends) repeats for these three starts the existing B6 rule of `given_a_start_above_the_protocol_highest_sequence_then_gotoes_error_internal_is_sent_in_its_place`, and section 7's "a `gotoes.error` frame in its place when the stream cannot start". It is the route choice recorded in TIDY "2026-12-13, slice B7" item 1(a) (it still awaits `start_after`). Supported.

2. `crates/gotoes-client/tests/client/live_empty_start.rs::given_a_second_start_frame_on_one_connection_then_it_is_a_response_error`. Four cases (empty then 7; empty then empty; 5 then 5; 5, event 6, then 6), each asserting `Error::Response`, the text "a second start frame on one connection", and one request only. Section 7 says a connection sends one start frame (the first frame that is not a comment); it does not say what a client does when a server sends a second. Treating it as malformed, including the case of a repeat equal to the last `id` that the client accepted before this commit, is a Rust choice. **Not in Go or section 7; recorded for the founder in `TIDY.md` "2026-12-13, slice B7" item 2(i)**, with options (a) as built, (b) accept a repeat equal to the first.

3. `crates/gotoes-client/tests/client/live_empty_start.rs::given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received`. Reconnect with `Last-Event-ID: 3`, then event 4, then a start frame `id: 3`; asserts `Error::Response` with exact text "a start frame whose id 3 is not the last id received, 4" and the `Last-Event-ID`s `[None, Some("3")]`. The `Last-Event-ID` sent on the reconnect follows section 7. Treating a start frame after an event as malformed, and the wording, are not in Go or section 7. **Recorded for the founder in `TIDY.md` "2026-12-13, slice B7" item 2(ii)**.

## Tests from round 1 asserting behaviour neither Go nor section 7 states

Both are now recorded as founder items (round 1 found them only as lead choices):

- `live_empty_start.rs::given_reconnects_that_send_only_an_empty_start_frame_then_each_waits_100_ms_again`: a start frame with an empty `id` resets the wait to 100 ms. `TIDY.md` "2026-12-13, slice B7" item 2(iv).
- `live_empty_start.rs::given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error`: an empty start frame after a reconnect that sent `Last-Event-ID` is `Error::Response` ("... is not the Last-Event-ID sent, 3"). `TIDY.md` "2026-12-13, slice B7" item 2(ii).
- Related, item 2(iii): after a reconnect that sent no `Last-Event-ID`, any start frame is accepted; this follows from section 7's "the start is applied again".

These settle points section 7 leaves open. CLAUDE.md requires such points to be reported, and TIDY item 2 now reports them to the founder with options and a recommendation. They do not affect the verdict: nothing is missing or weakened.

## Verdict

Pass. No Go-derived test was changed, removed or loosened; all targeted tests pass at 6c5756d. The three new tests are additions. One is supported by section 7. The two client tests, and two round-1 client tests, assert Rust choices that section 7 leaves open, and all are recorded for the founder in `TIDY.md` "2026-12-13, slice B7" item 2.
