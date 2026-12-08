Commit: cdc87f1aa13a60cc2969c0205be29e01fa70b305
Verdict: pass

# Adversary review of slice T16, second confirm pass

Base 319daa7 (origin/main), commit cdc87f1. This is not a third round: the
two rounds are spent (round 2 at f188774, verdict `capped`), and this pass
writes no new variants. Since c722ac3 (the first confirm pass, verdict
pass), the only change under `crates/` is the doc comment on
`support::Reserved` in `crates/gotoes-client/tests/client/support.rs`
(`git diff c722ac3 cdc87f1 -- crates/`). No file in
`crates/gotoes-client/src` and no test body changes.

I worked in a scratch worktree at cdc87f1 with its own target directory
and `CARGO_BUILD_JOBS=4`. The baseline, `timeout 1200 cargo nextest run
-p gotoes-client --no-fail-fast`, passed all 201 tests. I applied each of
the 17 survivors of every round, one at a time, with the diff kept from
its round, and ran `timeout 900 cargo nextest run -p gotoes-client
--no-fail-fast`. Each variant built (no compiler errors) and failed only on
test assertions. The worktree's source was restored after each one, and
the worktree was removed at the end.

## Survivors of every round at cdc87f1

| Variant | Round, class | Refused at cdc87f1 by |
|---|---|---|
| n01 | T14, (a) | `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again`, `live_errors::given_an_error_response_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request`, `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline` |
| n02 | T14, (a) | `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s`, `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s` |
| n03 | T14, (a) | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` |
| n07 | T14, (a) | `live_errors::given_an_error_response_whose_body_stops_partway_...`, `query::given_a_refusal_whose_body_stops_partway_...`, `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again`, `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| n11 | T14, (a) | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum`, `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout` |
| n12 | T14, (a) | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n13 | T14, (a) | `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens`, `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens` |
| q01 | 1, (a) | `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens` |
| q02 | 1, (a) | `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s` |
| q03 | 1, (a) | `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again`, `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| q08 | 1, (a) | `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again` |
| r01 | 2, (a) | `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| r10 | 2, (a) | `live_failures::given_an_open_answered_5xx_with_a_retry_deadline_of_1_s_then_it_is_made_four_times` |
| r15 | 2, (a) | `live_failures::given_an_open_whose_head_passes_the_request_timeout_then_it_is_made_again`, `live_failures::given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` |
| r16 | 2, (a) | `live_failures::given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` |
| r18 | 2, (c) | `live_failures::given_a_reconnect_answered_429_then_the_stream_stops_at_it` |
| r22 | 2, (a) | `live_failures::given_an_open_whose_connection_closes_before_its_head_then_it_is_made_again` |

Each variant is refused by the same tests as at c722ac3. No survivor of
class (a) or (b) remains.

## Class (c) variants that passed

None at cdc87f1. r18 (round 2, class (c)) is refused by
`live_failures::given_a_reconnect_answered_429_then_the_stream_stops_at_it`.

# Confirm pass at c722ac3 (verdict pass)

Base 319daa7 (origin/main), commit c722ac3. This is not a third round: the
two rounds are spent (round 2 at f188774, verdict `capped`), and this pass
writes no new variants. Since f188774, commit 3b6f3f8 adds
`crates/gotoes-client/tests/client/live_failures.rs` (six tests) and
changes only a comment in `support.rs`; c722ac3 changes `TIDY.md`. No file
in `crates/gotoes-client/src` changes.

I worked in a scratch worktree at c722ac3 with its own target directory and
`CARGO_BUILD_JOBS=4`. The baseline, `timeout 1200 cargo nextest run
--workspace --no-fail-fast`, passed all 2418 tests. I applied each
survivor of every round, one at a time, with the diff kept from its round
(`reviews/T14/adversary.md`, round 1 and round 2 below), and ran
`timeout 900 cargo nextest run -p gotoes-client --no-fail-fast` (201
tests). Each variant built and failed only on test assertions. The
worktree's source was restored after each one.

### Survivors of every round at c722ac3

| Variant | Round, class | Refused at c722ac3 by |
|---|---|---|
| n01 live open waits, then checks the retry deadline | T14, (a) | `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again`, `live_errors::given_an_error_response_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request`, `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline` |
| n02 live wait doubled with no 5 s bound | T14, (a) | `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s`, `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s` |
| n03 retry wait doubled with no 5 s bound | T14, (a) | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` |
| n07 error body read with no deadline | T14, (a) | `live_errors::given_an_error_response_whose_body_stops_partway_...`, `query::given_a_refusal_whose_body_stops_partway_...`, `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again`, `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| n11 attempt deadline `max` in place of the sum | T14, (a) | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum`, `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout` |
| n12 the wait counted twice | T14, (a) | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n13 a live connect failure ends the stream | T14, (a) | `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens`, `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens` |
| q01 a connect failure on a reconnect ends the stream | 1, (a) | `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens` |
| q02 live open's wait doubled with no 5 s bound | 1, (a) | `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s` |
| q03 a transport failure reading a 5xx body ends the live stream | 1, (a) | `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again`, `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| q08 live open counts the retry deadline from the first failure | 1, (a) | `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again` |
| r01 a stalled 5xx body ends the open | 2, (a) | `live_failures::given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again` |
| r10 the open checks its deadline with the wait after next | 2, (a) | `live_failures::given_an_open_answered_5xx_with_a_retry_deadline_of_1_s_then_it_is_made_four_times` |
| r15 a head that times out on a live connect ends the stream | 2, (a) | `live_failures::given_an_open_whose_head_passes_the_request_timeout_then_it_is_made_again`, `live_failures::given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` |
| r16 r15 on a reconnect only | 2, (a) | `live_failures::given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` |
| r18 a 429 on a live connect is retried | 2, (c) | `live_failures::given_a_reconnect_answered_429_then_the_stream_stops_at_it` |
| r22 a connection closed before its head ends the open | 2, (a) | `live_failures::given_an_open_whose_connection_closes_before_its_head_then_it_is_made_again` |

No survivor of class (a) or (b) remains. The one class (c) survivor, r18,
is also refused now.

### The new tests themselves

I compared each test in `live_failures.rs` with my round-2 probe of the
same name (kept in the scratch directory, not committed). Each has the
same steps, settings and assertions:

- r01: `Step::Stalled(503)`, then a good connection, with a request timeout
  of 150 ms. The stream reads [1], and the gaps are [250 ms].
- r10: 503s with a retry deadline of 1 s. The open fails with
  `Error::Refused`, and the gaps are [100, 200, 400] ms.
- r15: `Step::Late(3 s, 503)`, then a good connection, with a retry
  deadline of 3 s. The stream reads [1], and the gaps are [2100 ms].
- r16: a connection, `Step::Late(3 s, 503)`, then a good connection. The
  stream reads [1, 2], and the gaps are [100 ms, 2200 ms].
- r22: `Step::Hang`, then a good connection. The stream reads [1], and the
  gaps are [100 ms].
- r18: a connection, `Step::Reply(429)`, then a good connection. The
  probe asserted `Error::Refused` and 2 requests. The test also asserts
  that the refusal's status is 429, so it is stricter than the probe. Its
  body is a `rate_limited` error, not the probe's `FORBIDDEN` body, which
  does not change what the test refuses.

None is weaker than its probe. On the clean tree, the six tests in
`live_failures` passed in each of 10 repeated runs.

The test for r18 refuses one status of 400 to 499. A table over several
such statuses, which round 2 suggested, would refuse a variant that
singles out another status (for example 408). That variant would be of
class (c), like r18, and does not affect the verdict.

### Class (c) variants that passed

None at c722ac3. r18 (round 2, class (c)) is refused by
`live_failures::given_a_reconnect_answered_429_then_the_stream_stops_at_it`.


# Round 2 (at f188774, verdict capped)


Base 319daa7 (origin/main), commit f188774. Since round 1 (15bc4ab), commit
4e5110c adds tests to `live_errors.rs`, `live_timing.rs` and `retry.rs`,
and `Server::stop`, `Reserved::reusable` and `Within::within_for` to
`support.rs`. No file in `crates/gotoes-client/src` changes.

I worked in a scratch worktree at f188774 with its own target directory and
`CARGO_BUILD_JOBS=4`. I applied each variant below to
`crates/gotoes-client/src` and ran it with
`timeout 900 cargo nextest run -p gotoes-client --no-fail-fast`. On the
base, all 195 tests pass. I ran the two tests that rebind a port
(`given_a_server_that_restarts_...` and `given_no_server_until_later_...`)
20 times on the base, and every run passed.

## Earlier survivors

Each of the eleven is now refused. I applied each one with its diff in
`reviews/T14/adversary.md` or in round 1 below.

| Variant | Refused at f188774 by |
|---|---|
| n01 live open waits, then checks the retry deadline | `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`, `live_errors::given_an_error_response_whose_body_stops_partway_...`, `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again` |
| n02 live wait doubled with no 5 s bound | `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s`, `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s` |
| n03 retry wait doubled with no 5 s bound | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` |
| n07 error body read with no deadline | `query::given_a_refusal_whose_body_stops_partway_...`, `live_errors::given_an_error_response_whose_body_stops_partway_...`, `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again` |
| n11 attempt deadline `max` in place of the sum | `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`, `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n12 the wait counted twice | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n13 a live connect failure ends the stream | `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens`, `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens` |
| q01 a connect failure on a reconnect ends the stream | `live_errors::given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens` |
| q02 live open's wait doubled with no 5 s bound | `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s` |
| q03 a transport failure reading a 5xx body ends the live stream | `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again` |
| q08 live open counts the retry deadline from the first failure | `live_errors::given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again` |

## Further variants

| Variant | Area | Result | Class |
|---|---|---|---|
| r01 a stalled 5xx body ends the open (not a reconnect) | live connect, open | passes | (a) |
| r02 open checks the deadline with no wait (`Duration::ZERO`) | live open deadline | caught | |
| r03 a start frame does not reset the wait | live waits | caught | |
| r04 an event frame does not reset the wait | live waits | caught | |
| r05 `next` gives up once the wait passes 400 ms | live reconnect | caught | |
| r06 `Last-Event-ID` set once and never updated | live connect | caught | |
| r07 `retrying` does not count its attempts | retry loop | caught | |
| r08 historical refusal whose body fails is `Ended` | historical refusal | caught | |
| r09 open sleeps `delay.min(5 s)`, deadline check unbounded | live open waits | caught | |
| r10 open checks the deadline with the wait after next | live open deadline | passes | (a) |
| r11 `retrying` checks the deadline with the wait after next | retry deadline | caught | |
| r12 `attempt` ignores `extra_time` | attempt deadline | caught | |
| r13 `wait` doubles before it sleeps | live waits | caught | |
| r14 `may_start` with `<` | retry deadline | caught | |
| r15 a timed-out head on a live connect ends the stream | live connect | passes | (a) |
| r16 r15 on a reconnect only | live connect, `next` | passes | (a), subsumed by r15 |
| r17 a too-long 5xx body ends the open | live connect, open | caught | |
| r18 a 429 on a live connect is retried | live connect status | passes | (c) |
| r19 a 4xx on a reconnect other than 403 is retried | live connect status | caught | |
| r20 open after an id received loops without a deadline | live open | equivalent | |
| r21 a connection closed before its head ends the stream | live connect | caught | |
| r22 r21 on the open only | live connect, open | passes | (a) |
| r23 `retrying` restarts its clock on each attempt | retry deadline | caught | |
| r24 a broken connection mid-stream ends it | live `frame` | caught | |
| r25 historical refusal read as attempt 1 | historical refusal | equivalent | |

Four variants of class (a) pass: r01, r10, r15 (with r16, its reconnect-only
form) and r22. All are in `crates/gotoes-client/src/stream/live.rs`, and
none comes from this slice, which adds tests only. As in round 1, each new
test covers one path of two. The reconnect path now has tests for a refused
connection, a stalled 5xx body and an exchange failure; the open path
does not have all of them. Neither path has a test of a head that times out.

The same holds for every probe below. I wrote it in the scratch worktree
(not committed); it passed on the base and failed under its variant.

### r01: a stalled 5xx body ends the open (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -186,7 +186,10 @@ impl Live {
             .client
             .read_whole(&self.request, response, 1)
             .await
-            .map_err(interruption)?;
+            .map_err(|error| match error {
+                Error::Transport(_) if self.last_id.is_none() => Interruption::Final(error),
+                error => interruption(error),
+            })?;
```

Caught by: no test. The new q03 test stalls the body on a reconnect. The
open's stalled-body test
(`live_errors::given_an_error_response_whose_body_stops_partway_...`) sets
the retry deadline to zero, so it cannot tell `Retry` from `Final`, as
round 1 said. This variant is q03 limited to the open, as q01 was n13
limited to `next`. I class it (a), as round 1 classed q01. Under it, a live
open answered by a proxy or server that sends a 503 and then stalls its
body fails at once. It should retry until the retry deadline (`MAPPING.md`,
the section 7 live stream row: "a 5xx error response" is made again).

Test needed (the probe `probe_r01_an_open_answered_5xx_whose_body_stops_partway_is_made_again`):
steps `Step::Stalled(503, INTERNAL)`, then
`connection([start(0), event(1), stream_end()])`, using the test client with
a request timeout of 150 ms. The stream reads [1], and
`gaps(&server) == [250 ms]` (150 ms, then a 100 ms wait). A 503 row with a
non-zero retry deadline and a good second step in the existing n07 test
would also do.

### r10: the open checks its deadline with the wait after next (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -84,7 +84,7 @@ impl Live {
-            if !may_start(started.elapsed(), live.delay, deadline) {
+            if !may_start(started.elapsed(), next_wait(live.delay), deadline) {
```

Caught by: no test. The same variant in `retrying` (r11) is refused by the
`retry.rs` deadline table. `Live::open` has its own loop, and only two of
its tests reach the retry deadline: 500 ms (attempts at 0, 100 and 300 ms)
and 12 s. At both deadlines the two forms give the same attempts. At 500 ms,
300 + 400 and 300 + 800 are both past the deadline. At 12 s, the waits have
reached the 5 s bound. The variant is an off-by-one about which wait the
check reads, and an author can make it without meaning to.
`Settings::with_retry_deadline` is public. With a retry deadline of 1 s, a
live open against a server that answers 503 makes 3 attempts in place of
4. With 150 ms it makes 1 in place of 2. The default of 10 s gives the same
attempts either way.

Test needed (the probe `probe_r10_an_open_answered_5xx_with_a_retry_deadline_of_1_s_is_made_four_times`):
a live open against a server that answers 503 every time, with a retry
deadline of 1 s. The open fails with `Error::Refused`, and
`gaps(&server) == [100, 200, 400] ms`.

### r15: a head that times out on a live connect ends the stream (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -163,7 +163,10 @@ impl Live {
             .client
             .attempt_head(&self.request)
             .await
-            .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
+            .map_err(|failure| match failure {
+                Failure::TimedOut(_) => Interruption::Final(self.failed(failure)),
+                failure => Interruption::Retry(self.failed(failure)),
+            })?;
```

r16 is the same change with `if self.last_id.is_some()` on the first arm.

Caught by: no test. No live test has an attempt whose head does not come
within the request timeout. The q08 test's `Step::Late` of 600 ms is inside
the 2 s request timeout, so its failure is a 503, not a timeout. This is
n13 with a timeout in place of a refused connection, and I class it (a), as
n13 was. An author can reason that "the server accepted and then said
nothing, so it is broken" and give up. The `MAPPING.md` row says otherwise:
an open "is made again after an attempt with no response", and after the
stream opens "this goes on without end while the server is not reached".
Under this variant, a live stream whose server is overloaded or hung for
longer than the request timeout ends with a transport error, at the open
or on any reconnect.

Tests needed (the probes):
- `probe_r15_an_open_whose_head_times_out_is_made_again`: steps
  `Step::Late(3 s, 503, INTERNAL)`, then
  `connection([start(0), event(1), stream_end()])`, using the test client
  (request timeout 2 s) with a retry deadline of 3 s. The stream reads [1],
  and `gaps(&server) == [2100 ms]`. This refuses r15.
- `probe_r16_a_reconnect_whose_head_times_out_is_made_again`: steps
  `connection([start(0), event(1)])`, `Step::Late(3 s, 503, INTERNAL)`,
  `connection([start(1), event(2), stream_end()])`, using the test client.
  The stream reads [1, 2], and `gaps(&server) == [100 ms, 2200 ms]`. This
  refuses r15 and r16.

### r22: a connection closed before its head ends the open (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -163,7 +163,12 @@ impl Live {
             .client
             .attempt_head(&self.request)
             .await
-            .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
+            .map_err(|failure| match failure {
+                Failure::Exchange(_) if self.last_id.is_none() => {
+                    Interruption::Final(self.failed(failure))
+                }
+                failure => Interruption::Retry(self.failed(failure)),
+            })?;
```

Caught by: no test. Without its condition (r21), this variant is refused by
the reconnect tests that use `Step::Hang`. No open test has an attempt that
is accepted and closed before a status: the open tests use a 503, a 200
that closes, a refused connection and a late 503. Like q01 and r01, it
singles out a state, not a test's input, so I class it (a). An open is
retried for a refused connection and for a 5xx. An author can believe that
those are the only two cases the open retries ("the server is not reached
or answers 5xx"). Under this variant, a live open through a proxy or load
balancer that resets the connection while the server restarts fails at
once. It should be made again ("an attempt with no response").

Test needed (the probe `probe_r22_an_open_whose_connection_closes_before_its_head_is_made_again`):
steps `Step::Hang`, then `connection([start(0), event(1), stream_end()])`,
using the test client. The stream reads [1], and
`gaps(&server) == [100 ms]`.

A single test can refuse r01, r15, r16 and r22 together: a live open and a
live reconnect that each meet, in turn, every failure the client retries
(a refused connection, a closed connection, a head that times out, a 5xx
with a stalled body, a 5xx with a body that is too long). Each half then
reads its events, and the test asserts its gaps.

## Variants that were caught

- r02: `live_errors::given_an_open_interrupted_...`, `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_...`.
- r03: `live_timing::given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again`.
- r04: `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_then_the_next_wait_is_100_ms`.
- r05: `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s`.
- r06: `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again`.
- r07: `retry::given_an_empty_id_stored_by_an_earlier_attempt_...`, `retry::given_an_append_whose_id_the_client_made_stored_by_an_earlier_attempt_...`.
- r08: `query::given_a_refusal_whose_body_stops_partway_...`.
- r09: `live_timing::given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_...` (7 attempts in place of 8).
- r11: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline`, `retry::given_a_response_cut_off_inside_its_body_...`.
- r12: both `read.rs` wait tests.
- r13: twelve live tests, among them the new restart and q03 tests.
- r14: `exchange::tests::given_an_attempt_that_would_start_at_the_retry_deadline_...`.
- r17: `live_errors::given_a_5xx_whose_body_is_not_read_then_it_is_made_again` (its second half).
- r19: `live_errors::given_a_reconnect_answered_400_then_it_is_the_refusal_it_holds`.
- r21: `live_errors::given_a_reconnect_answered_5xx_then_the_client_reconnects_again`, `live_timing::given_reconnects_that_fail_one_after_another_then_the_waits_double`.
- r23: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_...`.
- r24: four live tests, the new restart test among them.

## Equivalent variants

- r20: a `continue` without a deadline check in `Live::open` once
  `last_id` is set. The open returns `Reader::Live` as soon as a start
  frame sets `last_id`, so no interruption in the open's loop ever has
  `last_id` set.
- r25: `read_whole(&request, response, 1)` in the historical refusal path.
  `Answer::attempt` is read only by `append.rs`.

## Class (c) variants that passed

### r18: a 429 on a live connect is retried

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -177,7 +177,7 @@ impl Live {
-        let interruption = if status.is_server_error() {
+        let interruption = if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
```

Caught by: no test. The live tests of an error that is not 5xx use 403 and
400 only. This variant singles out one status, a deliberate departure from
section 7 ("the client gives up only on an error response that is not
5xx"). No kind in section 10 is answered with 429, so only an intermediary
would send it. I class it (c), but it is close to the line: retrying 429 is
a common convention in HTTP clients, not a mistake made by accident.

Test that would refuse it (the probe `probe_r18_a_reconnect_answered_429_ends_the_stream`,
which passed on the base and failed under r18): steps
`connection([start(0), event(1)])`, `Step::Reply(429, FORBIDDEN)`,
`connection([start(1), event(2), stream_end()])`. The stream yields 1, then
`Error::Refused`, and the server receives 2 requests. A table over several
statuses of 400 to 499 (400, 401, 403, 404, 408, 409, 429) would refuse any
single status singled out this way.

## The new tests themselves

- `given_a_server_that_restarts_...` (q01): `Server::stop` aborts the
  accepting task. That drops its `JoinSet`, which closes every connection.
  It then binds the port again before it returns, so the client's next
  connect is refused and not accepted. The timing assertion (300 ms after
  the stop) refuses a reconnect after a refused connection with no wait,
  or with a wait that does not double. The `Last-Event-ID` check refuses a
  reconnect from no id. Twenty repeated runs passed. The test covers a
  refused connection on a reconnect only. The open's counterpart is the
  n13 test.
- `given_a_reconnect_answered_5xx_whose_body_stops_partway_...` (q03): the
  gaps [100 ms, 2200 ms] fix both the body's deadline (the request timeout)
  and the wait after it. It is on the reconnect path only (r01).
- `given_an_open_whose_first_attempt_fails_after_the_retry_deadline_...`
  (q08): `server.only()` asserts one request, and the 600 ms check refuses
  a wait after the last attempt. The late answer is inside the request
  timeout, so the test does not reach a head that times out (r15).
- `given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_...` (q02):
  the test discards the stream and does not check the open's error. That
  is not a weakness here, because the gaps are exact and
  `within_for(17 s)` refuses an open that does not end. A 12 s deadline
  meets the waits at their bound, so it cannot tell r10 from the right
  check.
- `Within::within_for` and the `retry.rs` change only move the deadline
  into the helper. No assertion is loosened.

## Round 1 (at 15bc4ab, verdict fail)

Base 319daa7 (origin/main), commit 15bc4ab. The slice changes tests only:
`live_errors.rs`, `live_timing.rs`, `query.rs`, `read.rs`, `retry.rs` and
`support.rs` (new `Step::Stalled`) in `crates/gotoes-client/tests/client`.
No file in `crates/gotoes-client/src` changes.

I worked in a scratch worktree at 15bc4ab with its own target directory and
`CARGO_BUILD_JOBS=4`. Each variant below was applied to
`crates/gotoes-client/src` and run with
`timeout 600 cargo nextest run -p gotoes-client --no-fail-fast`. The
baseline run passed all 191 tests.

### T14's survivors

Each of the seven is now refused. Each was applied with the diff in
`reviews/T14/adversary.md`.

| Variant | Refused by at 15bc4ab |
|---|---|
| n01 live open waits, then checks the retry deadline | `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline` (also `live_errors::given_an_error_response_whose_body_stops_partway_...`) |
| n02 live wait doubled with no 5 s bound | `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s` |
| n03 retry wait doubled with no 5 s bound | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` (the 12 s row) |
| n07 error body read with no deadline | `query::given_a_refusal_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request`, `live_errors::given_an_error_response_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request` |
| n11 attempt deadline `max` in place of the sum | `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`, `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n12 the wait counted twice | `read::given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum` |
| n13 a live connect failure ends the stream | `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens` |

### Further variants

| Variant | Area | Result | Class |
|---|---|---|---|
| q01 a connect failure on a reconnect (after an id was received) ends the stream | live `next` retry of a connect failure | passes | (a) |
| q02 live open's own wait doubled with no 5 s bound | live open waits | passes | (a) |
| q03 a transport failure reading a 5xx body ends the live stream | live reconnect after 5xx | passes | (a) |
| q04 a 5xx on a reconnect resets the wait to 100 ms | live reconnect waits | caught | |
| q05 `read_whole` uses `retry_deadline` as its deadline | per-read deadline | caught | |
| q06 retry sleeps `delay.min(5 s)`, but `may_start` uses the unbounded delay | retry waits | caught | |
| q07 `retrying` counts the retry deadline from the first failure | retry deadline | caught | |
| q08 live open counts the retry deadline from the first failure | live open deadline | passes | (a) |

Four variants survived: q01, q02, q03 and q08, all class (a). This is round
one, so the verdict is fail. None of them comes from the slice's changes:
the slice adds tests only. Each survivor is a gap next to one that T14's
review named. In each case the new test covers one of two paths, or one
case, and leaves the other open.

For q02, q03 and q08 I wrote a probe test in the scratch worktree (not
committed). Each probe passed against 15bc4ab and failed against its
variant. These probes are the "test needed" entries below.

#### q01: a connect failure on a reconnect ends the stream (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -163,7 +163,12 @@ impl Live {
             .client
             .attempt_head(&self.request)
             .await
-            .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
+            .map_err(|failure| match failure {
+                Failure::Connect(_) if self.last_id.is_some() => {
+                    Interruption::Final(self.failed(failure))
+                }
+                failure => Interruption::Retry(self.failed(failure)),
+            })?;
```

Caught by: no test. The new n13 test refuses connections only before the
stream opens. In no test does a server that has served a live stream stop
listening and then listen again. The variant is n13 limited to `next`. An
author can reason that "the server was there and now refuses connections,
so it is gone." It singles out a state, not a test's input. This is also
the commonest reconnect there is: a server restart refuses connections for
a moment. Under this variant every live stream that is open across a
restart ends with a transport error.

Test needed: a live stream that reads event 1, after which the server
closes the connection and stops listening, and listens again on the same
port 250 ms later with `start(1), event(2), stream_end()`. Assert that the
stream yields [1, 2] and that the server received two requests, the
second carrying `Last-Event-ID: 1`. `support` needs a server that can stop
listening and then listen again on the same port. On Linux, `shutdown` on a
listening socket stops it listening and keeps the port bound. A rebind
risks the port being taken in between, as `Reserved`'s comment records.

#### q02: live open's wait doubled with no 5 s bound (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -87,7 +87,8 @@ impl Live {
             if !may_start(started.elapsed(), live.delay, deadline) {
                 return Reader::Failed(error);
             }
-            live.wait().await;
+            tokio::time::sleep(live.delay).await;
+            live.delay = live.delay.saturating_mul(2);
```

Caught by: no test. The new n02 test reaches the bound only in `next`. The
only open test with several attempts has a 500 ms retry deadline. This is
n02 or n03 in `Live::open`'s own loop. I class it as T14 classed n03:
`Settings::with_retry_deadline` is public. With a retry deadline of 11.3 s
or more, a live open against a server that is down makes its eighth
attempt at 12.7 s and not at 11.3 s, and fewer attempts after that.

Test needed (the probe): a live open against a server that answers 503
every time, with a retry deadline of 12 s, under
`tokio::time::timeout(30 s)` in place of `within()`. Assert that the open
fails with `Error::Refused` and that `gaps(&server) == [100, 200, 400, 800,
1600, 3200, 5000] ms`.

#### q03: a transport failure reading a 5xx body ends the live stream (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -186,7 +186,10 @@ impl Live {
             .client
             .read_whole(&self.request, response, 1)
             .await
-            .map_err(interruption)?;
+            .map_err(|error| match error {
+                Error::Transport(_) => Interruption::Final(error),
+                error => interruption(error),
+            })?;
```

Caught by: no test. The new test
`live_errors::given_an_error_response_whose_body_stops_partway_...` sets
the retry deadline to zero, so its 503 case cannot tell `Retry` from
`Final`: either way the open fails. `given_a_5xx_whose_body_is_not_read_then_it_is_made_again`
covers only a body that is too long, which is a `ResponseError`. Section 7,
as the code's comment quotes it, retries a 5xx "whether or not its body
can be read". Under this variant, a 503 whose body stalls (a proxy, or a
server that is shutting down) ends a live stream that should reconnect. It
singles out a kind of failure, as n13 did, and T14 classed n13 (a).

Test needed (the probe): steps `connection([start(0), event(1)])`,
`Step::Stalled(503, INTERNAL)`, `connection([start(1), event(2),
stream_end()])`, with a request timeout of 150 ms and the default retry
deadline. Assert that `read_to_end` gives [1, 2] and that there are 3
requests. A 503 row with a non-zero retry deadline and a good second step
in the new n07 test would also do.

#### q08: live open counts the retry deadline from the first failure (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -68,7 +68,7 @@ impl Live {
-        let started = Instant::now();
+        let mut first_failure = None;
         let deadline = client.settings.retry_deadline;
         loop {
@@ -84,6 +84,7 @@ impl Live {
                 Err(Interruption::Retry(error)) => error,
             };
+            let started = *first_failure.get_or_insert_with(Instant::now);
             if !may_start(started.elapsed(), live.delay, deadline) {
```

Caught by: no test. The same variant in `retrying` (q07) is refused by
`retry::given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made`.
`Live::open` has its own loop, and no live test has a first attempt that
takes longer than the retry deadline. Every live open test fails at once
(503, or a connection that is closed or refused). The plain form of this
mistake is to start the clock after the first connection attempt. Under
the variant, a live open against a server that hangs, or answers late,
keeps retrying for the whole retry deadline after its first attempt timed
out. The retry deadline is meant to count from that first attempt's start.

Test needed (the probe): a live open whose server answers 503 after 600 ms
(`Step::Late`), using `Server::client` (500 ms retry deadline). Assert
`Error::Refused` and exactly one request. This is the live counterpart of
the `retry.rs` test above.

### Variants that were caught

- q04, a 5xx on a reconnect resets the wait:
  `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`,
  `live_timing::given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s`,
  `live_timing::given_reconnects_that_fail_one_after_another_then_the_waits_double`.
- q05, `read_whole` with `retry_deadline` as its deadline: both new n07
  tests (`query.rs`, `live_errors.rs`).
- q06, retry sleep bounded but `may_start` given the unbounded delay:
  `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline`
  (12 s row: 7 attempts in place of 8).
- q07, `retrying` counts its deadline from the first failure:
  `retry::given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made`.

The other ideas in the brief need no variant of their own here:

- A 5 s bound at another value, or applied only after some number of
  waits: `next_wait` is shared. Any such bound (3.2 s, 6.4 s, 4.9 s, or
  "6.4 s then 5 s") changes a gap in the new 5 s live test (three waits at
  5 s) and the 12 s retry row. A changed `LONGEST_WAIT` also fails the
  unit test `exchange::tests`.
- A deadline on the error body of one path and not the other: both paths
  call `read_whole`, and both new n07 tests refuse a change to it. Only
  q03, the mapping of its error in `Live::connect`, survives.
- An attempt deadline right only when the wait is non-zero: `extra_time`
  is non-zero only for `wait_for_sequence`. The second half of
  `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`
  covers a wait of zero, and the many `request_timeout` tests cover zero
  `extra_time` elsewhere.
- `read_whole` with the deadline `attempt_deadline(request)` in place of
  `request_timeout`: this is equivalent today. The requests that reach
  `read_whole` (historical query, live open) have no `extra_time`.

### The new tests themselves

- `live_errors::given_an_error_response_whose_body_stops_partway_...`: the
  retry deadline of zero makes its 503 case unable to check that the
  failure is retried. This is how q03 passes.
- `live_errors::given_no_server_until_later_then_the_live_stream_opens_once_it_listens`:
  the server listens at 250 ms, so the attempts at 0, 100 and 300 ms do
  not tell doubling waits from fixed 100 ms waits (0, 100, 200, 300 also
  connects at 300). No variant gets through this, since the waits are
  shared with paths that other tests time exactly. It covers the open only
  (q01).
- `live_errors::given_an_open_interrupted_...`: `returned` is taken before
  `read_to_error`. That is right, because `Live::open` runs the retry
  loop inside `query_events`. A variant that moved the retries into
  `next` would set `returned` too early and fail the equality, so the
  check is not weak.
- `live_timing::given_eight_reconnects_...`, the `read.rs` tests and the
  `query.rs` test compare exact durations on the paused clock. I found no
  wrong implementation that meets them.
- `retry.rs`, `attempts_within`: the outer deadline is now the retry
  deadline plus 5 s, in place of `within()`'s 5 s. This is needed for the
  12 s row and does not loosen any row. The `returned == starts[made - 1]`
  check still refuses an extra wait after the last attempt (n06 in T14),
  and a call that does not end still fails at `expect("the call ended")`.
  The 12 s row has one wait at the 5 s bound. "Stays at 5 s" is checked by
  the live test only, which is enough because `next_wait` is shared.

### Class (c) variants that passed

None.

### Tests needed

1. q01: a live stream across a server restart. The server stops
   listening after event 1 and listens again on the same port. The stream
   reads [1, 2] (needs a `support` server that can stop listening and
   start again).
2. q02: a live open against 503s with a 12 s retry deadline. Gaps
   [100, 200, 400, 800, 1600, 3200, 5000] ms.
3. q03: a reconnect answered 503 whose body stalls, then a good
   connection. The stream reads [1, 2].
4. q08: a live open whose first answer, a 503, comes after the 500 ms
   retry deadline. One request only.

## Entries for TIDY.md

- `reviews/T16/adversary.md` round 2, r01, class (a): a 5xx with a stalled
  body ends a live open (`stream/live.rs`, `connect`, with `last_id` not
  set). Test needed: a live open answered `Step::Stalled(503)`, then a good
  connection, with a request timeout of 150 ms. The stream reads [1] and
  the gaps are [250 ms].
- `reviews/T16/adversary.md` round 2, r10, class (a): `Live::open` checks
  the retry deadline with `next_wait(live.delay)` in place of
  `live.delay`. Test needed: a live open against 503s with a retry deadline
  of 1 s. `Error::Refused`, and the gaps are [100, 200, 400] ms.
- `reviews/T16/adversary.md` round 2, r15 (and r16, its reconnect-only
  form), class (a): a head that times out (`Failure::TimedOut`) on a live
  connect ends the stream. Tests needed: an open whose first attempt is
  `Step::Late(3 s)` with a request timeout of 2 s and a retry deadline of
  3 s (reads [1], gaps [2100 ms]); and a reconnect answered `Step::Late(3 s)`
  (reads [1, 2], gaps [100 ms, 2200 ms]).
- `reviews/T16/adversary.md` round 2, r22, class (a): a connection closed
  before its head (`Failure::Exchange`) ends a live open (with `last_id`
  not set). Test needed: a live open whose first step is `Step::Hang`, then
  a good connection. Reads [1], gaps [100 ms].
- `reviews/T16/adversary.md` round 2, r18, class (c), listed and not
  failing: a 429 on a live connect is retried. Test that would refuse it: a
  reconnect answered 429 ends the stream with `Error::Refused` after 2
  requests, or a table of statuses from 400 to 499.
