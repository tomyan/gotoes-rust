Commit: 5f16a450f8567184e72685ecc23bb114f67added
Verdict: pass

Fidelity review of slice T12 (`git diff origin/main...5f16a45`) against Go at `d9c89c7` (`/home/user/gotoes`). Row numbers are of `MAPPING.md` at 5f16a45.

`cargo test -p gotoes-server -p gotoes-client -p gotoes-protocol -p gotoes` at 5f16a45: every test passed. No test is ignored.

## Go tests and their status

### `sse` Last-Event-ID handling

| Go test or case | Status | Rust test |
|---|---|---|
| `sse/handler_resume_test.go` `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, all 7 `initialSelectorCases(1000)` (SinceSequence 0, FromNow, FromTime, FromInterval, FromLatestSchemaType, LatestN, FromNow + ToSequence 1000) | ported | `routes/stream/request_tests.rs` `given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it`. All 7 selectors come from the request's query. It checks that the next granted event (3) is the first event frame, that exactly one query is made, that the start is `AfterSeq(1)`, that the query is live, and that `to_seq` is kept. Not changed by this slice. Its duplicate at the `stream_options` level, `resume/tests.rs` `given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`, was removed together with the function (row 371). |
| `assertResumeOptions`: no selector other than the cursor is kept | ported | The route test above compares `start` with one value. `QueryOptions` holds a single `Start`, so no other selector can be left. `table_tests.rs` `given_each_configuration_and_sequence_then_the_resumed_options_are_gos` checks `resumeAfter` against Go's golden cases. It is unchanged; rows 372 and 419 cover it. |
| `sse/handler_stream_test.go` `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported | `routes/stream/request_tests.rs` `given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence`. It checks the first connection's frame 2, the reconnect's frame 3, the two query starts `AfterSeq(1)` and `AfterSeq(2)`, and that both queries are live. The configured rewind is now the request's `since_sequence` (row 418). The removed `stream_options` duplicate was `given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`. |
| `sse/handler_authorisation_test.go` `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery`, cases `not-a-sequence` and `-1` | ported | `routes/stream/request_tests.rs` `given_an_invalid_last_event_id_then_it_is_refused_before_any_query`. It checks both Go cases, plus `1.5`, an overflow and a non-text byte. It asserts 400, kind `invalid_request`, Go's text `invalid Last-Event-ID`, and that no query is made. It also sends `from_primary: true`, so the header is refused before the options are, as Go orders it. The reading on its own is checked by `resume/tests.rs` `given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text`, which keeps both Go cases, the variant and the text. Its old status assertion is gone with `status()`, and the route test still holds the 400. |
| `sse/query_options.go` `streamOptions`: an empty header is no header | ported | `resume/tests.rs` `given_no_header_or_an_empty_one_then_there_is_no_resume`, and `request_tests.rs` `given_an_empty_or_zero_last_event_id_...` |
| `streamOptions`: `ParseInt` base 10, refusal of a value below 0, and 0 as a resume from the first event | ported | `resume/tests.rs`: `given_a_sequence_then_the_resume_is_after_it_and_zero_is_the_beginning` (12, 1, `i64::MAX`, 0), the tests for not-text, tab, overflow and the source (unchanged except for the call they make), and `request_tests.rs` for the zero forms `0`, `-0`, `+0` and `000` |
| `golden/sse_internal.json` `stream` cases (Go's `streamOptions`, every mask × Last-Event-ID) | ported | `table_tests.rs` `given_each_last_event_id_then_it_is_read_as_go_reads_it`. It now goes through every case, including the masks that have no form. For each case it checks that Go refuses exactly when `resume_start` refuses, with the same text and status 400, and otherwise resumes after the same sequence or gives no resume. The counts are pinned: 609 refused and 63 that are not a header value. The configured options are no longer compared, because they have no form (row 371). |
| `golden/sse_internal.json` `resume` cases (Go's `resumeAfter`) | ported | `table_tests.rs` `given_each_configuration_and_sequence_then_the_resumed_options_are_gos`, unchanged (row 372) |
| Go's store refusals of `FromPrimary` and `AtLeastSequence` with `Stream` (decision 26) on the configured options | not applicable | Rows 371 and 373: nothing configures a historical read any more. The refusal in the request is still ported by `request_tests.rs` `given_options_the_store_refuses_on_a_live_query_then_they_are_refused_before_any_query`, with Go's texts. |
| `sse/config_test.go` `TestNewHandler_GivenConflictingStartSelectors_...` (3 cases) | ported (unchanged) | `table_tests.rs` `given_each_configuration_then_go_accepts_exactly_those_that_can_be_built`. Only the unused `QueryOptions` value was dropped from it. The check that the mask has no form, and Go's refusal, are both kept. |

The tests this slice removed checked a public function and fields, `stream_options`, `StreamSettings::query_options`, `StreamRequestError::status` and `Error::StreamRequest`, which founder decision 52 removed. Rows 371, 373, 380 and 387 record the removal. Each Go behaviour those tests stood for is still asserted at the route or by the crate-private reading, as the table above shows. None was lost.

### eventserver and eventclient wait

| Go test | Status | Rust test |
|---|---|---|
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence` | ported | `routes/wait_tests.rs` `given_an_appended_sequence_then_it_is_204_with_no_body`, and `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails`. Both are unchanged. |
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence_Timeout` (500, not a timeout, with the text `sequence 999999 not yet available`) | ported | `routes/wait_tests.rs` `given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal`, and `tests/reads/read.rs` `given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal`. Both still assert 500 `internal`, kind `Other` and the text. Decision 55 did not change this. |
| `internal/eventclient/client_test.go` `TestClient_WaitForSequence` | ported | `gotoes-client/tests/client/read.rs` `given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error`, and `tests/reads/read.rs` (above). Go only requires an error. Rust asserts more: the kind is now `WaitTimeout` where it was `Other` (decision 55). That is a change of the expected kind, not a weakening. |
| `internal/testutil/eventstore_test.go` `TestWaitForSequence` (memory-client-server store) | ported | `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails`, unchanged |
| `internal/eventserver/flexible_store_test.go` `TestFlexibleStore_WaitForSequence` | not applicable | Not touched by this slice. The flexible store is Go's prototype wrapper, and no row of this slice ports it. |
| The PostgreSQL store's own wait deadline | not applicable | Row 436, "Not ported: the PostgreSQL store's own wait deadline (phase E)". Rows 80 and 433, and `TIDY.md` 2026-12-06 item 2, defer it to slice E5. |

### Test helper swap

The local `seq` helpers were replaced with `gotoes_testkit::seq`, which has the same body (`Seq::try_from(value).expect(..)`). `assert_value_type` was replaced with `gotoes_testkit::assert_value_type`, which has the same bounds. No assertion changed.

## Rust tests that assert behaviour beyond Go

All of these come from founder decision 55. None comes from Go, and Go's prototype answers the opposite in one respect. Each is recorded in `MAPPING.md`, so none is a fidelity failure:

- `routes/wait_tests.rs` `given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`: when the store gives `StoreErrorKind::WaitTimeout` before the route's limit, the answer is 408 `wait_timeout` with the store's text. Go's prototype answers 500 for its PostgreSQL store's untyped deadline error. Rows 433 and 436 list this as "New ... since slice T12 (decision 55)".
- `routes/error_body_tests.rs`: `WaitTimeout` maps to the wire kind `wait_timeout`. `gotoes-protocol` `error_body/tests.rs`: `wait_timeout` is a paired kind, which makes 13 (rows 407 and 926).
- `gotoes` `error/tests.rs` and `tests/public_api_errors.rs`: the new kind is named `wait_timeout` (row 80).
- `gotoes-client` `tests/client/errors.rs`, `tests/client/read.rs` and `gotoes-server` `tests/reads/read.rs` `given_a_wait_that_does_not_end_then_the_client_has_wait_timeout`: a client reads 408 `wait_timeout` as kind `WaitTimeout` (row 941).

## Findings

Nothing is missing or weakened. The Go tests above that are not applicable each have their reason in a `MAPPING.md` row (371, 373, 436).
