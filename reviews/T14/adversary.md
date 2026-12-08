Commit: 468a9156aebdd89fb7ae7fa3a47dd8c7363be7e0
Verdict: capped

# Adversary review of slice T14, round 2, confirmed at 468a915

## Confirm at 468a915

This is a confirm after a merge, not a third round: the cap of two
rounds is reached, and I wrote no new variants. 468a915 merges main at
4f6dce4 (slice T15) into the slice, with docs commits. `git diff 2840e74
468a915` changes no file in `crates/gotoes-client/src`, no `Cargo.toml`,
`Cargo.lock`, `scripts/` or `clippy.toml`. In `gotoes-client` it changes
only `tests/contracts/remote.rs`: the contract suite's server is now
started by `serve_router` from `gotoes-server/tests/support/serve.rs`
(which calls `serve_on_loopback` in `loopback.rs`). That helper binds
127.0.0.1:0, spawns `axum::serve` and builds the client from the address,
as the removed code did. No assertion is changed, and no test is removed or
skipped. The rest of the merge is in `gotoes-server`, whose refactors
(module renames, `LONGEST_WAIT` moved) change no client test's assertion.

In a scratch worktree at 468a915, with its own target directory and
`CARGO_BUILD_JOBS=4`, `cargo nextest run -p gotoes-client --no-fail-fast`
(600 s timeout) passed all 186 tests, the same count as at 2840e74. I then
applied each round-1 survivor, with the diff from round 1, and ran the same
command. Each is still refused:

| Variant | Refused by at 468a915 |
|---|---|
| m01 | `live_timing::given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again` |
| m02 | `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_then_the_next_wait_is_100_ms` |
| m03 | `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |
| m06 | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` |
| m11 | `live_timing::given_reconnects_that_fail_one_after_another_then_the_waits_double`, `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |
| m13 | `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |

Since neither the client's library code nor the tests that bear on n01,
n02, n03, n07, n11, n12 and n13 changed, those seven survivors stand as
recorded below and in TIDY.md ("2026-12-07, slice T14", item 6). The
verdict stays capped. The text below is the round-2 review at 2840e74.


Base 1d3b20e, commit 2840e74. Round 1 reviewed c27783c and left six
survivors (m01, m02, m03, m06, m11 and m13). Since then a `test:` commit has
added four tests to `tests/client/live_timing.rs` and a check in
`tests/client/retry.rs` that the call returns when its last attempt starts.
No library code changed. I applied each wrong implementation below to
`crates/gotoes-client/src` in a scratch worktree at 2840e74. Against each
one I ran `cargo nextest run -p gotoes-client --no-fail-fast` (186 tests,
with a 600 s timeout). The baseline run passed all 186. I also ran every
new survivor against the tests at 1d3b20e (182 tests), and each one passed
there too.

## Round-1 survivors

All six are now refused.

| Variant | Refused by |
|---|---|
| m01 no wait reset on a start frame | `live_timing::given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again` |
| m02 no wait reset on an event frame | `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_then_the_next_wait_is_100_ms` |
| m03 reset on a 200 connection, not on a frame with an id | `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |
| m06 wait first, then check the retry deadline | `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` (its new `returned` check) |
| m11 live `next` does not double its reconnect wait | `live_timing::given_reconnects_that_fail_one_after_another_then_the_waits_double`, `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |
| m13 any frame resets the wait | `live_timing::given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` |

For each one I used the same diff as in round 1.

## Further variants, round 2

| Variant | Area | 2840e74 | 1d3b20e | Class |
|---|---|---|---|---|
| n01 live open waits first, then checks the retry deadline | live open deadline | passes | passes | (a) |
| n02 live wait doubled with no 5 s bound | live reconnect waits | passes | passes | (a) |
| n03 retry wait doubled with no 5 s bound | retry waits | passes | passes | (a) |
| n04 live open checks the deadline with the first wait, not the current one | live open deadline | caught | | |
| n05 live open counts the retry deadline from the latest attempt | live open deadline | caught | | |
| n06 `may_start` with `<` in place of `<=` | retry deadline | caught | | |
| n07 the body of an error response read with no deadline | per-attempt deadline | passes | passes | (a) |
| n08 quiet deadline counted from the connection's start, not per piece | heartbeat deadline | caught | | |
| n09 a timed-out attempt retried for every request | retry after failure | caught | | |
| n10 a broken exchange retried for every request | retry after failure | caught | | |
| n11 attempt deadline the larger of timeout and wait, not their sum | per-attempt deadline | passes | passes | (a) |
| n12 the wait counted twice in the attempt deadline | per-attempt deadline | passes | passes | (a) |
| n13 a live connect failure ends the stream | retry of a connect failure | passes | passes | (a) |
| n14 a start frame resets the wait only before the first id | live reconnect wait reset | caught | | |
| n15 live open checks `elapsed > deadline` with no wait | live open deadline | caught | | |
| n16 `std::thread::sleep` for the retry wait | retry waits | caught | | |

Seven variants survived: n01, n02, n03, n07, n11, n12 and n13. All seven are
class (a). This is round two, so the verdict is capped. None of them comes
from the slice's changes: each also passes the tests at 1d3b20e. They are
gaps that were already in the tests before T14.

## Survivors

### n01: live open waits, then checks the retry deadline (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -84,10 +84,10 @@ impl Live {
                 Err(Interruption::Final(error)) => return Reader::Failed(error),
                 Err(Interruption::Retry(error)) => error,
             };
-            if !may_start(started.elapsed(), live.delay, deadline) {
+            live.wait().await;
+            if !may_start(started.elapsed(), Duration::ZERO, deadline) {
                 return Reader::Failed(error);
             }
-            live.wait().await;
         }
     }
```

Caught by: no test. This is m06 in `Live::open`, which has its own loop
and does not go through `Client::retrying`. The new `returned` check in
`retry.rs` covers `retrying` only. Connections still start at 0, 100 and
300 ms, but the stream's error comes one wait after the last attempt.
`live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`
counts the requests (3) and does not check when the error comes.

Class (a). This is the same easy reordering as m06. With the default 10 s
retry deadline, a live stream whose server is down reports its error at
11.3 s instead of 6.3 s.

Test needed: in the second half of
`given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`,
record `Instant::now()` when `read_to_error` returns. On the paused clock,
assert that it equals the time of the third request (300 ms after the
first).

### n02: live reconnect wait doubled with no 5 s bound (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -18,7 +18,7 @@
-use crate::reconnect_waits::{FIRST_WAIT, next_wait};
+use crate::reconnect_waits::FIRST_WAIT;
@@ -112,7 +112,7 @@ impl Live {
     async fn wait(&mut self) {
         tokio::time::sleep(self.delay).await;
-        self.delay = next_wait(self.delay);
+        self.delay = self.delay.saturating_mul(2);
     }
```

Caught by: no test. The unit tests of `next_wait` check the 5 s bound, but
this variant does not call `next_wait`. No live test has more than three
waits in a row, so the bound is never reached, and it only matters from the
seventh wait on.

Class (a). Here the author leaves out a bound that section 7 sets. The
variant does not add an arbitrary limit, so the exception for a "bound
beyond every size the tests use" does not apply. A server outage longer
than about 6 s is a normal event. During one, a live stream's waits go 6.4 s,
12.8 s, 25.6 s and on with no end, when each should be 5 s.

Test needed: a stream that opens, then eight reconnects in a row that fail
(503 or `Step::Hang`), then a good connection. On the paused clock, assert
`gaps == [100, 200, 400, 800, 1600, 3200, 5000, 5000, 5000] ms`.

### n03: retry wait doubled with no 5 s bound (class a)

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -13,7 +13,7 @@
-use crate::reconnect_waits::{FIRST_WAIT, next_wait};
+use crate::reconnect_waits::FIRST_WAIT;
@@ -102,7 +102,7 @@ impl Client {
             tokio::time::sleep(delay).await;
-            delay = next_wait(delay);
+            delay = delay.saturating_mul(2);
             number += 1;
```

Caught by: no test. The longest retry deadline in
`given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline`
is 850 ms, which allows four attempts.

Class (a). With the default 10 s retry deadline there is no difference: the
eighth attempt would start after 10 s either way. With a deadline above
11.3 s there is one, and `Settings::with_retry_deadline` is public. With a
30 s deadline, for example, attempts start at 6.3, 12.7 and 25.5 s instead
of 6.3, 11.3, 16.3, 21.3 and 26.3 s.

Test needed: add a row to that table with a deadline of 12 s. The starts are
0, 0.1, 0.3, 0.7, 1.5, 3.1, 6.3 and 11.3 s, so eight attempts. On the paused
clock this takes no real time.

### n07: the body of an error response read with no deadline (class a)

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -204,10 +204,8 @@ impl Client {
         response: Response<Incoming>,
         attempt: u32,
     ) -> Result<Answer, Error> {
-        let deadline = self.settings.request_timeout;
-        let received = tokio::time::timeout(deadline, self.collect(response))
+        let received = self.collect(response)
             .await
-            .unwrap_or(Err(Failure::TimedOut(deadline)))
             .map_err(|failure| TransportError::new(&request.route(), failure))?;
```

Caught by: no test. `read_whole` reads the body of a response that is not
the stream's, both in a historical query's open (`stream/historical.rs`)
and in a live connection answered with an error status
(`Live::connect`). In no test does the body of such a response stop
partway.

Class (a). This is the deadline an author forgets when a read is split from
the attempt that got the head. If a server or proxy sends an error status
and then stalls its body, a historical query or a live stream waits
forever, when it should fail after the request timeout.

Test needed: a server step that answers 503 (or 403) with a
`Content-Length` and sends only part of the body. With a request timeout of
150 ms, assert that the historical query and the live open return a
transport error with `is_timeout()` 150 ms after their request (paused
clock). `support::Step` needs a variant for this. The change is to test
code only.

### n11: attempt deadline the larger of the request timeout and the wait, not their sum (class a)

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -135,9 +135,7 @@ impl Client {
     fn attempt_deadline(&self, request: &Outgoing) -> Duration {
-        self.settings
-            .request_timeout
-            .saturating_add(request.extra_time)
+        self.settings.request_timeout.max(request.extra_time)
     }
```

Caught by: no test.
`read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`
uses a request timeout of 150 ms and a wait of 400 ms. Its server answers
at 300 ms, which is inside both 550 ms and max(150, 400) = 400 ms. Its
second half uses a wait of zero, where max and sum are the same.

Class (a). Taking the larger value in place of the sum is an easy mistake.
A server answers a wait that ran out with the `wait_timeout` refusal at
about the end of the wait. Under this variant the client's deadline is that
same moment. `wait_for_sequence` then often returns a transport timeout in
place of the refusal.

Test needed: in that test, have the server answer at 500 ms (after the wait,
within the wait plus the request timeout). Assert that the call succeeds.

### n12: the wait counted twice in the attempt deadline (class a)

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -138,6 +138,7 @@ impl Client {
         self.settings
             .request_timeout
             .saturating_add(request.extra_time)
+            .saturating_add(request.extra_time)
     }
```

Caught by: no test. No test times out a request whose wait is not zero.

Class (a). Counting the wait twice is a careless error. For example, the
author sets `extra_time` to the wait and also adds `wait_timeout` where the
deadline is computed. A `wait_for_sequence` sent to a server that has hung
then fails after the request timeout plus twice the wait. With the defaults
that is a long extra delay.

Test needed: a request timeout of 150 ms, a wait of 400 ms, and a server
that answers only after 2 s (`Step::Late`). Assert that `is_timeout()` is
true and that the error returns 550 ms after the request, on the paused
clock.

### n13: a failed connect ends a live stream (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -163,7 +163,10 @@ impl Live {
             .client
             .attempt_head(&self.request)
             .await
-            .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
+            .map_err(|failure| match failure {
+                Failure::Connect(_) => Interruption::Final(self.failed(failure)),
+                failure => Interruption::Retry(self.failed(failure)),
+            })?;
```

Caught by: no test. Connect failures are retried in the tests only through
`Client::retrying` (`retry.rs` and `batch.rs`, `given_no_server_until_later_...`).
Every live test's server is listening for every connection. `Step::Hang`
accepts the connection and then closes it, which is an exchange failure,
not a connect failure.

Class (a). The variant singles out a kind of failure, not one input. An
author can reason that "no server at that address" means a wrong URL and
give up. A server restart refuses connections for a moment, so under this
variant every live stream open across a restart ends with an error and does
not reconnect.

Test needed: a live open aimed at a `support::Reserved` port, with the
server told to listen 250 ms later (as the `given_no_server_until_later_...`
tests do). Assert that the stream opens and reads its events. `Live::open`
and `Live::next` both reach `Live::connect`, so this one test refuses the
variant.

## Variants that were caught

- n04, live open checks the deadline with `FIRST_WAIT`: `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`.
- n05, live open restarts the deadline clock at each attempt: `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`.
- n06, `may_start` with `<`: unit test `exchange::tests::given_an_attempt_that_would_start_at_the_retry_deadline_then_it_may_and_after_it_it_may_not`.
- n08, one quiet deadline per connection in place of one per piece: `live::given_heartbeats_within_the_interval_then_the_connection_is_kept`, `live_timing::given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept`, `query::given_a_body_whose_pieces_together_take_longer_than_the_request_timeout_then_it_is_read`.
- n09, `TimedOut` retried for `BeforeSending`: `batch::given_a_batch_whose_attempt_passes_its_deadline_then_it_is_not_sent_again`.
- n10, `Exchange` retried for `BeforeSending`: `batch::given_a_batch_whose_connection_closes_unanswered_then_it_is_not_sent_again`.
- n14, start frame resets the wait only while no id was received: `live_timing::given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again`.
- n15, live open checks `elapsed > deadline`: `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`.
- n16, `std::thread::sleep` between attempts: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` and both `given_no_server_until_later_...` tests.

## Did the new tests weaken anything

No. The `test:` commit only adds tests, and the `returned` check in
`retry.rs`. The change from `received[0]` to `received.first().expect(...)`
does not change what the test accepts. The new tests use the paused clock
and exact gaps, which is what round 1 asked for. The rewritten comment in
`main.rs` says when paused time over a loopback socket may not hold. It
changes no assertion.

## Class (c) variants that passed

None. I did not write a variant that needs intent, and I found no survivor
whose only fault is an arbitrary bound beyond every size the tests use.
I judged n02 and n03 not to be that kind: they leave out section 7's bound,
they do not add a limit of their own.

## Entries for TIDY.md

1. `reviews/T14/adversary.md` n01, class (a): `Live::open` may wait once more after its last attempt before it reports the error. Test that would refuse it: in `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`, assert on the paused clock that the error returns when the third request starts (300 ms after the first).
2. `reviews/T14/adversary.md` n02, class (a): the live reconnect wait doubled with no 5 s bound. Test that would refuse it: a stream that opens, then eight reconnects in a row that fail, then a good one, asserting `gaps == [100, 200, 400, 800, 1600, 3200, 5000, 5000, 5000] ms` on the paused clock.
3. `reviews/T14/adversary.md` n03, class (a): the retry wait doubled with no 5 s bound. Test that would refuse it: a row in `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` with a 12 s retry deadline, expecting starts of 0, 0.1, 0.3, 0.7, 1.5, 3.1, 6.3 and 11.3 s.
4. `reviews/T14/adversary.md` n07, class (a): `Client::read_whole` reads an error response's body with no deadline. Test that would refuse it: a historical query and a live open answered 503 with part of the body sent and the rest held, asserting a transport timeout one request timeout after the request (needs a new `support::Step`).
5. `reviews/T14/adversary.md` n11, class (a): attempt deadline `max(request_timeout, wait)` in place of their sum. Test that would refuse it: `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout` with the server answering at 500 ms in place of 300 ms (timeout 150 ms, wait 400 ms).
6. `reviews/T14/adversary.md` n12, class (a): the wait counted twice in the attempt deadline. Test that would refuse it: a `wait_for_sequence` with timeout 150 ms and wait 400 ms against a server that answers at 2 s, asserting a timeout returned at 550 ms on the paused clock.
7. `reviews/T14/adversary.md` n13, class (a): a failed connect ends a live stream in place of being retried. Test that would refuse it: a live open aimed at a `support::Reserved` port that starts listening 250 ms later, asserting that the stream opens and reads its events.
