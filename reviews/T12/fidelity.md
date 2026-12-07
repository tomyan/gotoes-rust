Commit: fcc11be9ac6c69becf3459e3a10b07db41cabb4e
Verdict: pass

## Re-confirmation at fcc11be

`git diff 709fa09 fcc11be` changes only `PLAN.md`, `TIDY.md` and `reviews/T12/` (`adversary.md`, `cold.md`, `fidelity.md`). It comes from the merge of `origin/main` at `63c571c`. No `.rs` file, `Cargo.toml`, `.config/` file, `MAPPING.md` or `scripts/` file changed, so every ported test and its assertions are as they were at 709fa09. The `PLAN.md` change adds decisions 65 and 66. Decision 65 approves slice E5's rows and touches no test of this slice. Decision 66 approves `StoreErrorKind::WaitTimeout` paired with the protocol's `wait_timeout`, so the founder has now approved the `wait_timeout` tests listed under "Rust tests that assert behaviour beyond Go", together with decision 55. The `TIDY.md` change adds item 7, the test adversary's survivor K1 in `gotoes-testkit`. K1 is a gap in the kit's self-tests, not a Go test that was lost or weakened. The verdict stays pass.

The review at 709fa09 follows, unchanged.

Fidelity review of slice T12, second round. It covers the changes since the first round passed at `5f16a45` (`git diff 5f16a45 709fa09`), against Go at `d9c89c7` (`/home/user/gotoes`). Row numbers are of `MAPPING.md` at 709fa09.

`cargo test -p gotoes-server -p gotoes-client -p gotoes-protocol -p gotoes -p gotoes-testkit` at 709fa09: every test passed. No test is ignored.

## What changed since 5f16a45

| Change | Effect on the slice's ported tests |
|---|---|
| `gotoes-server`: `start_frame`, `error_frame` and `STREAM_END_FRAME` moved from `routes/stream/frames.rs` to `frame.rs`, and `one_line.rs` moved from `routes/` to the crate root | The functions have the same bodies. Only their place and visibility (`pub(crate)`) changed. No test changed. |
| `gotoes-server`: `check_filter_limits` moved from `routes/query.rs` to `routes/filter_limits.rs` | The function has the same body. No test changed. |
| `gotoes-server` integration tests: `errors/`, `reads/` and `stream/` `support.rs` call `tests/support/serve.rs` `serve_router` | `serve_router` has the same body as the three helpers it replaces (bind to `127.0.0.1:0`, spawn `axum::serve`, return `Client::new`). No assertion changed. |
| `gotoes`: `error/go_types.rs` and `go_types_tests.rs` renamed `write_types.rs` and `write_types_tests.rs`; `go_seq` moved to `error.rs` | The renamed files are 95% and 98% the same. The tests keep their Go comments (`errors_test.go`, `errors_classify_test.go`, `replica_behind_error_test.go`), and their assertions are unchanged. These are not T12's Go tests. The public surface lists the same items under the new path. |
| `gotoes` write-type tests use `crate::fixture_tests::seq` instead of a local `seq` | The shared helper (`tests/support/seq.rs`) has the same body, `Seq::try_from(value).expect(..)`. Only the panic text differs. |
| `gotoes-testkit`: `Fault::LiveFromNow` ends its stream at once when an event is already stored | This is a fault the kit's self-tests inject. It is not a Go test. `fault_tests.rs` `delivered_while_started_reads_what_was_stored_before_the_open` still requires the contract case to refuse the faulty store. The fault now fails that case at once and not at its deadline. The contract case `lifecycle::delivered_while_started` is unchanged. |
| `gotoes-testkit`: `lifecycle.rs` `WAKE` removed; `lifecycle_close.rs` uses `CLOSE_WAKE_BOUND` | `WAKE` was defined as `CLOSE_WAKE_BOUND`, so the deadline is the same. |
| `.config/nextest.toml` `test-threads = 8`, `FACTORY.md` | Concurrency of the run only. No test is skipped or loosened. |
| `MAPPING.md` row 433: "reported to Go" is now "`GO-FINDINGS.md` section 11" | Wording only. The row's behaviour is unchanged. |

None of the slice's test files changed between 5f16a45 and 709fa09: `routes/stream/request_tests.rs`, `resume/tests.rs`, `table_tests.rs`, `routes/wait_tests.rs`, `routes/error_body_tests.rs`, `tests/reads/read.rs`, `gotoes-client/tests/client/read.rs` and `tests/client/errors.rs`, the `gotoes-protocol` `error_body/tests.rs`, and `gotoes` `error/tests.rs` and `tests/public_api_errors.rs`.

## Go tests and their status

These are unchanged from the first round. Each Rust test still has its Go name in a comment.

### `sse` Last-Event-ID handling

| Go test or case | Status | Rust test |
|---|---|---|
| `sse/handler_resume_test.go` `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, all 7 `initialSelectorCases(1000)` | ported | `routes/stream/request_tests.rs` `given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it` (Go name at line 31) |
| `assertResumeOptions`: no selector other than the cursor is kept | ported | The route test above, and `table_tests.rs` `given_each_configuration_and_sequence_then_the_resumed_options_are_gos` (rows 372, 419) |
| `sse/handler_stream_test.go` `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported | `routes/stream/request_tests.rs` `given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence` (Go name at line 69) |
| `sse/handler_authorisation_test.go` `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery`, cases `not-a-sequence` and `-1` | ported | `routes/stream/request_tests.rs` `given_an_invalid_last_event_id_then_it_is_refused_before_any_query` (line 121), and `resume/tests.rs` `given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text` (line 20) |
| `sse/query_options.go` `streamOptions`: an empty header is no header | ported | `resume/tests.rs` `given_no_header_or_an_empty_one_then_there_is_no_resume`, and `request_tests.rs` `given_an_empty_or_zero_last_event_id_...` |
| `streamOptions`: `ParseInt` base 10, refusal below 0, 0 as a resume from the first event | ported | `resume/tests.rs` `given_a_sequence_then_the_resume_is_after_it_and_zero_is_the_beginning` and the not-text, tab, overflow and source tests; `request_tests.rs` for `0`, `-0`, `+0`, `000` |
| `golden/sse_internal.json` `stream` cases | ported | `table_tests.rs` `given_each_last_event_id_then_it_is_read_as_go_reads_it`, counts pinned (609 refused, 63 not a header value) |
| `golden/sse_internal.json` `resume` cases | ported | `table_tests.rs` `given_each_configuration_and_sequence_then_the_resumed_options_are_gos` (row 372) |
| Go's store refusals of `FromPrimary` and `AtLeastSequence` with `Stream` on the configured options | not applicable | Rows 371 and 373. The refusal in the request is still ported by `request_tests.rs` `given_options_the_store_refuses_on_a_live_query_then_they_are_refused_before_any_query`. |
| `sse/config_test.go` `TestNewHandler_GivenConflictingStartSelectors_...` (3 cases) | ported | `table_tests.rs` `given_each_configuration_then_go_accepts_exactly_those_that_can_be_built` |

### eventserver and eventclient wait

| Go test | Status | Rust test |
|---|---|---|
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence` | ported | `routes/wait_tests.rs` `given_an_appended_sequence_then_it_is_204_with_no_body` (line 38), and `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails` (line 65) |
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence_Timeout` | ported | `routes/wait_tests.rs` `given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal` (line 62), and `tests/reads/read.rs` `given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal` |
| `internal/eventclient/client_test.go` `TestClient_WaitForSequence` | ported | `gotoes-client/tests/client/read.rs` `given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error` (line 179), and `tests/reads/read.rs` (above) |
| `internal/testutil/eventstore_test.go` `TestWaitForSequence` (memory-client-server store) | ported | `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails` |
| `internal/eventserver/flexible_store_test.go` `TestFlexibleStore_WaitForSequence` | not applicable | Go's prototype wrapper; no row of this slice ports it. |
| The PostgreSQL store's own wait deadline | not applicable | Row 436; deferred to slice E5 (rows 80, 433). |

## Rust tests that assert behaviour beyond Go

Unchanged from the first round. All come from founder decision 55 and are recorded in `MAPPING.md` (rows 80, 407, 433, 436, 926, 941): `routes/wait_tests.rs` `given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`, the `wait_timeout` wire-kind tests in `routes/error_body_tests.rs` and `gotoes-protocol` `error_body/tests.rs`, the kind-name tests in `gotoes` `error/tests.rs` and `tests/public_api_errors.rs`, and the client's `WaitTimeout` tests. The changes since 5f16a45 add no such test.

## Findings

Nothing is missing or weakened. The changes since 5f16a45 move code and test helpers without changing any assertion. No ported test lost its Go name. The `LiveFromNow` fault change makes a kit self-test fail sooner. The self-test still requires the contract suite to refuse the faulty store.
