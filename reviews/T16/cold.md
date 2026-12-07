Commit: 15bc4ab684c274632931b8287b58bd89ac906259
Verdict: fail

Cold review of slice T16 (base 319daa71349690fd3cf324bad9e5ef0c3bbfba0e,
Go reference gotoesdev/gotoes d9c89c7, `internal/eventclient`).

## What was checked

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

## Findings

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
