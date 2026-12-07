Commit: f18877425838f0075a82d4f8e1ba928951e1aad3
Verdict: fail

Cold review of slice T16, confirm pass (base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e,
Go reference gotoesdev/gotoes d9c89c7, `internal/eventclient`). The whole
slice was read again (`git diff 319daa7 f188774`), with the new code of
4e5110c and f188774 read line by line.

## What was checked

- `scripts/check full` at f188774: exit 0 ("full gate passed").
- Scope: the slice changes only `crates/gotoes-client/tests/client/*.rs`,
  `TIDY.md` and `reviews/T16/`; commits are `test:` and `docs:`. No library
  code, public item or `MAPPING.md` row changes.
- The first-round finding is fixed: `Within`'s comment
  (support.rs:362-368) now says 5 s is longer than the waits of every call
  given it, and that a call whose waits add up to more uses `within_for`;
  the three such calls (live_timing.rs:207 and 241, retry.rs:96-100) do.
  `within` fails hard on its deadline with the deadline in the message.
- The four first-round adversary survivors were applied one at a time to
  `crates/gotoes-client/src/stream/live.rs` in a scratch worktree of
  f188774, with the diffs in `reviews/T16/adversary.md`, and the `client`
  target run. Each is refused, by the test made for it:
  - q01: `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens`;
  - q02: `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s`;
  - q03: `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again`;
  - q08: `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again`.
  The unmodified target passed 40 runs in a row, 200 runs of 8 at once, and
  the restart test alone 200 runs in a row.
- The figures in the new tests' comments were recomputed: q01, a refusal
  at 100 ms and a connection at 300 ms after the stop (the server listens
  at 250 ms); q02, attempts at 0 to 11.3 s, gaps doubling to 5 s, 12.7 s
  without the bound; q03, 2 s for the body then a 200 ms wait (2.2 s);
  q08, one attempt answered at 600 ms against a 500 ms retry deadline. Each
  is right and each asserts the approved behaviour (`MAPPING.md` lines
  1033, 1045 and 1058, as in the first round).
- `Server::stop` and SO_REUSEADDR. `stop` aborts the accepting task, whose
  `JoinSet` aborts the connection tasks, and binds the address again with
  SO_REUSEADDR before it returns. Its comment states this. SO_REUSEADDR is
  needed: the server's accepted sockets, in FIN_WAIT or TIME_WAIT after the
  close, keep the port and inherit the listener's SO_REUSEADDR; Linux lets
  a bind beside them only when both sides set it, and Tokio's
  `TcpListener::bind` sets it, as the comment says.
  Does it bring back slice T14's freed-port risk? In the q01 test, no.
  That test holds a connection (`Piece::Hold`), and the server's side of it
  keeps the port bound from the listener's close to the new bind, and on
  for TIME_WAIT. Linux's choice of a port for a bind to port 0 (every other
  server and `Reserved::new` in the suite) does not pick a port with any
  socket bound to it, whatever its SO_REUSEADDR. Only an explicit bind of
  that port with SO_REUSEADDR could share it, and nothing in the suite does
  one. This is what `Reserved::reusable`'s comment and TIDY.md "2026-12-07,
  slice T16" item 4 say. (A server stopped with no connection ever accepted
  would leave its port free for the instant between the listener's close
  and the bind. No test does that, so this is not a finding.)

## Findings

1. `crates/gotoes-client/tests/client/support.rs:188` and `:193-194`,
   the doc comment of `Reserved`: "The port stays held from
   [`new`](Self::new) to the end of the test" and "The socket is bound
   without `SO_REUSEADDR`, so no other socket can bind the port." This
   slice makes the second statement false. `Reserved::reusable`
   (support.rs:207) and `Server::stop` (support.rs:144, through
   `Reserved::bound(self.address, true)`) both make a `Reserved` whose
   socket is bound with SO_REUSEADDR. `reusable`'s own comment
   (support.rs:203-206) says another socket with SO_REUSEADDR could then
   bind the port. A `Reserved` from `stop` is also not made by `new`, so
   the first sentence no longer covers every `Reserved` either. These are
   statements in the code that the code does not bear out (item 7), the
   same kind as the first round's finding. Fix: say that `new`'s socket is
   bound without SO_REUSEADDR, and that `reusable`'s and `stop`'s are bound
   with it, under the conditions that `reusable`'s comment gives.

No other finding. No behaviour differs from the approved rows. No public
item is added, no lint is relaxed, and every new wait has a deadline that
says where its number comes from (17 s: the 12 s retry deadline plus
`within`'s 5 s; 60 s and the retry deadline plus 5 s, as in the first
round).

# First round, at 15bc4ab

Commit: 15bc4ab684c274632931b8287b58bd89ac906259
Verdict: fail

Cold review of slice T16 (base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e,
Go reference gotoesdev/gotoes d9c89c7, `internal/eventclient`).

### What was checked

- `scripts/check full` at 15bc4ab: exit 0 ("full gate passed").
- Scope: the diff changes only `crates/gotoes-client/tests/client/*.rs`
  and `TIDY.md`; the commits are `test:` and `docs:`; the test commit
  names the Go commit. No library code, no public item, no `MAPPING.md`
  row changed.
- Each of the seven survivors was applied, one at a time, to
  `crates/gotoes-client/src` in a scratch worktree of 15bc4ab, with the
  diff that `reviews/T14/adversary.md` gives for it, and the `client` test
  target run against it. Each is refused:
  - n01: `live_errors::given_an_open_interrupted_..._until_the_retry_deadline`
    (live_errors.rs:126) and `live_errors::given_an_error_response_whose_body_stops_partway_...`
    (live_errors.rs:245).
  - n02: `live_timing::given_eight_reconnects_..._double_to_5_s` (live_timing.rs:212).
  - n03: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_...` (retry.rs:128).
  - n07: `live_errors::given_an_error_response_whose_body_stops_partway_...` and
    `query::given_a_refusal_whose_body_stops_partway_...`, each at `Within`'s
    5 s (support.rs:342).
  - n11: `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`
    (read.rs:287) and `read::given_a_wait_not_answered_..._at_their_sum` (read.rs:330).
  - n12: `read::given_a_wait_not_answered_..._at_their_sum` (read.rs:330).
  - n13: `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens`
    (fails in `live::open`, live.rs:67).
  The unmodified `client` target passed 30 runs in a row.
- The asserted behaviour is the approved behaviour: `MAPPING.md` line 1045
  (retries: 100 ms doubling to at most 5 s; no attempt after
  `retry_deadline`), line 1058 (live open made again after no response or
  a 5xx until `retry_deadline`, then the last failure is the first item;
  reconnects 100 ms doubling to at most 5 s, without end while the server
  is not reached or answers 5xx), line 1033 (`request_timeout` plus
  `wait_timeout` for a wait's attempt). Go's `eventclient` has no retry,
  reconnect or SSE stream at d9c89c7 (`client.go:132-160`, `284-401`:
  a long-poll stream), so these rows, not Go, set the behaviour, as
  line 1045 records. The n07 tests answer the head at once, so "one
  request timeout after the request" holds under both readings of where
  the body's deadline starts; they decide nothing the rows leave open.
- The figures in the test comments and in `TIDY.md` "2026-12-07, slice
  T16" were recomputed: 21.3 s and 51.1 s (n02), 11.3 s against 12.7 s
  (n03), 700 ms (n01), 250 ms (n01 through the n07 test), 950 ms (n12),
  400 ms (n11 through the n12 test). Each is right.

### Findings

1. `crates/gotoes-client/tests/client/support.rs:335-336`: the doc
   comment of `Within` says "5 s is longer than any retry deadline a test
   sets." This slice makes that false: `retry.rs:121` adds a row with a
   retry deadline of 12 s (`(12_000, 8)`). The slice knows it: `retry.rs:94-97`
   gives that call `deadline + 5 s` "a deadline past 5 s would otherwise
   end the call before its retries", and `TIDY.md:1043` (item 3) records
   that two tests now run past `Within`'s 5 s. Before the slice the longest
   retry deadline a test set was 2 s (`batch.rs:261`, `retry.rs:197`,
   `settings.rs:46`), so the sentence was true at the base and the
   slice left it untrue. A statement in the code that the code does not
   bear out (item 7). Fix: say that 5 s is longer than any retry deadline
   of a test that uses `Within`, or name the two tests that set their own
   deadline.

No other finding. No behaviour differs from the approved rows, no public
item is added, no lint is relaxed, and no wait is without a deadline (the
two new deadlines above 5 s, 60 s at live_timing.rs:192-209 and the
retry deadline plus 5 s at retry.rs:96-97, each say where the number comes
from).
