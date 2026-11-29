Commit: 4ffe2066f9faca501d943dc087012dbe8c8d700b
Verdict: pass

# Fidelity review of slice S1 (SSE frames and resume options)

Reviewed afresh at `4ffe2066f9faca501d943dc087012dbe8c8d700b` against base `dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4`, with the Go reference `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

Nothing in the slice's scope is missing or weakened. Every Go assertion that can be made without a served request has a Rust test with the same inputs and the same expected result. Every Go assertion that needs a served request is named in the `MAPPING.md` row for `sse/handler.go` as owed by the handler slice.

## What was checked, and how

- Read the six Go source files and the seven Go test files in full, and every Rust test of the slice (`src/*/tests.rs`, `src/table_tests.rs`, `tests/public_api.rs`).
- Ran `cargo test -p gotoes-server`: 40 unit tests and 8 public API tests pass, none ignored. The crate holds no `#[ignore]`, `#[should_panic]` or `#[allow]`.
- Regenerated both reference tables in a scratch copy of the Go checkout at the commit above, following the commands in `golden/gen/sse_gen_test.go.txt` and `scripts/gen-golden`. `golden/sse.json` and `golden/sse_internal.json` are byte for byte what Go writes. The tables are therefore Go's results and not hand-written expectations.
- Compared the tests at `90f0b05` with those at `4ffe206`: the second commit adds cases and restructures two tests into loops; no assertion was removed.

Not checked: the Go test suite itself was not run, and no Rust handler exists to run the deferred assertions against.

## Go tests and their status

"Deferred" below means not applicable to this slice, with the reason in the `MAPPING.md` row "`sse.NewHandler`, `handler.ServeHTTP`, ... (`sse/handler.go`)", which names the test or the part of it as owed by the handler slice.

### `sse/config_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig...`, "missing store" | not applicable (deferred) | Row for `sse/handler.go`, and the row for `Config.Store`, `Subscriber`, `ReadScope`, `Narrowing`, `MarshalData`, `Observe`. |
| same, "missing subscriber resolver" | not applicable (deferred) | Same rows. |
| same, "missing read-scope resolver" | not applicable (deferred) | Same rows. |
| same, "non-positive heartbeat" | ported | `settings::tests::given_a_heartbeat_of_zero_when_validated_then_it_is_refused`. Stricter than Go: it compares the variant and the text, where Go checks only that an error is returned. Also 1030 configurations with a heartbeat of zero in `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`. |
| same, "negative maximum connection duration" | not applicable (left out) | Row "`Config.validate`: ... must not be negative", status `left out`: `std::time::Duration` cannot be negative. |
| same, "negative write timeout" | not applicable (left out) | Same row. |
| same, "missing data marshaller" | not applicable (deferred) | Rows as for "missing store". |
| `TestNewHandler_GivenConflictingStartSelectors...`, "FromNow and LatestN" | ported | `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`. Asserts Go's two substrings and also the whole text. Mask 72 of the table test. |
| same, "FromNow and SinceSequence" | ported | Same test; mask 9 of the table test. |
| same, "FromTime and FromInterval" | ported | Same test; mask 6 of the table test. Go's time is one hour ago and Rust's is the Unix epoch; the rule does not read the value. |

Go's second assertion in both tests, that the handler returned is nil, has no Rust form: a `Result` holds an error or a value, not both.

### `sse/handler_resume_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, "SinceSequence" | ported (options); frame and query count deferred | `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`, with `assert_resume_options` asserting each thing Go's `assertResumeOptions` asserts: the cursor, the five cleared selectors, `stream`, and the upper bound. |
| same, "FromNow" | ported (options); rest deferred | Same test. |
| same, "FromTime" | ported (options); rest deferred | Same test. |
| same, "FromInterval" | ported (options); rest deferred | Same test. |
| same, "FromLatestSchemaType" | ported (options); rest deferred | Same test. |
| same, "LatestN" | ported (options); rest deferred | Same test. |
| same, "FromNow with a ToSequence upper bound" | ported (options); rest deferred | Same test, with the upper bound 1000 as in Go. |

All seven are also covered by whole-value comparison against Go for 2909 calls in `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`. The cursor is `"5"` in Rust and the sequence the store gave in Go; the function does not depend on which.

### `sse/handler_stream_test.go`

| Go test | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported (the options of the two queries); the frames and the count of two queries deferred | `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`: `since_sequence` 1 then 2, `stream` set on both, as Go asserts. |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported (the bytes and the absence of `id:`); that it is written when the interval passes deferred | `frame::tests::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor`; `table_tests::given_the_heartbeat_frame_then_it_is_gos`. |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported (the two things read from the frame); delivery of an event appended after the connection opened deferred | `frame::tests::given_an_event_then_the_frame_holds_its_sequence_line_and_its_data`. What this Go test is for is the delivery, and that part is wholly with the handler slice. |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | not applicable (deferred) | Named in the row for `sse/handler.go`. |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported (the frame, compared whole); the three response headers deferred | `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`, same schema type, data and expected bytes as Go; 206 frames in `table_tests::given_each_event_then_its_frame_is_gos`. |

### `sse/handler_authorisation_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery` (7 cases) | not applicable (deferred) | Row for `sse/handler.go`: all of this file. |
| `TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying` | not applicable (deferred) | Same row. |
| `TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered` | not applicable (deferred) | Same row. |
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | not applicable (deferred) | Same row. |
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery`, "not-a-sequence" | ported (status 400); that no query is made deferred | `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`. Stricter than Go: it also compares the message. Also in the table test. |
| same, "-1" | ported (status 400); that no query is made deferred | Same test; also `tests/public_api.rs`, `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`. |

### `sse/handler_hardening_test.go`

| Go test | Status | Reason |
|---|---|---|
| `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses` | not applicable (deferred) | Row for `sse/handler.go`: all of this file. |
| `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` | not applicable (deferred) | Same row. |
| `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_ThenReconnectResolvesScopeAndIsDenied` | not applicable (deferred) | Same row. |
| `TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming` (4 cases) | not applicable (deferred) | Same row. |
| `TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain` | not applicable (deferred) | Same row. |
| `TestHandler_GivenObserver_WhenEventHeartbeatAndLifetimeCloseOccur_ThenObservationsAreReported` | not applicable (deferred) | Same row. The values it compares (`Observation`, the types, `CloseReasonMaxDuration`) exist in this slice and their strings are checked against Go in `table_tests`. |

### `sse/handler_unstarted_store_test.go`

| Go test | Status | Reason |
|---|---|---|
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` | not applicable (deferred) | Row for `sse/handler.go`: all of this file. |

### `sse/test_helpers_test.go`

Holds no test function. Its helpers serve the tests above.

## Rust tests with no Go test behind them

Each of these was checked against the Go source or the generated tables. None asserts something Go does not do, with the one recorded exception below.

- Rust only, recorded in `MAPPING.md`: `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`. `Display` honours a width and a precision. Go has no counterpart. The rows for `ObservationType` and `CloseReason` say so, and those rows are still `proposed`.
- Rust only, a property of the derived traits and not of Go: the `Debug` text of `Observation` and the trait bounds in `tests/public_api.rs`; equality of `Observation` field by field; `Duration::MAX` kept by `with_defaults` (a Go `Duration` cannot hold it); the `source` of each error.
- Supported by the Go source and the tables: the edges of `Last-Event-ID` (`-0`, `+7`, `07`, the largest sequence, the refused forms), all in Go's list of 41 header values; `resume_after` with a negative sequence; the frame for the largest and smallest sequence, empty fields, bytes that are not UTF-8, and line ends written as they are; the heartbeat rule reported before the query options; the text `SSE QueryOptions: QueryOptions.AtLeastSequence must not be negative; it is -3`, which is `internal/store/query_options.go` line 46 behind the prefix of `sse/config.go`.

## Observations that do not change the verdict

1. The debt is large and has no owner yet. Of the 44 Go test cases in these files, 4 are ported whole, 13 are ported in part, 2 are left out for a recorded reason and 25 are wholly deferred. The row that holds the deferred ones has status `not yet mapped` and says the handler slice "has no ID yet". The reviewer definition allows "not applicable" for an item left out or a construct with no Rust form; a test deferred to a later slice is neither in the strict sense. I accepted it because the row names every test and every part owed, and because the scope given for this slice excludes the handler. The fidelity review of the handler slice must start from that row.
2. The part of `...ThenLiveTailIsDelivered` ported here checks only that `event_frame` writes the sequence and data it is given. It mirrors the two reads Go makes of the frame, with a sequence and schema type that are not Go's. The behaviour that test exists for is entirely deferred.
3. `golden/sse_internal.json` is written by hand with a test file copied into the Go package, not by `scripts/gen-golden`. It matched Go at this commit when regenerated. Nothing in the gate regenerates it, so a later change of the Go commit must repeat the hand run.
