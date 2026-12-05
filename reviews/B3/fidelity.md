Commit: 79113bfaef2920f29140e14ba36aef7285c44d5b
Verdict: pass

## Re-confirm at 79113bf (from 9d4c2c2)

Commits since 9d4c2c2: 3931742 merges origin/main (810a76f: slice D1's `gotoes-projection` crate and documents, outside this slice; the TIDY change in B3's section is item 16, the adversary's survivors, documentation only). 79113bf is a `test:` commit.

`git diff 9d4c2c2 79113bf -- crates/gotoes-server` touches one file, `src/routes/stream/request_tests.rs`, with 56 lines added and none removed. No library code, no other test file and no B3 MAPPING row changed. Every ported test in the tables below is unchanged, so none lost strength. The three new tests:

- `given_head_or_put_on_the_stream_path_then_it_is_not_found_before_any_query`: `HEAD` and `PUT` with a valid `from_now` query each give 404, and no query is made. This answers note A: with `.head(not_found)` removed from `server.rs:114`, axum would serve `HEAD` as `GET`, which answers 200 and makes a query, and this test would fail. This is Rust-only behaviour from TIDY B3 item 14. Go answers 405 (`sse/handler.go:27-30`) and has no test of it.
- `given_every_start_selector_and_a_last_event_id_then_each_is_replaced`: all six start fields (`latest_n` above `u32::MAX`) with `Last-Event-ID: 1` give 200, the start frame `id: 1`, and exactly one query whose start is `AfterSeq(1)`. Go's `resumeAfter` clears every selector before the store validates them, so Go supports this. It extends the ported resume test, which sets one selector per case.
- `given_an_escaped_semicolon_in_the_query_then_it_is_part_of_the_value`: `%3B` in `query` gives 200, and the filter's namespace is `a;b`. Go's `url.ParseQuery` refuses only a raw `;`, so Go supports this too (TIDY B3 item 3).

`CARGO_BUILD_JOBS=4 timeout 900 cargo nextest run -p gotoes-server` at 79113bf: 160 tests run, 160 passed, 0 skipped (157 at 9d4c2c2, plus 3).

Note A is answered. Note B is unchanged: MAPPING line 362, the `sse.Config[C]: Store, ...` row, still has the status "not yet mapped". This is minor and does not affect fidelity. No Go test is missing or weakened.

---

The report below is the one from 9d4c2c2. It still holds at 79113bf, except where the section above changes it.


Second fidelity review of slice B3, the stream route `GET /v1/events/stream`, at 9d4c2c2 (base fab17f6). The first review passed at f857f8f with two documentation notes. This review covers the slice's changes since then (`git diff f857f8f 9d4c2c2 -- crates MAPPING.md TIDY.md`). The merge of origin/main changes only `FACTORY.md` and `scripts/commit-check`. The Go reference is package `sse` at d9c89c7 (`/home/user/gotoes/sse`).

`CARGO_BUILD_JOBS=4 timeout 900 cargo nextest run -p gotoes-server` at 9d4c2c2: 157 tests run, 157 passed, 0 skipped. At f857f8f, 151 ran.

No in-scope Go test is missing or weakened.

## What changed since f857f8f

- **No test was removed or renamed.** I compared the test function names of `gotoes-server` at both commits. All 151 earlier names are still there, plus 6 new ones.
- **No ported test lost strength.** `frames_tests.rs` and `tests/stream/` are unchanged. In `request_tests.rs` and `start_tests.rs` the changes only add cases:
  - `given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query` gains five refused paths: `;` or a bad escape in another parameter's value or name, and `%+9` inside `query`. These match Go's `url.ParseQuery`, which refuses a malformed escape or `;` in any parameter.
  - `given_a_query_parameter_then_it_is_read_as_go_reads_a_query_string` gains a raw `=` inside the value (`a=b`). This matches `ParseQuery`, which splits on the first `=`. The assertions are still exact.
  - `given_a_read_for_the_start_that_fails_then_the_error_is_the_response` now checks `from_time` (future) and `latest_n` as well as `from_now`. Its assertions are unchanged.
- **New tests**, all for behaviour that is not ported from Go. Each is backed by a recorded choice:
  - `start_tests::given_from_now_and_a_to_sequence_below_the_newest_match_then_the_stream_ends_at_once`: TIDY B3 item 9 (`gotoes.stream_end` at `to_sequence`) and the start-frame row.
  - `timing_tests::given_a_body_not_read_for_several_intervals_then_one_heartbeat_is_sent_and_the_next_keep_their_times` and `..._given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval`: the heartbeat ticks at a fixed interval, as Go's `time.NewTicker` does. Go's ticker drops missed ticks, and so does `MissedTickBehavior::Skip`.
  - `timing_tests::given_a_store_that_answers_slowly_then_the_maximum_duration_is_counted_from_the_request`: TIDY B3 item 13. Go creates its `MaxConnectionDuration` context before the query.
  - `timing_tests::given_a_store_with_an_event_always_ready_then_the_maximum_duration_still_ends_the_body`: the maximum duration is enforced, as Go's context deadline is.
  - `timing_tests::given_the_longest_durations_then_a_stream_is_served`: TIDY B3 item 15 (new), the 30-year cap. Go takes any duration. The cap only applies to settings over 30 years, and the item records it.
- The `test-util` development feature of `tokio` (the paused clock) is recorded in the MAPPING dependencies row.
- `server.rs` routes `HEAD` on the stream path to `not_found`. TIDY B3 item 14 (new) records this. Go answers every method but `GET` with 405 and `Allow: GET` (`sse/handler.go:27-30`), and Go has no test of it. The existing `given_another_method_on_the_stream_path_then_it_is_not_found` checks `POST` only. No test sends `HEAD`. This is a coverage gap in Rust-only behaviour, not a lost Go test (see note A).

## My two notes from f857f8f

1. **Answered.** MAPPING's `sse.Config[C]: Store, Subscriber, ReadScope, Narrowing, MarshalData, Observe` row now says: `Store` is `Server::new`'s store (slice B3); `MarshalData` has no form because the route writes section 8's event object; the resolvers and `Observe` are phase C. The B3 tests row now gives the same split. Only "a missing resolver" is phase C, and "a missing store or data marshaller" has "no Rust form". The not-applicable reasons below now match MAPPING rows exactly. That row's status is still "not yet mapped", although part of it (`Store`) is now mapped. This is minor and does not affect fidelity.
2. **Answered.** The B3 tests row now says config_test's "heartbeat, limit and conflicting-selector cases are slices S1 and I3's".

## Go tests and their status

The ported tests named below are unchanged since f857f8f, except for the added cases described above.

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
| `TestNewHandler_GivenIncompleteConfig_...` / missing store | not applicable | No Rust form: `Server::new` takes a store (MAPPING row `sse.Config[C]: Store, ...` and the B3 tests row). |
| / missing subscriber resolver | not applicable | Authorisation, phase C. The reason holds. |
| / missing read-scope resolver | not applicable | Authorisation, phase C. The reason holds. |
| / missing data marshaller | not applicable | No Rust form: the route writes section 8's event object (MAPPING row `sse.Config[C]: Store, ...` and the B3 tests row). |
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
- `POST` on the path returns 404: the route table and TIDY B3 item 14.
- The six new tests listed above.
- Client end-to-end tests (resume after the server closes, heartbeats keep an idle stream open): section 7 and slice K2.

## Notes (not failures)

A. TIDY B3 item 14 and the `server.rs` change state that `HEAD` on the stream path is 404 with no query. No test sends `HEAD`. If the `.head(not_found)` line were removed, axum would serve `HEAD` as a `GET`, which opens a stream and queries the store, and no test would fail. Go has no method test, so no Go test is lost. A `HEAD` case beside the `POST` one in `given_another_method_on_the_stream_path_then_it_is_not_found`, with a check that no query was made, would cover it.
B. The status of the MAPPING `sse.Config[C]: Store, ...` row is still "not yet mapped", although its `Store` part is now mapped by slice B3.
