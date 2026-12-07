Commit: 15bc4ab684c274632931b8287b58bd89ac906259
Verdict: pass

# Slice T16: fidelity review

Base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e. Go reference `/home/user/gotoes` at d9c89c7.
The slice changes test files only: `crates/gotoes-client/tests/client/{live_errors,live_timing,query,read,retry,support}.rs`.
It changes no library code.
`cargo test -p gotoes-client --test client` at 15bc4ab, run with its own target directory: 153 passed, 0 failed, 0 ignored.

## Go tests of `internal/eventclient` at d9c89c7

The diff does not touch `append.rs`, `live.rs` or `query_request.rs`. In `read.rs` and `query.rs` it only adds lines, apart from the one test reviewed below. So every port that existed before the slice is still there unchanged.

| Go test | File | Status | Rust test |
|---|---|---|---|
| `TestClient_AddEvent` | client_test.go | ported (unchanged) | `append.rs:25` |
| `TestClient_QueryEvents` | client_test.go | ported (unchanged) | `query.rs:75` |
| `TestClient_Streaming` | client_test.go | ported (unchanged) | `live.rs:114` |
| `TestClient_WaitForSequence` | client_test.go | ported (unchanged) | `read.rs:179`; also `gotoes-server/tests/reads/read.rs:65` |
| `TestClientAddEvent_GivenAnIdenticalRetry_WhenAppended_ThenReturnsTheOriginalSequenceAsSuccess` | idempotency_test.go | ported (unchanged) with the protocol's answer, as `MAPPING.md` row "Go's tests of `internal/eventclient`" states | `append.rs:234` |
| `TestClientAddEvent_GivenAConflictingRetry_WhenAppended_ThenReturnsATypedConflict` | idempotency_test.go | ported (unchanged) | `append.rs:272` |
| `TestClientAddEventBatch_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | unsupported_test.go | not applicable: `MAPPING.md` row "Go's tests of `internal/eventclient` at `d9c89c7`" (the protocol has the route, section 5) | none |
| `TestClientGetEventBySeq_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | unsupported_test.go | not applicable: the same row (section 9) | none |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` | unsupported_test.go | not applicable: `MAPPING.md` stream-tests row (section 6 carries the option). A replacement test checks that the option is sent. | `query_request.rs:105` |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` | unsupported_test.go | not applicable: the same row | `query_request.rs:106` |

Missing: none. Weakened: none.

Go's client has no retry, reconnect or per-attempt deadline (`internal/eventclient/README.md`). So no Go test covers the slice's subject. Each new assertion was checked against the approved rows and decisions instead (next section).

`PROTOCOL.md` is not in this environment (it lives in gotoesdev/gotoes-meta). Its section 7 numbers were read from the `MAPPING.md` rows that quote them. Those rows are the retries row, the §7 live stream row and the §2/§9 `Settings` row. Their status column says `proposed`, as every row in the file does. They are the merged rows of slices K1 and K2, and `PLAN.md` decision 63 settles K2's choices.

## Changed tests: weakened or not

| Test | Change | Finding |
|---|---|---|
| `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout` | The server's answer moves from 300 ms to 500 ms (timeout 150 ms, wait 400 ms). The second half (wait 0, a timeout "within 150ms") is unchanged. | Stronger. Any deadline that lets the 500 ms answer through also lets the old 300 ms answer through. It now tells sum (550 ms) apart from max (400 ms). |
| `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` | Adds a row (12 s, 8 attempts, starts up to 11.3 s). The helper `attempts_within` now gives the call the retry deadline plus 5 s, where `Within` gave 5 s. | Not weakened. All earlier rows and assertions are kept. The outer bound only guards against a hang. The test also asserts exact starts and `returned == starts[last]`, so the later bound lets nothing through that the old one refused. |
| `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline` | Keeps `Refused` and the 3 requests. Adds `returned - first == 300 ms` and `returned == third request`. Drops the word "about" from a comment. | Stronger. |
| `support.rs` | Adds `Step::Stalled` and `stalled()`. The existing steps are unchanged. | Helper only. |

## New assertions and what supports them

| Assertion (survivor) | Support |
|---|---|
| A live open's last failure is returned at the third attempt, with no wait after it (n01) | §7 live stream row: the open is made again "until `retry_deadline`; then the last failure is the stream's first item". Retries row: no attempt starts once the deadline has passed. `PLAN.md` decision 63, item 3. |
| Live reconnect gaps of 100, 200, 400, 800, 1600, 3200, 5000, 5000, 5000 ms (n02) | §7 live stream row: "after waiting 100 ms, doubling to at most 5 s", going on without end on a 5xx. This is section 7's client. |
| Retry starts at 0, 0.1, 0.3, 0.7, 1.5, 3.1, 6.3 and 11.3 s; 8 attempts under a 12 s deadline (n03) | Retries row: "waits 100 ms, doubling to at most 5 s, the waits between reconnects of section 7; no attempt starts once `retry_deadline` has passed". Checked by hand: 6.3 s + 5 s = 11.3 s, and the next start, 16.3 s, is past 12 s. |
| The body of a historical query's 503 that stops partway is a transport timeout, "no answer to POST /v1/events/query within 150ms", 150 ms after the request (n07) | `Settings` row: `request_timeout` covers one attempt "from sending the request to reading the whole response", and for a query it is then the longest wait for each piece of the body. §6 row: a refusal is "read as slice K1 reads a response"; a body that sends nothing for `request_timeout` is `Error::Transport`. `TransportError` row: "the attempt passed its deadline". |
| A live open's 503 and 403 bodies that stop partway are each a timeout 150 ms after the request, "no answer to GET /v1/events/stream within 150ms" (n07) | The `Settings` row's general definition (the whole response is within the attempt's deadline), and the §7 row's error responses (5xx made again, any other ends the stream; here `retry_deadline` is 0). The §7 row by itself names the deadline only "up to the response's status and headers". The error body's deadline rests on the `Settings` row and on `TIDY.md` "2026-12-07, slice T16" item 2. Half the body is sent at once, so a deadline counted per piece and one counted per attempt give the same 150 ms. |
| A wait answered at 2 s with timeout 150 ms and wait 400 ms is a timeout "within 550ms" at 550 ms (n12); the 500 ms answer succeeds (n11) | `Settings` row: "a wait's attempt has `request_timeout` plus `wait_timeout`". The message format is `transport_error.rs:68`, which earlier tests already assert ("within 150ms", "within 100ms"). |
| A live open to a port that starts listening at 250 ms: refused at 0 and 100 ms, connected at 300 ms, events 1 and 2 read (n13) | §7 row: the open is made again after "an attempt with no response", and section 7 goes on "while the server is not reached". Retries row: doubling waits. |

No new Rust assertion goes beyond what the Go source, the approved rows or the `PLAN.md` decisions support. Every new test is about the Rust client's own retry, which K1 and K2 built and which Go does not have. Each test names the survivor it refuses (`reviews/T14/adversary.md`). None claims a Go origin it does not have.

All seven class (a) survivors listed in `TIDY.md` "2026-12-07, slice T14" item 6 have a test: n01, n02, n03, n07 (query and live), n11, n12 and n13. Each test matches what that item proposed.
