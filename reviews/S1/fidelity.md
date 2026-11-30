Commit: 0435139e00bb54076c0607172eee6344b74a6c19
Verdict: pass

# Fidelity review of slice S1 (SSE frames and resume options), on main

Reviewed at `0435139e00bb54076c0607172eee6344b74a6c19` against base `a5feaf35c5edd2525568868b541a95b42f42a6ca` (main), with the Go reference `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`, the commit in `golden/SOURCE`.

Nothing in the slice's scope is missing or weakened. Every Go assertion that can be made without a served request has a Rust test with the same inputs and the same expected result. Every Go assertion that needs a served request is named in the `MAPPING.md` row for `sse/handler.go` as owed by the handler slice.

## What was checked, and how

- Listed every test function and table case in the seven Go test files of package `sse` at 9bdd029 (44 cases), and read the four files with assertions that this slice can port in full. Package `sse` and `internal/store` are unchanged between 9bdd029 and the Go checkout's HEAD.
- Read every Rust test in the crate: `src/frame/tests.rs`, `src/resume/tests.rs`, `src/settings/tests.rs`, `src/observability/tests.rs`, `src/table_tests.rs`, `tests/public_api.rs`.
- Compared `d8e026b` with `4ffe206`, which passed fidelity on the shared branch. In `crates/gotoes-server/src`, only the comment above `given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it` changed, and no assertion changed. At `d8e026b`, `golden/sse.json`, `golden/sse_internal.json` and `golden/gen/sse_gen_test.go.txt` were byte for byte the same as at `4ffe206`.
- Compared `3893356` with `d8e026b`, which passed this review before. The changes are:
  - a new test in `src/resume/tests.rs`, `given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`;
  - two header values added to `golden/gen/sse_gen_test.go.txt`: `18446744073709551623` (2^64 + 7) and `-18446744073709551609`;
  - `golden/sse_internal.json` regenerated;
  - the expected counts in `src/table_tests.rs` raised from `21 * 41` to `21 * 43` stream cases and from `21 * 29` to `21 * 31` refusals.

  No library code changed, and no assertion was removed or loosened. The counts went up by exactly the two new IDs times the 21 configurations. A comparison of the two tables case by case found:
  - 0 stream cases removed;
  - 42 stream cases added, all refusals with status 400 and the message `invalid Last-Event-ID`, which is what Go's `strconv.ParseInt` range error leads to;
  - `options`, `heartbeat_hex`, `frames` and `resume` unchanged.

  `golden/sse.json`, `golden/SOURCE` and `golden/gen/main.go` are unchanged since `d8e026b`.
- Compared `0435139` with `3893356`, which passed this review before. The changes are:
  - the overflow test now builds 2^p + 7 as a decimal string by repeated doubling. Its range of p widens from 63..=127 to 63..=300. The values for 63..=127 are the same numbers as before, and the four written forms and the 41-, 60- and 100-digit numbers are kept.
  - a new test checks that the helper is right: `given_the_decimal_doubling_then_it_writes_powers_of_two_plus_seven` checks p = 0, 10, 63 and 128. I checked that 2^128 + 7 = `340282366920938463463374607431768211463`, and that no `u8` sum in the helper can overflow (at most 9 * 2 + 1 and 9 + 7).
  - one more header value, `340282366920938463463374607431768211463` (2^128 + 7), added to `golden/gen/sse_gen_test.go.txt`, with `golden/sse_internal.json` regenerated;
  - the counts in `src/table_tests.rs` raised to `21 * 44` stream cases and `21 * 32` refusals;
  - the count in the `MAPPING.md` row for `sse.streamOptions` changed to 2972, which is 2 * 1024 + 21 * 44.

  No library code changed, and no assertion was removed or loosened. A comparison of the tables at `3893356` and `0435139`, case by case, found:
  - 0 stream cases removed;
  - 21 stream cases added, all for 2^128 + 7, and all refusals with status 400 and `invalid Last-Event-ID`;
  - `options`, `heartbeat_hex`, `frames` and `resume` unchanged.

  `golden/sse.json`, `golden/SOURCE` and `golden/gen/main.go` are unchanged.
- Checked that the diff of `golden/gen/main.go` from base to this commit adds only S1's code: the `sse`, `authorise`, `memorystore`, `context` and `net/http` imports, the `writeCompact(..., "sse.json", sseCases())` call, `namedValue`, `sseTable`, `sseCases` and `sseConfigError`.
- Regenerated the tables from a clean clone of the Go checkout at 9bdd029, in a scratch directory. `golden/gen/main.go` and its output have not changed since `d8e026b`, so its run there still holds for this commit. I ran `golden/gen/sse_gen_test.go.txt` again from `0435139`.
  - `golden/gen/main.go`, run as `scripts/gen-golden` runs it, under `internal/zz_goldengen`. All eleven JSON files it writes are byte for byte the committed ones, `sse.json` included (sha256 `70d1e3ac...9670`).
  - `golden/gen/sse_gen_test.go.txt` from this commit, run with the commands in its header (`GOTOES_SSE_GOLDEN=... go test ./sse -run '^TestZZWriteSSEGolden$' -count=1`). The output is byte for byte the committed `golden/sse_internal.json` at `0435139` (sha256 `8d0afb3f...6dd6`).
- Ran `cargo test -p gotoes-server` under `timeout`, with the build output kept outside the checkout. 42 unit tests and 8 public API tests passed and none was ignored. The crate has no `#[ignore]`, `#[should_panic]` or `#[allow]`.
- Ran Go's `fmt` on the four values that the width and precision test formats (`%16s`, `%-12s`, `%.5s`). Go gives the same text as the Rust test expects.

Not checked: I did not run Go's own `sse` test suite, and there is no Rust handler yet for the deferred assertions to run against.

## Go tests and their status

"Deferred" below means not applicable to this slice. The reason is in the `MAPPING.md` row "`sse.NewHandler`, `handler.ServeHTTP`, ... (`sse/handler.go`)", which names each test, or the part of a test, that the handler slice owes.

### `sse/config_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError`, "missing store" | not applicable (deferred) | The row for `sse/handler.go`, and the row for `Config.Store`, `Subscriber`, `ReadScope`, `Narrowing`, `MarshalData`, `Observe`. |
| same, "missing subscriber resolver" | not applicable (deferred) | Same rows. |
| same, "missing read-scope resolver" | not applicable (deferred) | Same rows. |
| same, "non-positive heartbeat" | ported | `settings::tests::given_a_heartbeat_of_zero_when_validated_then_it_is_refused`. Go checks only that an error comes back. Rust also checks the variant and the text, so it is stricter. `table_tests::given_each_configuration_when_validated_then_the_result_is_gos` also covers the 1030 configurations with a heartbeat of zero. |
| same, "negative maximum connection duration" | not applicable (left out) | Row "`Config.validate`: ... must not be negative", status `left out`. `std::time::Duration` cannot be negative. |
| same, "negative write timeout" | not applicable (left out) | Same row. |
| same, "missing data marshaller" | not applicable (deferred) | Same rows as "missing store". |
| `TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError`, "FromNow and LatestN" | ported | `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`. It asserts Go's two substrings, and also the whole text. Mask 72 in the table test. |
| same, "FromNow and SinceSequence" | ported | Same test, with `since_sequence` 1 as in Go. Mask 9 in the table test. |
| same, "FromTime and FromInterval" | ported | Same test. Go uses a time one hour ago and Rust uses the Unix epoch. The rule does not read the value. Mask 6 in the table test. |

Both Go tests also assert that the handler returned is nil. That assertion has no Rust form, because a `Result` holds either an error or a value, never both.

### `sse/handler_resume_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, "SinceSequence" | ported (the options); the frame and the count of queries deferred | `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`. Its `assert_resume_options` checks everything Go's `assertResumeOptions` checks except the query count: the cursor, the five cleared selectors, `stream`, and the upper bound. The query count is deferred. |
| same, "FromNow" | ported (options); rest deferred | Same test. |
| same, "FromTime" | ported (options); rest deferred | Same test. |
| same, "FromInterval" | ported (options); rest deferred | Same test. |
| same, "FromLatestSchemaType" | ported (options); rest deferred | Same test, with `test_event_v1` as in Go. |
| same, "LatestN" | ported (options); rest deferred | Same test, with 2 as in Go. |
| same, "FromNow with a ToSequence upper bound" | ported (options); rest deferred | Same test, with the upper bound 1000 as in Go. |

`table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos` also covers all seven cases, comparing whole values against Go's for 2972 calls. Rust's cursor is `"5"`, where Go's is the sequence the store returned. The function's result does not depend on which value is used.

### `sse/handler_stream_test.go`

| Go test | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported (the options of the two queries); the frames and the count of two queries deferred | `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`. It checks `since_sequence` 1 and then 2, and `stream` set on both, as Go does. |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported (the bytes, and that there is no `id:`); writing the frame when the interval passes deferred | `frame::tests::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor` and `table_tests::given_the_heartbeat_frame_then_it_is_gos`. |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported (the two reads of the frame); live delivery deferred | `frame::tests::given_an_event_then_the_frame_holds_its_sequence_line_and_its_data`. |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | not applicable (deferred) | Named in the row for `sse/handler.go`. |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported (the whole frame); the three response headers deferred | `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`, with the same schema type, data and expected bytes as Go. `table_tests::given_each_event_then_its_frame_is_gos` also checks 206 frames. |

### `sse/handler_authorisation_test.go`

| Go test and case | Status | Rust test or reason |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery` (7 cases: empty filters, empty owners, empty owner value, wildcard owner, wildcard alongside concrete owner, invalid branch alongside valid branch, resolver denial) | not applicable (deferred) | Row for `sse/handler.go`, which defers all of this file. |
| `TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying` | not applicable (deferred) | Same row. |
| `TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered` | not applicable (deferred) | Same row. |
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | not applicable (deferred) | Same row. |
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery`, "not-a-sequence" | ported (status 400); that no query is made deferred | `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`. It also checks the message, so it is stricter than Go. The table test covers it as well. |
| same, "-1" | ported (status 400); that no query is made deferred | Same test. `tests/public_api.rs`, `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`, also covers it. |

### `sse/handler_hardening_test.go`

| Go test | Status | Reason |
|---|---|---|
| `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses` | not applicable (deferred) | Row for `sse/handler.go`, which defers all of this file. |
| `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` | not applicable (deferred) | Same row. |
| `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_ThenReconnectResolvesScopeAndIsDenied` | not applicable (deferred) | Same row. |
| `TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming` (4 cases: grant branches, grant selector values, narrowing branches, narrowing selector values) | not applicable (deferred) | Same row. |
| `TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain` | not applicable (deferred) | Same row. |
| `TestHandler_GivenObserver_WhenEventHeartbeatAndLifetimeCloseOccur_ThenObservationsAreReported` | not applicable (deferred) | Same row. The values it compares exist in this slice, and `table_tests` checks their strings against Go. |

### `sse/handler_unstarted_store_test.go`

| Go test | Status | Reason |
|---|---|---|
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` | not applicable (deferred) | Row for `sse/handler.go`, which defers all of this file. |

### `sse/test_helpers_test.go`

This file holds no test function. Its helpers serve the tests above.

### Count

Of the 44 Go cases: 4 are ported in full, 13 are ported in part with the rest deferred, 2 are left out under a `left out` row, and 25 are deferred in full. None is missing or weakened.

## Rust tests with no Go test behind them

I checked each of these against the Go source or the regenerated tables. None asserts behaviour that Go does not have.

- `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`. No Go test or golden table records this, and `MAPPING.md` says so in the rows for `ObservationType` and `CloseReason`. The test's new comment says that Go's `fmt` pads and cuts these string types the same way. I confirmed it at 9bdd029: `fmt.Printf("%16s|%-12s|%.5s|%.5s", ...)` on the same four values prints `    stream_ended|event_sent  |write|heart`, which is what the Rust test expects.
- Properties of the derived traits, not of Go: the `Debug` text and trait bounds in `tests/public_api.rs`, field-by-field equality of `Observation`, `Duration::MAX` kept by `with_defaults`, and the `source` of each error. The `source` of `StreamSettingsError::QueryOptions` matches Go's `%w` wrapping.
- Supported by the Go source and the tables:
  - the edge cases of `Last-Event-ID`, all among Go's 44 header values in `sse_internal.json`;
  - `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, new since `d8e026b`. It tries 2^p + 7 for p from 63 to 300, each written bare, with `-`, with `+` and with leading zeros, and numbers of 41, 60 and 100 digits. Every value is outside `int64`, so Go's `strconv.ParseInt` refuses it with a range error, and `stream_options` turns that into a 400. The regenerated table records three of these values as Go refusals: `18446744073709551623`, `-18446744073709551609` and `340282366920938463463374607431768211463`. The other values follow from the same Go rule.
  - `resume::tests::given_the_decimal_doubling_then_it_writes_powers_of_two_plus_seven`, new since `3893356`. It checks only the test helper's arithmetic and asserts nothing about Go's behaviour.
  - `resume_after` with negative and extreme sequences;
  - frames for the extreme sequences, for empty fields, for bytes that are not UTF-8, and for line ends written as they are;
  - the heartbeat rule reported before the query options;
  - the `AtLeastSequence` text behind the `SSE QueryOptions: ` prefix.

## Observations that do not change the verdict

1. Deferred work is still large and has no slice to own it yet: 25 cases are deferred in full and 13 in part. All of it sits in a `MAPPING.md` row with status `not yet mapped`, which says the handler slice "has no ID yet". Strictly, a test deferred to a later slice is neither an item left out nor a construct with no Rust form. I accepted it, as the review at `4ffe206` did, for two reasons. The row names every test and every part of a test that is owed, and this slice's scope excludes the handler. The handler slice's fidelity review must start from that row.
2. `golden/sse_internal.json` comes from a hand run and not from `scripts/gen-golden`, and nothing in the gate regenerates it. It matches Go at 9bdd029. If the Go commit changes, the hand run in the header of `golden/gen/sse_gen_test.go.txt` must be repeated.
