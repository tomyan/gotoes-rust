Commit: 8a4c457beb5e8dd86ad74edb3d6e948293c4df30
Verdict: pass

# Slice Q1: fidelity review

Reviewed: the slice's net change, `git diff 878a09d^2 8a4c457`. That is
main at 66e355f compared with the reviewed commit, so slice C4's commits,
which arrived with the merge 878a09d, are left out. Go reference:
gotoesdev/gotoes at d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9. Nothing was
built or run. The review is from reading the code.

## 1. Go has no test of this behaviour

I searched Go for anything like a limit or a resume in queries and in
`eventclient`:

- `internal/store/store.go:26-70` `QueryOptions` has no limit field. Its
  only bound is `LatestN`, with the comment "max 100", and `ToSequence`.
- In `internal/eventclient` (`client_test.go`, `idempotency_test.go`,
  `unsupported_test.go`), no test truncates, cuts off, resumes or retries
  a query. "Retry" appears only in the idempotent `AddEvent` tests.
  `QueryEvents` (`client.go:132-160`) reads the whole response at once,
  and its `longPollStream` has no resume.
- Searching every `*_test.go` for `limit`, `resum`, `cut off` and
  `truncat` finds only control-event `ResumeAfterSeq`
  (`internal/eventserver`), PostgreSQL name-length limits
  (`internal/testutil`) and `Last-Event-ID` resumption
  (`sse/handler_resume_test.go`). None of these is a query limit or a
  resume of a historical query.

So the slice was right to port no Go test. Each new test file says so in
its header comment.

## 2. Go tests covering behaviour the slice touches

| Go test | Status | Rust test |
|---|---|---|
| `TestClient_QueryEvents` (`internal/eventclient/client_test.go:45`) | ported, unchanged | `gotoes-client` `tests/client/query.rs` `given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields` |
| `TestClient_Streaming` (`client_test.go:106`) | ported, unchanged | `gotoes-client` `tests/client/live.rs` (the test at line 114) |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption`, `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` (`unsupported_test.go`) | ported, unchanged (decision 26 departure, as before) | `gotoes-client` `tests/client/query_request.rs:105` |
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` (`sse/handler_resume_test.go:41`) | ported, unchanged | `gotoes-server` `src/resume/tests.rs`, `src/routes/stream/request_tests.rs:32` (neither file changed by the slice) |
| `internal/testutil/eventstore_test.go` tests and `TestExample_NewStyle` (run by `RunWithAllStores`) | ported, unchanged | `gotoes-testkit` `assert_all_stores` → `go_tests`. The slice adds `limit(factory)` after `go_tests`, which is left as it was. |
| `TestClient_AddEvent`, `TestClient_WaitForSequence`, idempotency tests | not touched by the slice | (unchanged) |

The net diff removes no test function and no assertion. Apart from the
five tests below, every change to an existing test adds `limit` to a
struct literal or to an "every field" or "every refusal" fixture
(`decode_tests.rs`, `table_tests.rs`, `go_form_tests.rs`,
`resolve_tests.rs`, `query_match/tests.rs`, `tests.rs`, `public_api.rs`,
`public_api_query.rs`). Each of these asserts more than before, not less.

### The five tests changed to a zero retry deadline

| Rust test | Go counterpart | Judgement |
|---|---|---|
| `tests/client/query.rs` `ends_with` (used by `given_a_response_that_ends_without_a_last_line_then_it_is_cut_off`, `..._breaks_then_it_is_a_transport_error`, `..._error_line_then_it_is_a_refusal_with_the_status_received`, `..._error_line_of_a_kind_the_client_does_not_know_then_it_keeps_its_text`, `given_lines_that_are_not_of_section_6_then_each_is_a_response_error`, and the cut-off case near line 150) | none. These tests come from `PROTOCOL.md` section 6. Go's client reads one JSON document and has no NDJSON line reader. | No Go assertion is lost. The error values, texts, kinds and statuses asserted are unchanged. See note A for the "not sent again" assertion. |
| `tests/client/query.rs` `given_a_body_quiet_for_the_request_timeout_then_it_is_a_timeout` | none (no streaming body or request timeout in Go's client) | Asserts the same: events `[1]`, then a transport timeout. The resume of a quiet body is covered by `resume.rs` `given_a_response_that_breaks_or_is_quiet_then_the_query_resumes`. |
| `tests/client/snapshot.rs` `given_a_snapshot_whose_read_fails_then_the_builder_is_not_called` | none (Go's `RunSnapshotAppendContract` has a single case, about a concurrent writer) | Asserts the same: `SnapshotError::Store(Error::Response)`, builder not called, one request. |
| `gotoes-server` `tests/errors/support.rs` `query_error` (used by `memory.rs` and `stand_in.rs`) | none: `tests/errors/main.rs` says "No Go test: Go has no server of this protocol". | Asserts the same error fields with `assert_came_back`. A zero deadline is needed so that a 5xx (now retried, decision 87) is the item. The settings it replaces were `Client::new`'s defaults (`tests/support/serve.rs:21-24`), so no other setting changes. |

**Note A (not about Go fidelity; for the lead).** Before Q1, a response
was never retried, and `ends_with`'s `assert_eq!(server.received().len(), 1)`
checked that an error line, or a line that is none of section 6's forms,
was not sent again. With `retry_deadline` zero, no second attempt can
start for any failure, so for those cases the assertion now always holds.
MAPPING's Q1 client row says these failures are not retried. Two other
tests still check part of this:

- An error line (and any `ControlFlow::Break(Some(Err))` from `line::read`)
  that was retried would fail `resume.rs`
  `given_a_limit_whose_response_ends_then_the_end_is_read_as_before`.
- A 4xx is covered by `given_a_4xx_after_a_cut_off_then_it_is_the_streams_error`.

No test with a non-zero deadline checks that a malformed line, a line
longer than `max_response_bytes`, or a 200 with the wrong `Content-Type`
is not sent again. A change that retried only those would pass every
test. Go has no retry at all, so no Go test is weakened. The gap is
against the MAPPING row only. A suggested fix is a `resume.rs` case with
the default deadline that asserts one request for each malformed form.

## 3. Coverage of the slice's MAPPING rows (area A, "A `limit` on a query, and resuming a historical query (slice Q1)")

| Row | Tests | Covered |
|---|---|---|
| `QueryOptions::limit`, `with_limit` | `gotoes` `query_options/tests.rs`, `tests/public_api.rs` | yes |
| Limit semantics per start / `LatestN` / `Now` / `to_seq`, historical and live | `gotoes-testkit` `contract/limit.rs` (Limit/Alone, EachStart, LatestN, ToSequence, LiveFromTheBeginning, LiveFromNow) with `fault_tests/limit_tests.rs` checking that each case rejects a store that drops or overshoots the limit | yes. The `at_least` clause ("still waited for and checked, whatever the limit leaves out") has no test. The memory store checks `at_least` before `read_events`, and the PostgreSQL wait is in a separate code path from the limit, so nothing found contradicts it. |
| Memory store | `gotoes-memorystore` `limit_tests.rs` (historical; live end and `is_terminated`; registration dropped; close before the limit gives `StreamClosed`; stays ended after close; `start_after` unchanged) | yes |
| PostgreSQL store | `database_tests/read_tests/limit_tests.rs` (250 rows, limits around the batch size of 100), `database_tests/live_tests/limit_tests.rs` (table rows and buffer counted together; from now; `LatestN`; stays ended) | yes for results. "No further query once at the limit" is not asserted directly. Always reading a full batch would return too many rows and fail the 250-row test. |
| Server routes | `gotoes-server` `routes/limit_tests.rs` (store asked with the limit; `{"done":true}`; 400 `invalid_query_options` for 0 and 2^32; `gotoes.stream_end` after the limit; `Last-Event-ID` keeps the limit; filter/map counts the events sent, historical and live) | yes |
| Wire option and conversion | `gotoes-protocol` `query/limit_tests.rs`, `decode_tests.rs`, `public_api_query.rs` | yes |
| Client request writes `limit` | `resume.rs` first-request options; `live_limit.rs` | yes |
| Client historical resume | `tests/client/resume.rs` (17 tests: resume after cut-off, limit remaining, `latest_n` remaining, min of `latest_n` and limit, `from_primary`/`at_least` kept, repeat before any event, 5xx, 5xx after cut-off, 4xx not retried, break/quiet, deadline and waits, deadline restarts after an event, end at the limit, error line after the limit, a repeated event is an error, fewer than n stored) | yes, apart from note A |
| Client live limit | `tests/client/live_limit.rs` | yes |
| Test kit cases | `contract/limit.rs`, `fault_tests/limit_tests.rs` (including `all_stores_runs_the_limit_cases`, `all_stores_names_a_limit_case`) | yes |

## 4. Rust tests asserting behaviour no Go test or source supports

All of slice Q1's new tests: `contract/limit.rs`,
`fault_tests/limit_tests.rs`, memory store `limit_tests.rs`, both PostgreSQL
`limit_tests.rs`, server `routes/limit_tests.rs`, protocol
`query/limit_tests.rs`, client `resume.rs` and `live_limit.rs`. Their
basis is founder decision 87 (`PLAN.md` section 12), not Go, and the
MAPPING section above records them as departures from Go and from
`PROTOCOL.md` section 6, for `GO-FINDINGS.md`. Within those rows I found
no assertion that goes beyond what the rows state.

## Result

No Go test is missing or weakened. Note A, and the untested `at_least`
clause of the limit row, are gaps against the MAPPING rows, not against
Go. They are passed to the lead and do not change the verdict.
