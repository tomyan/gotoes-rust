Commit: f18877425838f0075a82d4f8e1ba928951e1aad3
Verdict: pass

# Slice T16: fidelity review (second round)

Base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e. Go reference `/home/user/gotoes` at d9c89c7.
The first round reviewed 15bc4ab and passed. Since then, 4e5110c (`test:`) adds four tests and changes `support.rs`, `retry.rs` and `live_timing.rs`. f188774 changes `TIDY.md` only.
The slice still changes test files only: `crates/gotoes-client/tests/client/{live_errors,live_timing,query,read,retry,support}.rs`. It changes no library code.
`cargo test -p gotoes-client --test client` at f188774, in a scratch worktree with its own target directory: 157 passed, 0 failed, 0 ignored. That is 153 at 15bc4ab plus the four new tests. The four new tests were also run five more times, and passed each time.

## Go tests of `internal/eventclient` at d9c89c7

The diff from 319daa7 to f188774 does not touch `append.rs`, `live.rs` or `query_request.rs`. In `read.rs` and `query.rs` it is unchanged since 15bc4ab. So every port that existed before the slice is still there unchanged. Go's test list at d9c89c7 is the same ten functions. None of them has table cases.

| Go test | File | Status | Rust test |
|---|---|---|---|
| `TestClient_AddEvent` | client_test.go | ported (unchanged) | `append.rs:25` |
| `TestClient_QueryEvents` | client_test.go | ported (unchanged) | `query.rs:75` |
| `TestClient_Streaming` | client_test.go | ported (unchanged) | `live.rs:114` |
| `TestClient_WaitForSequence` | client_test.go | ported (unchanged) | `read.rs:179`; also `gotoes-server/tests/reads/read.rs:65` |
| `TestClientAddEvent_GivenAnIdenticalRetry_WhenAppended_ThenReturnsTheOriginalSequenceAsSuccess` | idempotency_test.go | ported (unchanged), with the protocol's answer, as the `MAPPING.md` row "Go's tests of `internal/eventclient`" states | `append.rs:234` |
| `TestClientAddEvent_GivenAConflictingRetry_WhenAppended_ThenReturnsATypedConflict` | idempotency_test.go | ported (unchanged) | `append.rs:272` |
| `TestClientAddEventBatch_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | unsupported_test.go | not applicable: `MAPPING.md` row "Go's tests of `internal/eventclient` at `d9c89c7`" (the protocol has the route, section 5) | none |
| `TestClientGetEventBySeq_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | unsupported_test.go | not applicable: the same row (section 9) | none |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` | unsupported_test.go | not applicable: `MAPPING.md` stream-tests row (section 6 carries the option). A replacement test checks that the option is sent. | `query_request.rs:105` |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` | unsupported_test.go | not applicable: the same row | `query_request.rs:106` |

Missing: none. Weakened: none.

Go's client has no retry, reconnect or per-attempt deadline (`internal/eventclient/README.md`), so no Go test covers what this slice tests. Instead, each new assertion was checked against `MAPPING.md`'s merged rows of slices K1 and K2 and against `PLAN.md` decision 63. Those rows are the retries row, the §7 live stream row and the §2/§9 `Settings` row. `PROTOCOL.md` is not in this environment. Its section 7 numbers were read from those rows, which quote them.

## Changed tests: weakened or not

All lines that the diff from 319daa7 removes were checked. Each one is either kept in another form or made stronger.

| Test or helper | Change | Finding |
|---|---|---|
| `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout` | The answer moves from 300 ms to 500 ms (first round). | Stronger. It now tells the sum of the two timeouts apart from the larger of them. |
| `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` | Adds the row (12 s, 8). `attempts_within` now bounds the call with `within_for(deadline + 5 s)`. Before this commit it used `tokio::time::timeout` with the same duration. | Not weakened. The bound is the same and every row is kept. The only difference is the panic message on a hang. The exact-start and return-time assertions are unchanged. |
| `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double...` (n02) | `tokio::time::timeout(60 s)` becomes `within_for(60 s)`. | Same bound. Not weakened. |
| `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline` | First round: adds `returned - first == 300 ms`. The `Refused` check and both 3-request checks are kept (lines 116, 122, 126). | Stronger. |
| `support::Within` | `within` is now `within_for(5 s)`. The doc comment no longer claims 5 s exceeds every retry deadline. | Same 5 s bound for every existing caller. |
| `support::Server` | The connection tasks now live in a `JoinSet` held by the accept task. `stop` aborts that task, which closes the listener and the connections, and then binds the port again with `SO_REUSEADDR`. | Helper only. Tests that never call `stop` behave as before: dropping a `JoinHandle` does not abort its task. |
| `support::Reserved` | `new` is now `bound(addr 0, reuse false)`, which is what it did before. `reusable` and `bound` are added. | `new` is unchanged, so slice T14's port-hijack guard holds for every existing caller. |

## New assertions and what supports them

First-round rows (n01, n02, n03, n07, n11, n12, n13) are unchanged since 15bc4ab. Their support is as stated in the first-round report: the retries row, the §7 row, the `Settings` row and `PLAN.md` decision 63. The four tests added by 4e5110c:

| Assertion (survivor) | Support |
|---|---|
| A live stream open on a server that stops after event 1 reads event 2 from a server started 250 ms later on the same port. The new connection is made 300 ms after the stop (refused at 100 ms), with `Last-Event-ID: 1` (q01). | §7 row: a connection that "breaks" is made again "with `Last-Event-ID` holding the last `id` received". The first wait is 100 ms, reset "after a connection that sent a frame with an `id`", then doubled. Reconnecting "goes on without end while the server is not reached". |
| An open answered 503 under a retry deadline of 12 s has gaps 100, 200, 400, 800, 1600, 3200 and 5000 ms, which is 8 attempts (q02). | §7 row: the open is made again after "a 5xx error response ... as slice K1's retries, until `retry_deadline`". Retries row: "100 ms, doubling to at most 5 s; no attempt starts once `retry_deadline` has passed since the first". Checked by hand: the next start would be 16.3 s, which is past 12 s. |
| A reconnect answered 503 whose body stalls is made again 2.2 s after it started: the test client's 2 s request timeout, then a 200 ms wait (q03). | §7 row: a reconnect answered 5xx is made again without end. The wait doubles from 100 ms because the stalled attempt sent no `id`. The 2 s deadline on the error body rests on the `Settings` row ("from sending the request to reading the whole response"). The first round noted this same point for n07, and `TIDY.md` "2026-12-07, slice T16" item 5 now records it for the lead. It is wording, not a behaviour in doubt. |
| An open whose first attempt is answered 503 at 600 ms, under a 500 ms retry deadline, is not made again. Its `Error::Refused` is returned at 600 ms (q08). | Retries row: "no attempt starts once `retry_deadline` has passed since the first", meaning the start of the first attempt. §7 row: "then the last failure is the stream's first item". |

None of these assertions goes beyond Go, the approved rows or the `PLAN.md` decisions. Each new test names the adversary survivor it refuses (`reviews/T16/adversary.md`). None claims a Go origin.
