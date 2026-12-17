Commit: a1915e911d09f081b026dc01aabe95c6497e5a08
Verdict: pass

# Slice Q1: fidelity review

Reviewed: the slice's net change, `git diff 878a09d^2 a1915e9`. That is
main at 66e355f compared with the reviewed commit, so slice C4's commits,
which arrived with the merge 878a09d, are left out. This review first
covered 8a4c457 and then re-checked `git diff 8a4c457 a1915e9`, the fixes
from the first-round reviews (section 5). Go reference: gotoesdev/gotoes
at d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9. Nothing was built or run.
The review is from reading the code.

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
| `tests/client/query.rs` `ends_with` (used by the cut-off, break, error-line, unknown-kind error-line and section-6-violation tests) | none. These tests come from `PROTOCOL.md` section 6. Go's client reads one JSON document and has no NDJSON line reader. | No Go assertion is lost. The error values, texts, kinds and statuses asserted are unchanged. With a zero deadline, `received().len() == 1` always holds; the non-retry it used to check is now covered with a 10 s deadline (section 5). |
| `tests/client/query.rs` `given_a_body_quiet_for_the_request_timeout_then_it_is_a_timeout` | none | Asserts the same: events `[1]`, then a transport timeout. The resume is covered in `resume.rs`. |
| `tests/client/snapshot.rs` `given_a_snapshot_whose_read_fails_then_the_builder_is_not_called` | none (Go's `RunSnapshotAppendContract` has a single case, about a concurrent writer) | Asserts the same: `SnapshotError::Store(Error::Response)`, builder not called, one request. |
| `gotoes-server` `tests/errors/support.rs` `query_error` (used by `memory.rs` and `stand_in.rs`) | none: `tests/errors/main.rs` says "No Go test: Go has no server of this protocol". | Asserts the same error fields with `assert_came_back`. The settings it replaces were `Client::new`'s defaults, so no other setting changes. |

## 3. Coverage of the slice's MAPPING rows (area A, "A `limit` on a query, and resuming a historical query (slice Q1)")

| Row | Tests | Covered |
|---|---|---|
| `QueryOptions::limit`, `with_limit` | `gotoes` `query_options/tests.rs`, `tests/public_api.rs` | yes |
| Limit semantics per start / `LatestN` / `Now` / `to_seq`, historical and live | `gotoes-testkit` `contract/limit.rs` with `fault_tests/limit_tests.rs` | yes |
| `at_least` still checked under a limit | memory store `limit_tests.rs` `given_a_limit_with_at_least_then_at_least_is_still_checked_and_the_limit_applied` | yes (added at a1915e9) |
| Memory store | `gotoes-memorystore` `limit_tests.rs` (historical; live end and `is_terminated`; registration dropped; close gives `StreamClosed` on every poll and is not counted; stays ended after close; `start_after` unchanged) | yes |
| PostgreSQL store | `read_tests/limit_tests.rs` (250 rows, limits around the batch size); `live_tests/limit_tests.rs` (table rows and buffer counted together; a page of several rows; from now; `LatestN`; stays ended; batch size the smaller of 100 and what remains; a buffered event that does not read is not counted) | yes |
| Server routes | `gotoes-server` `routes/limit_tests.rs` (store asked with the limit; `{"done":true}`; 400 `invalid_query_options` for 0 and 2^32; `gotoes.stream_end` after the limit; `Last-Event-ID` keeps the limit; filter/map counts the events sent, historical and live, including the limit's last event being the last stored) | yes |
| Wire option and conversion | `gotoes-protocol` `query/limit_tests.rs`, `decode_tests.rs`, `public_api_query.rs` | yes |
| Client request writes `limit` | `resume.rs` first-request options; `live_limit.rs` | yes |
| Client historical resume | `tests/client/resume.rs` (cut-off, limit remaining, `latest_n` remaining in both orders, `from_primary` and `at_least` kept, repeat before any event, 5xx, 5xx after cut-off, 4xx not retried, protocol violations not retried, break and quiet, deadline and waits, deadline restarts after an event, first response quiet past the deadline resumed once, end at the limit, error line after the limit, a repeated event is an error, fewer than n stored) | yes |
| Client live limit | `tests/client/live_limit.rs` | yes |
| Test kit cases | `contract/limit.rs`, `fault_tests/limit_tests.rs` | yes |

## 4. Rust tests asserting behaviour no Go test or source supports

All of slice Q1's new tests: `contract/limit.rs`,
`fault_tests/limit_tests.rs`, memory store `limit_tests.rs`, both PostgreSQL
`limit_tests.rs`, server `routes/limit_tests.rs`, protocol
`query/limit_tests.rs`, client `resume.rs` and `live_limit.rs`. Their
basis is founder decision 87 (`PLAN.md` section 12), not Go, and the
MAPPING section above records them as departures from Go and from
`PROTOCOL.md` section 6, for `GO-FINDINGS.md`. Within those rows I found
no assertion that goes beyond what the rows state. This includes the
resume window as a1915e9 restates it in MAPPING (the deadline counted
from the first interruption since the response opened or since the last
event yielded).

## 5. Changes since 8a4c457 (`git diff 8a4c457 a1915e9`)

- The first round's note A (that a malformed response is not sent again
  had no test with a non-zero deadline) is resolved. `resume.rs`
  `given_a_response_the_protocol_does_not_allow_then_it_is_not_sent_again`
  covers a line that is not JSON, a line over `max_response_bytes`, a
  wrong `Content-Type` and an event that does not read. Each runs with a
  10 s deadline and a following good step, and asserts `Error::Response`
  and one request.
- The untested `at_least` clause is resolved by the memory store test
  above.
- The PostgreSQL batch size is now asserted directly
  (`given_a_limit_then_a_batch_is_the_smaller_of_100_and_what_remains`).
- The cold fixes have tests:
  - The client's resume window:
    `given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed`.
  - The PostgreSQL count of an unreadable buffered event:
    `given_a_buffered_event_that_does_not_read_then_it_is_not_counted_against_the_limit`.
- The diff removes no test and no assertion. It adds nothing that touches
  a Go-ported test.

## Result

No Go test is missing or weakened, and the gaps found at 8a4c457 against
the MAPPING rows now have tests.
