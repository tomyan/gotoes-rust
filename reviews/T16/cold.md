Commit: cdc87f1aa13a60cc2969c0205be29e01fa70b305
Verdict: pass

Cold review of slice T16, fourth round, a confirm pass (base
319daa71349690fd3cf324bad9e5ef0c3bbfba0e, Go reference gotoesdev/gotoes
d9c89c7). `git diff c722ac3 cdc87f1` was read line by line.

## What was checked

- Scope of the change since c722ac3: 404842d (`test:`) changes only the
  doc comment of `support::Reserved` (support.rs:197-204); cdc87f1
  (`docs:`) rewrites `TIDY.md` "2026-12-07, slice T16" item 7 and adds
  item 8; 81fb75a records the c722ac3 reviews in `reviews/T16/`. No other
  test file, no library code, no `MAPPING.md` row and no public item
  changes, so the rest of the slice is as reviewed at c722ac3. The whole
  slice (`git diff 319daa7 cdc87f1 --name-only`) still touches only
  `crates/gotoes-client/tests/client/*.rs`, `TIDY.md` and `reviews/T16/`.
- `scripts/check full` at cdc87f1: exit 0 ("full gate passed"; 2418 tests
  run, 2418 passed, in 17.95 s; load average 2.0 at the start).
- Finding 1 of the third round is fixed. The comment now gives the
  condition as a connection the server accepted that is still open when
  `Server::stop` closes it, and says that a connection the client closed
  first holds nothing once the server closes it. This agrees with the
  loopback check of the third round (`tw.py`: port held when the server
  closed first, free when the client closed first). `stop` (support.rs:144-148)
  aborts the accept task and awaits it, so the listener is dropped, and
  then binds with `SO_REUSEADDR` before any await; the connection tasks,
  aborted when the `JoinSet` is dropped, close their sockets no earlier
  than that, so an open connection still holds the port at the new bind,
  as the comment says. `TIDY.md` item 7 states the same condition, and
  that the one test that stops a server (live_errors.rs:294-307) holds its
  connection open with `Piece::Hold`, which is so.
- `TIDY.md` item 8: its account of the third round's first gate run
  matches that report. "This slice adds 15 tests to `gotoes-client`" is
  right: 186 test attributes in the crate at 319daa7, 201 at cdc87f1.

## Findings

None. No behaviour differs from Go or from the approved rows, no public
item is added, no lint is relaxed, and the new text states what the code
does.

# Third round, at c722ac3

Commit: c722ac304dd0dc42d71f75b1fa2baa7486bb8c30
Verdict: fail


Cold review of slice T16, third round, a confirm pass (base
319daa71349690fd3cf324bad9e5ef0c3bbfba0e, Go reference gotoesdev/gotoes
d9c89c7, `internal/eventclient`). `git diff f188774 c722ac3` was read line
by line, and the whole slice (`git diff 319daa7 c722ac3`) was checked again.

## What was checked

- `scripts/check full` at c722ac3: exit 0 ("full gate passed", 2418 tests
  in 27.4 s). A first run failed with exit 1: the test stage hit its 30 s
  limit (2296 of 2418 tests run, the rest cancelled by the signal, none
  failed) while another agent's build was using the machine's four CPUs
  (load average 6.8, later 10.2). The second run, under the same load,
  passed. This is not a finding about the slice, but the suite is near its
  limit under load.
- Scope: the slice changes only `crates/gotoes-client/tests/client/*.rs`,
  `TIDY.md` and `reviews/T16/`. Commits are `test:` and `docs:`. 3b6f3f8
  names the Go commit. No library code, public item or `MAPPING.md` row
  changes.
- The second-round finding is fixed. `Reserved`'s comment
  (support.rs:186-202) now says that `new`'s socket is bound without
  SO_REUSEADDR, and that `reusable`'s and `Server::stop`'s are bound with
  it. This holds for the code: `bound(.., false)` at support.rs:207 and
  `bound(.., true)` at support.rs:213 and 144. "A bind to port 0 is never
  given a port that a socket holds" holds for Linux with the default
  `ip_autobind_reuse` of 0. Under that setting, `inet_csk_find_open_port`
  treats a port held by a socket that is not listening as in conflict, even
  when both sockets set SO_REUSEADDR. Finding 1 is about the last sentence.
- Each of the six round-2 variants was applied by itself to
  `crates/gotoes-client/src/stream/live.rs` in a scratch worktree of
  c722ac3, using the diff that `reviews/T16/adversary.md` gives for it.
  The `client` target was then run. Each variant is refused, and only by
  its new test:
  - r01: `given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again`;
  - r10: `given_an_open_answered_5xx_with_a_retry_deadline_of_1_s_then_it_is_made_four_times`;
  - r15: both `..._head_passes_the_request_timeout_then_it_is_made_again` tests;
  - r16: `given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again`;
  - r22: `given_an_open_whose_connection_closes_before_its_head_then_it_is_made_again`;
  - r18: `given_a_reconnect_answered_429_then_the_stream_stops_at_it`.
  The unmodified target passed 30 runs in a row.
- I recomputed the figures in `live_failures.rs`'s comments. r01: 150 ms
  for the body, then a 100 ms wait, 250 ms in all. r10: attempts at 0,
  100, 300 and 700 ms. The next would come at 1.5 s, after the 1 s
  deadline, which is counted from the first failure, at 0. r15: 2 s
  (`Server::client`'s request timeout), then 100 ms. r16: 100 ms, then
  2 s plus a 200 ms wait. r22: 100 ms. Each figure is right, and each test
  asserts the approved behaviour (`MAPPING.md` line 1058: an open is made
  again after no response or a 5xx until `retry_deadline`, and a reconnect
  likewise without end; line 1033: the request timeout covers reading the
  whole response).
- r18 is class (c) only because the variant is a deliberate edit. The
  behaviour its test pins down is not left open. Section 7, as
  `stream.rs:110` and live.rs:174-175 restate it, ends the stream on any
  error response that is not 5xx. So the test decides nothing that Go or
  the rows leave open. The kind `rate_limited` in its body is not a
  section 10 kind. The client accepts unknown kinds (`gotoes-protocol`'s
  `error_body` tests), and the test checks only the status.
- The module comment of `live_failures.rs` and the comment of each test
  state what the test does.

## Findings

1. `crates/gotoes-client/tests/client/support.rs:199-202`: "`Server::stop`
   binds the port before the closed connections release it, so the port
   is not freed between the stop and the new server, provided the server
   accepted a connection." This is also `TIDY.md:1057` (item 7): "holds the
   port again before the closed connections release it only when the
   server accepted one". Accepting a connection is not enough. A connection
   holds the server's port after `stop` only if the server's side is still
   open when `stop` closes it. That side then closes first and waits in
   FIN_WAIT or TIME_WAIT. Some connections are not like that: the client
   closed them first, and the server then closed its side before the stop.
   The server's side of such a connection passes through LAST_ACK to CLOSED
   and holds nothing. The client's TIME_WAIT is on the client's own port.
   So a server whose accepted connections all ended that way frees its port
   between the listener's close and the new bind, as a server with no
   connection does.
   How I know: a loopback check in the scratch directory
   (`/tmp/claude-0/s/816780026977/scratchpad/cold/tw.py`) works as follows.
   It binds a listener with SO_REUSEADDR, accepts one connection, closes
   both ends and then the listener, and binds the port again without
   SO_REUSEADDR. That bind succeeds ("port free") when the client closed
   first. It fails with EADDRINUSE ("port held") when the server closed
   first.
   The one test that calls `stop` (live_errors.rs:294-307) holds its
   connection open with `Piece::Hold`, so that test is not affected. The
   statement in the comment is still untrue. My second-round report gave
   the same condition in its closing remark ("a server stopped with no
   connection ever accepted"), and item 7 took it from there. That remark
   was not precise either.
   Fix: give the condition as "provided a connection the server accepted is
   still open when it stops", in both places.

No other finding. No behaviour differs from Go or from the approved rows.
No public item is added. No lint is relaxed. Every new wait has a deadline:
the new tests use `within` (5 s), and each of their waits is shorter.

# Second round, at f188774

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
