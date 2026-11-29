Commit: 90f0b05623aebb918657b48651e979de49fcba3f
Verdict: pass

Slice S1: Server-Sent Events frames and resume options, the new crate `crates/gotoes-server`.
Base commit: dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4. Go reference: `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (clean, the commit `golden/SOURCE` records).
Go tests read: `sse/config_test.go`, `sse/handler_resume_test.go`, `sse/handler_stream_test.go`, `sse/handler_authorisation_test.go`, `sse/handler_hardening_test.go`, `sse/handler_unstarted_store_test.go`, `sse/test_helpers_test.go`: 20 test functions, 44 cases when the tables are counted.
Rust tests read: `crates/gotoes-server/src/{frame,observability,resume,settings}/tests.rs`, `crates/gotoes-server/src/table_tests.rs`, `crates/gotoes-server/tests/public_api.rs`: 43 tests (35 in the crate, 8 in the integration test).

## What I ran

- `cargo test -p gotoes-server` at the commit: 43 pass, none ignored.
- `go test ./sse -count=1 -v` in a scratch copy of the Go checkout: all 20 Go tests pass.
- Both reference tables, regenerated in the scratch copy with `golden/gen/main.go` and `golden/gen/sse_gen_test.go.txt`: `golden/sse.json` and `golden/sse_internal.json` come out byte for byte as committed.
- Nine changes to the library code in a scratch copy of the commit, one at a time, to see that the ported tests fail on them. Each was caught by a hand-written test and by a table test: `resume_after` keeping `latest_n`; a `Last-Event-ID` of `0` refused; `stream` not set; the refusal's status 403; the heartbeat frame without its space; the event frame ending in one line feed; the heartbeat rule removed; the query-options refusal dropped; `maximum_duration` spelt `max_duration`.

## Result

Within the slice's scope nothing is missing or weakened. Of the 44 Go cases:

- 4 are ported in full: the heartbeat case and the three conflicting-selector cases of `config_test.go`.
- 13 are ported in part, in six Go tests: the seven resume cases, the precedence test, the two invalid `Last-Event-ID` cases, and the heartbeat, event and live-tail frames. Every assertion the Go test makes about the options, the refusal or the frame has a Rust assertion with the same inputs and the same expected result. What the Go test also asserts through a served request is owed by the handler slice.
- 2 are not applicable by a `left out` row (negative durations).
- 25 need a handler and are for a later slice, under the `MAPPING.md` rows `sse.Config[C]: Store, Subscriber, ReadScope, Narrowing, MarshalData, Observe` and `sse.Observer`, both "with the handler, in a later slice", status "not yet mapped".

The part still owed is listed in "Owed by the handler slice" below, so that the review of that slice has it. See finding 1.

## Table of Go tests

Row names used below:
- **Config row**: `MAPPING.md`, Area S, `sse.Config[C]: Store, Subscriber, ReadScope, Narrowing, MarshalData, Observe` | with the handler, in a later slice | not yet mapped. Every Go test that calls `sse.NewHandler` and then serves a request goes through these fields.
- **Observer row**: `sse.Observer` | with the handler, in a later slice | not yet mapped.
- **Negative row**: `Config.validate: "SSE maximum connection duration must not be negative", "SSE write timeout must not be negative"` | none | left out.

### `sse/config_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_...` / missing store | later slice | Config row, which names the rule "SSE store is required". |
| / missing subscriber resolver | later slice | Config row, which names the rule. |
| / missing read-scope resolver | later slice | Config row, which names the rule. |
| / non-positive heartbeat | ported | `settings::tests::given_a_heartbeat_of_zero_when_validated_then_it_is_refused`. Heartbeat 0 on Go's valid configuration (heartbeat one second, limits zero, no query options). Go asserts only that the error is not nil; Rust asserts the variant, the text and that there is no source. Also in `golden/sse.json` for all 1024 option masks. |
| / negative maximum connection duration | not applicable | Negative row. |
| / negative write timeout | not applicable | Negative row. |
| / missing data marshaller | later slice | Config row, which names the rule. |
| `TestNewHandler_GivenConflictingStartSelectors_...` / FromNow and LatestN | ported | `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`. `from_now` with `latest_n` 2. Asserts Go's two `Contains` checks and the whole text. |
| / FromNow and SinceSequence | ported | Same test. `from_now` with `since_sequence` 1. |
| / FromTime and FromInterval | ported | Same test. `from_interval` one hour; `from_time` is the Unix epoch where Go uses one hour before now (observation 2). |

Go also asserts `handler == nil` in both tests. A `Result` cannot hold a value and an error, so there is nothing to assert.

### `sse/handler_resume_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_..._ThenStreamResumesStrictlyAfterIt` / SinceSequence | ported in part | `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`, with `assert_resume_options` for Go's `assertResumeOptions`: `since_sequence` is the cursor, the five other selectors are cleared, `stream` is set, `to_sequence` is as configured. Owed: items 1 and 2 below. |
| / FromNow | ported in part | Same test. |
| / FromTime | ported in part | Same test. |
| / FromInterval | ported in part | Same test. |
| / FromLatestSchemaType | ported in part | Same test, schema type `test_event_v1` as in Go. |
| / LatestN | ported in part | Same test, `latest_n` 2. |
| / FromNow with a ToSequence upper bound | ported in part | Same test, `to_sequence` 1000. |

### `sse/handler_stream_test.go`

| Go test | Status | Rust test, or reason |
|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_..._ThenLastEventIDTakesPrecedence` | ported in part | `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`. Configured `since_sequence` 1; no header gives 1, header `2` gives 2, `stream` set on both: Go's three assertions on the options. Owed: item 3. |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported in part | `frame::tests::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor`. Both of Go's assertions on the frame: it equals `: heartbeat\n\n` and holds no `id:`. Owed: item 4. |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported in part | `frame::tests::given_an_event_then_the_frame_holds_its_sequence_line_and_its_data`: the frame holds `id: <sequence>\n` and `"message":"live"`. Owed: item 5, which is what the Go test is for. |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | later slice | Config row. |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported in part | `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`. Sequence 1, `test_event_v1`, `{"message":"formatted"}`, compared with the whole frame as in Go. Owed: item 6. |

### `sse/handler_authorisation_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_..._ThenRejectsBeforeQuery` / empty filters; empty owners; empty owner value; wildcard owner; wildcard alongside concrete owner; invalid branch alongside valid branch; resolver denial (7 cases) | later slice | Config row (`ReadScope`). |
| `TestHandler_GivenUnauthenticatedRequest_..._ThenRejectsBeforeResolvingScopeOrQuerying` | later slice | Config row (`Subscriber`). |
| `TestHandler_GivenOwnerScopedGrant_..._ThenOnlyGrantedOwnerIsDelivered` | later slice | Config row. |
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | later slice | Config row. |
| `TestHandler_GivenInvalidLastEventID_..._ThenRejectsBeforeQuery` / `not-a-sequence` | ported in part | `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`. Status 400, and the message, which Go does not assert. Owed: item 7. |
| / `-1` | ported in part | Same test. |

### `sse/handler_hardening_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_...` | later slice | Config row. See finding 1: the writer has no row of its own. |
| `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_...` | later slice | Config row. |
| `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_...` | later slice | Config row. |
| `TestHandler_GivenOverCapGrantOrNarrowing_...` / grant branches; grant selector values; narrowing branches; narrowing selector values (4 cases) | later slice | Config row (`ReadScope`, `Narrowing`). |
| `TestHandler_GivenFilterMapRejectsSuffix_..._ThenExcludedSuffixIsScannedAgain` | later slice | Config row. |
| `TestHandler_GivenObserver_..._ThenObservationsAreReported` | later slice | Observer row. |

### `sse/handler_unstarted_store_test.go`

| Go test | Status | Rust test, or reason |
|---|---|---|
| `TestHandler_GivenAnUnstartedStore_..._ThenTheConnectionClosesWithStreamError` | later slice | Config row and Observer row. |

### `sse/test_helpers_test.go`

No test functions. Its helpers (`newTestStore`, `connect`, `streamingRecorder`, the spy stores) are for the handler tests.

## Owed by the handler slice

The assertions of the six part-ported Go tests that no Rust test makes yet. Each needs a handler serving a request.

1. `TestHandler_GivenAnyInitialStartSelector_...` (7 cases): the first frame of the resumed stream holds `id: <next granted sequence>`, with an event of another owner between the cursor and it.
2. The same test, through `assertResumeOptions`: the handler made exactly one query on the store.
3. `..._ThenLastEventIDTakesPrecedence`: the first connection's first frame is sequence 2; the reconnect's first frame is sequence 3 and does not hold sequence 2; the store saw two queries.
4. `..._ThenCommentFrameIsEmittedWithoutCursor`: an idle stream with a heartbeat of 5 ms writes the heartbeat frame.
5. `..._ThenLiveTailIsDelivered`: an event appended after the connection is delivered on it.
6. `..._ThenProtocolFieldsAndHeadersMatch`: `Content-Type` is `text/event-stream`, `Cache-Control` holds `no-cache`, `X-Accel-Buffering` is `no`.
7. `TestHandler_GivenInvalidLastEventID_...` (2 cases): the store is not queried.

## Findings

1. **The later slice's tests rest on rows that do not name the handler** (does not change the verdict). `MAPPING.md` has no row for `sse.NewHandler`, `handler.ServeHTTP`, `writeFrame`, `prepareResponse`, `readStream` or the choice of close reason; that they come later is stated in the sentence above the table. I have recorded the 25 handler cases under the Config row and the Observer row, because each of those tests builds a `Config` with a store and resolvers, which those rows put in a later slice. This is the same reasoning as `TestEvent_TypeSafety` in `reviews/A4/fidelity.md`, but there the row named the slice (A2c) and here it says "a later slice". The seven owed assertions above are recorded only in comments of the Rust tests, and three of the six tests (`given_any_initial_start_selector...`, `given_an_initial_rewind...`, `given_a_heartbeat...`) carry a `// Go:` comment that does not say a part is owed. A later review could read those comments as full ports. Recommended before the handler slice starts: a row for `sse.NewHandler` and the handler, and one for `writeFrame`, each naming its slice and the Go tests it will carry, including the seven owed assertions.

2. **Inputs that differ from Go and do not decide the result.**
   - The resume test uses the cursor `"5"`; Go uses the sequence the store gave the first event. `golden/sse_internal.json` covers `7` for all 1024 option masks and 34 header values for 21 masks.
   - `from_time` is the Unix epoch plus one hour (resume cases) or the Unix epoch (conflict case) where Go uses one hour before now. Both are times in the past, and neither `resume_after` nor the conflict rule reads the value.
   - The conflict cases use a heartbeat of one second; Go's `newTestHandlerConfig` uses 25 ms. Both are positive.
   - The live-tail frame uses sequence 12346 and schema type `quote_received_v1`; Go uses the sequence the store gave and `test_event_v1`.

3. **Rust tests with no Go test behind them.** All are supported by Go source or by a table generated from Go, except those marked.
   - Frames: sequences 0, `i64::MAX`, `i64::MIN`; empty data and schema type; data that is not UTF-8; line ends in the data and the schema type. Supported by `eventFrame` and by 148 frames in `golden/sse_internal.json`.
   - Resume: no header and an empty header keep every option and set `stream`; `from_primary`, `at_least_sequence` and `to_sequence` are kept; `0`, `-0`, `+7`, `07` and `9223372036854775807` are sequences; `9223372036854775808`, `-9223372036854775808`, ` 7`, `7 `, `7.0`, `1e3`, `0x7` are refused; `resume_after` with negative sequences. Supported by `strconv.ParseInt(value, 10, 64)` and by the table. `given_the_edges_of_a_sequence...` checks its seven refusals only with `is_err()`; the table test checks the status and message of 483 refusals, so nothing is left unchecked.
   - Settings: the store's reason is the error's source (Go wraps with `%w`); the text for a negative `AtLeastSequence` (the same text as `internal/store/query_options.go` line 46); a zero heartbeat is reported before refused options (the order of Go's `switch`); the defaults; a heartbeat has no default. Supported by `sse/config.go` and by 3084 configurations in `golden/sse.json`.
   - **Not from Go, from `MAPPING.md`:** `RequestRefusal` is a `std::error::Error` whose `Display` is the message (Go's `requestError` has no `Error` method); `Observation.close_reason` is `None` where Go holds the empty string; `as_str` is a `const fn`; the `Debug` text of `Observation`; the `Clone`, `Eq`, `Copy`, `Send` and `Sync` bounds in `public_api.rs`. Each follows a row of the section "SSE frames and resume (slice S1)", whose status is "proposed". None contradicts Go.

4. **A Go rule Rust cannot reach, with no test on either side.** Go refuses a negative heartbeat (`c.Heartbeat <= 0`). `std::time::Duration` cannot be negative; the `StreamSettings` row says so. The Go test uses only 0, so no Go case is lost. The Negative row names only the two limits, not the heartbeat.

5. **The commit message counts 42 tests; the commit has 43.** No test is ignored or skipped.
