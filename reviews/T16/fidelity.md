Commit: cdc87f1aa13a60cc2969c0205be29e01fa70b305
Verdict: pass

# Slice T16: fidelity review (fourth round)

Base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e. Go reference `/home/user/gotoes` at d9c89c7.

The third round reviewed c722ac3 and passed. `git diff c722ac3 cdc87f1 -- crates/` changes only the doc comment of `support::Reserved` in `crates/gotoes-client/tests/client/support.rs` (lines 199-204): it now states that a connection the server accepted and still has open when `Server::stop` closes it holds the port until after the new bind, and that a connection the client closed first holds nothing. Outside `crates/`, the commits change `TIDY.md` and `reviews/T16/` only. No test function, assertion, helper body or library code changed, so the analysis of the third round below holds at cdc87f1 unchanged. Not built or run in this round, as instructed (another reviewer runs the gate).

Missing: none. Weakened: none. Unsupported assertions: none.

# Third-round analysis (at c722ac304dd0dc42d71f75b1fa2baa7486bb8c30)


Base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e. Go reference `/home/user/gotoes` at d9c89c7.
The second round reviewed f188774 and passed. Since then, 3b6f3f8 (`test:`) adds `crates/gotoes-client/tests/client/live_failures.rs` with six tests, registers it in `main.rs`, and changes only a doc comment of `support::Reserved` in `support.rs`. 027d1ea and c722ac3 change `reviews/` and `TIDY.md` only.
The slice still changes test files only: `crates/gotoes-client/tests/client/{live_errors,live_failures,live_timing,main,query,read,retry,support}.rs`. It changes no library code (`git diff 319daa7 c722ac3 -- crates/gotoes-client/src` is empty).
`cargo test -p gotoes-client --test client` at c722ac3, in a scratch worktree with its own target directory: 163 passed, 0 failed, 0 ignored. That is 157 at f188774 plus the six new tests. The six new tests were run five more times, and passed each time.

## Go tests of `internal/eventclient` at d9c89c7

The diff from 319daa7 to c722ac3 does not touch `append.rs`, `live.rs` or `query_request.rs`. In `read.rs` and `query.rs` it is unchanged since 15bc4ab. So every port that existed before the slice is still there unchanged. Go's test list at d9c89c7 is the same ten functions. None of them has table cases.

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
| `support::Reserved` doc comment (3b6f3f8) | Comment only: states that `reusable` and `Server::stop` bind with `SO_REUSEADDR`, and what that allows. | No code changed. Not weakened. |

## New assertions and what supports them

The rows of the first two rounds (n01, n02, n03, n07, n11, n12, n13; q01, q02, q03, q08) are unchanged since f188774, and their support is as stated in the earlier reports: `MAPPING.md`'s retries row, the §7 live stream row, the §2/§9 `Settings` row and `PLAN.md` decision 63. The six tests added by 3b6f3f8 (`live_failures.rs`):

| Test (survivor) | Assertion | Support |
|---|---|---|
| `given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` (r01) | An open answered 503 whose body stalls, with a request timeout of 150 ms, is made again 250 ms after it started, and the stream then reads event 1 to its end. | §7 row: "Opening is made again after an attempt with no response, a 5xx error response, ..." with K1's waits (first wait 100 ms, retries row). The deadline on the error body rests on the `Settings` row ("from sending the request to reading the whole response"; the §6 row reads a refusal "as slice K1 reads a response"). This is the same reading as n07 and q03, recorded in `TIDY.md` "2026-12-07, slice T16" item 5. |
| `given_an_open_answered_5xx_with_a_retry_deadline_of_1_s_then_it_is_made_four_times` (r10) | Under a retry deadline of 1 s, an open answered 503 each time has gaps 100, 200 and 400 ms (attempts at 0, 100, 300, 700 ms), and the stream's first item is `Error::Refused`. | Retries row: "no attempt starts once `retry_deadline` has passed since the first"; the next start would be 1.5 s, past 1 s. §7 row: "then the last failure is the stream's first item". Checked by hand. |
| `given_an_open_whose_head_passes_the_request_timeout_then_it_is_made_again` (r15) | An open whose 503 head arrives after 3 s is cut at the test client's 2 s request timeout and made again 100 ms later (gap 2.1 s), within a 3 s retry deadline. | §7 row: "Each attempt has `Settings::request_timeout` up to the response's status and headers"; an attempt with no response is made again. The test client's 2 s is `support.rs:167`. |
| `given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` (r15, r16) | After a connection that sent `id` 1 and closed, the reconnect comes 100 ms later; its head passes 2 s, and the next attempt comes 200 ms after that (gap 2.2 s); the stream resumes with event 2. | §7 row: the per-attempt deadline applies to each attempt; a connection that closes without `gotoes.stream_end` is made again "after waiting 100 ms, doubling to at most 5 s, the wait starting at 100 ms again after a connection that sent a frame with an `id`"; reconnecting "goes on without end while the server is not reached". The timed-out attempt sent no `id`, so the wait doubles to 200 ms. |
| `given_a_reconnect_answered_429_then_the_stream_stops_at_it` (r18) | A reconnect answered 429 yields `Error::Refused` with status 429 after event 1, and no further request is made (two requests in all). | §7 row: "an error response that is not 5xx" is "an error after which the stream reads nothing more"; section 7's client "gives up only on an error response that is not 5xx". `Error::Refused` for an error response is K1's reading. |
| `given_an_open_whose_connection_closes_before_its_head_then_it_is_made_again` (r22) | An open whose connection is closed with no answer (`Step::Hang`) is made again 100 ms later, and the stream reads event 1. | §7 row: opening is made again after "an attempt with no response"; retries row: first wait 100 ms. |

None of these assertions goes beyond Go, `PROTOCOL.md` section 7 as the approved rows quote it, the approved `MAPPING.md` rows or the `PLAN.md` decisions. Go's client has no retry or reconnect, so no Go test covers them, and none of the six claims a Go origin; each names the adversary survivor it refuses. `PROTOCOL.md` is not in this environment; its section 7 numbers were read from the rows that quote them.

Missing: none. Weakened: none. Unsupported assertions: none.
