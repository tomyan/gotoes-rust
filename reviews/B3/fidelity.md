Commit: f857f8f21ab929dbbf2bba607e5b795b7106b2a5
Verdict: pass

Fidelity review of slice B3, the stream route `GET /v1/events/stream`, at f857f8f (base fab17f6). The Go reference is package `sse` at d9c89c7 (`/home/user/gotoes/sse`). The Rust tests are in `crates/gotoes-server/src/routes/stream/{frames,request,start,support}_tests.rs` and `crates/gotoes-server/tests/stream/{live,support,main}.rs`.

`CARGO_BUILD_JOBS=4 timeout 900 cargo nextest run -p gotoes-server` at f857f8f: 151 tests run, 151 passed, 0 skipped. All 43 stream tests are among them.

Each ported test has a comment naming its Go test. No in-scope Go test is missing or weakened.

## Go tests and their status

### sse/handler_stream_test.go

| Go test | Status | Rust test | Notes |
|---|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported | `routes::stream::request_tests::given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence` | The request's `since_sequence` 1 replaces Go's configured rewind. Go's assertions are all kept: the first event is 2, the event after a reconnect with `Last-Event-ID` 2 is 3, and exactly two queries are made, with starts `AfterSeq(1)` and `AfterSeq(2)`, both `Live`. Go asserts "contains id: 3" and "not id: 2". The Rust test checks that the frame starts with `id: 3`, which is stronger. |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported | `routes::stream::frames_tests::given_an_idle_stream_when_the_heartbeat_elapses_then_a_comment_frame_is_sent` | The heartbeat is 5 ms, as in Go. After the start frame (the protocol's), the frame equals `": heartbeat\n\n"` exactly, so it has no `id:`. The test also checks the interval and a second heartbeat. |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported | `routes::stream::frames_tests::given_an_open_stream_when_an_event_is_appended_then_it_is_delivered` | The stream is opened with `from_now` on an empty store, where Go uses the default start. On an empty store both start after 0. The test checks the appended sequence and the payload field (`carrier` = `live`, where Go checks `message`). |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | ported | `routes::stream::frames_tests::given_an_open_stream_when_the_response_is_dropped_then_the_stores_stream_is_dropped` | Dropping the response stands for Go's cancellation, and dropping the store's stream for `Close`. The test asserts the drop right away; Go allows up to 1 s. |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported | `routes::stream::frames_tests::given_a_stored_event_then_the_frames_and_headers_are_the_protocols` | The frame is compared exactly. The data is section 8's event object, not Go's `MarshalData` output (MAPPING row "Go's tests of `sse`"). `Content-Type` and `X-Accel-Buffering` are compared exactly, as in Go. Go only checks that `Cache-Control` contains `no-cache`; Rust checks the full `no-cache, no-transform`, which is stronger. |

### sse/handler_resume_test.go

| Go test / case | Status | Rust test | Notes |
|---|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_..._ThenStreamResumesStrictlyAfterIt` / SinceSequence | ported | `routes::stream::request_tests::given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it` (case `since_sequence: 0`) | The events are seen (owner-a), then not granted (owner-b), then next (owner-a). Owner-b is excluded by a filter, not a grant (phase C). The test asserts: the event frame is `id: 3`, there is exactly one query, its start is `AfterSeq(1)`, its delivery is `Live`, and `to_seq` is as configured. A single `Start` stands for Go's check that the other selectors are cleared. |
| / FromNow | ported | same test, case `from_now: true` | |
| / FromTime | ported | same test, case `from_time: 2020-01-01T00:00:00Z` | Go uses now minus 1 h. The resume replaces the start, so the result does not depend on the time. |
| / FromInterval | ported | same test, case `from_interval_ms: 3600000` | |
| / FromLatestSchemaType | ported | same test, case `from_latest_schema_type` | |
| / LatestN | ported | same test, case `latest_n: 2` | |
| / FromNow with a ToSequence upper bound | ported | same test, case `from_now` with `to_sequence: 1000` | The test asserts that `to_seq` stays `Some(1000)`. |

The options-only part of this test was already ported in slice I3 (`resume/tests.rs`).

### sse/handler_unstarted_store_test.go

| Go test | Status | Rust test | Notes |
|---|---|---|---|
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` | ported | `routes::stream::frames_tests::given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends`; also `tests/stream/live.rs::given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect` | Go asserts that the connection closes and that the close reason is `CloseReasonStreamError`. The observer and close reasons are phase C (MAPPING row `writeFrame` ... `contextOrStreamCloseReason`). In Rust, `gotoes.error` with kind `store_not_started`, followed by the end of the body, stands for both. |

### sse/handler_authorisation_test.go (in scope: one test)

| Go test / case | Status | Rust test | Notes |
|---|---|---|---|
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` / `not-a-sequence` | ported | `routes::stream::request_tests::given_an_invalid_last_event_id_then_it_is_refused_before_any_query` | The test asserts 400 and no query, as Go does. It is stronger than Go: it also checks the kind `invalid_request` and Go's text `invalid Last-Event-ID`. The query carries `from_primary`, which would otherwise be refused, so the test shows the header is read first. |
| / `-1` | ported | same test | It adds `1.5`, a value that overflows `int64`, and a non-ASCII byte. Each is a `ParseInt` failure in Go (`sse/query_options.go:30-33`). |
| `TestHandler_GivenInvalidReadGrant_...` (7 cases), `TestHandler_GivenUnauthenticatedRequest_...`, `TestHandler_GivenOwnerScopedGrant_...`, `TestHandler_GivenGrantFilterMap_...` | not applicable | none | These are authorisation tests, phase C (MAPPING Area S, slice B3, the tests row, "Not ported, phase C"). Each needs a grant or a subscriber resolver, and the server has neither yet. The reason holds. |

### sse/handler_hardening_test.go

| Go test | Status | Notes |
|---|---|---|
| `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_...` | not applicable | Write timeout, phase C (tests row; row `writeFrame`, `setWriteDeadline` ...; TIDY B3 item 5). |
| `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_...` | not applicable | Phase C, listed in the tests row as "the blocked read". Dropping the store's stream on cancellation is covered by the ported cancellation test above. |
| `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_...` | not applicable | Needs a resolver that revokes the grant, and the observer; phase C. The maximum-duration close on its own is tested as new behaviour (`frames_tests::given_the_maximum_duration_when_it_passes_then_the_body_ends_with_no_final_frame`). |
| `TestHandler_GivenOverCapGrantOrNarrowing_...` (4 cases) | not applicable | Caps on a grant or a narrowing; phase C. |
| `TestHandler_GivenFilterMapRejectsSuffix_...` | not applicable | A grant's `FilterMap`; phase C. |
| `TestHandler_GivenObserver_...` | not applicable | Observer; phase C. |

### sse/config_test.go

| Go test / case | Status | Notes |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_...` / missing store | not applicable | MAPPING rows `sse.Config[C]: Store, Subscriber, ...` ("with the handler, in a later slice") and the B3 tests row ("Not ported, phase C"). See note 1. |
| / missing subscriber resolver | not applicable | Authorisation, phase C. The reason holds. |
| / missing read-scope resolver | not applicable | Authorisation, phase C. The reason holds. |
| / missing data marshaller | not applicable | The route writes section 8's event object and takes no marshaller (row 350 and the B3 route row). See note 1. |
| / non-positive heartbeat | ported earlier (slice I3) | `non_zero_duration/tests.rs::given_zero_then_it_is_refused` and `table_tests.rs`; a type rules the value out. This slice does not change it. |
| / negative maximum connection duration | not applicable (slice I3) | `Duration` cannot be negative (row `Config.validate`). |
| / negative write timeout | not applicable (slice I3) | as above |
| `TestNewHandler_GivenConflictingStartSelectors_...` / FromNow and LatestN, FromNow and SinceSequence, FromTime and FromInterval | ported or not applicable earlier (slices S1, I3) | `settings/tests.rs` and `table_tests.rs`. On the route, the request's conflicting selectors are also refused with Go's store text `start selectors cannot be combined`, as 400 `invalid_query_options` (`request_tests::given_options_the_store_refuses_on_a_live_query_then_they_are_refused_before_any_query`, case `from_now` with `latest_n`). |

## Rust tests that assert behaviour beyond Go

Every test below asserts behaviour backed by `PROTOCOL.md` section 7, Go source, or a recorded choice in `MAPPING.md` or `TIDY.md` "2026-12-05, slice B3". None asserts unsupported behaviour.

- Start frame derivation (`start_tests.rs`, all tests): TIDY B3 item 1, MAPPING route row "Start frame".
- `gotoes.stream_end` at `to_sequence`, and at once when the start is at or after it; the stream stays open when an event its filters do not match holds `to_sequence` (`frames_tests.rs`, `tests/stream/live.rs`): TIDY B3 item 9.
- `gotoes.error` after an event; `internal` for a schema type with a line break or a sequence above `MAX_SEQUENCE`: section 7, TIDY B3 item 10, S5/W14.
- `GoToES-Heartbeat-Ms` in whole milliseconds, rounded up: TIDY B3 item 8.
- Query-string reading, refusals and the 65-filter limit (`request_tests.rs`): TIDY B3 item 3, Go's `url.ParseQuery`, B1's limits.
- `Last-Event-ID` values that are empty, `0`, `-0`, `+0`, `000` or `+01` are accepted; these match Go's `strconv.ParseInt` and its `sequence < 0` check (`sse/query_options.go:28-33`).
- The header is read before the query string: TIDY B3 item 7.
- Conflicting selectors with `Last-Event-ID` are accepted because the resume replaces them: Go's `resumeAfter` runs before the store validates; recorded in the MAPPING route row.
- `to_sequence: 0` is refused with `QueryOptions.ToSequence must be 1 or above; it is 0`. This is this port's own text, not Go's: Go's `ValidateQueryOptions` accepts 0. It is recorded in MAPPING row `the errors ValidateQueryOptions returns` and was reviewed in B1.
- A start above `MAX_SEQUENCE` is refused: TIDY B3 item 11.
- The maximum duration bounds the reads before the 200 and ends a body with no final frame: TIDY B3 items 5 and 13.
- `POST` on the path returns 404: the route table.
- Client end-to-end tests (resume after the server closes, heartbeats keep an idle stream open): section 7 and slice K2.

## Notes (not failures)

1. The B3 tests row puts config_test's "missing store" and "missing data marshaller" cases under "Not ported, phase C". The status not applicable holds, but the reason given is not accurate:
   - Missing store has no Rust form: `Server::new` takes an `Arc<S>` and has no optional store.
   - Missing marshaller has no Rust form either: the route has no marshaller and writes section 8's event object.
   Only the two resolver cases are phase C. Row 362 (`sse.Config[C]: Store, ... MarshalData ...`, "not yet mapped") still says "with the handler, in a later slice", although B3 is the handler for the store part. The row should be updated when convenient.
2. The B3 tests row does not list config_test's heartbeat, duration and conflicting-selector cases. Slices S1 and I3 have already dealt with them (`reviews/I3/fidelity.md`), so nothing is lost.
