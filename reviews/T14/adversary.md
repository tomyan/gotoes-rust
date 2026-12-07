Commit: c27783c165c673a45fbc383cb79daa0cd0299d45
Verdict: fail

# Adversary review of slice T14, round 1

Base 1d3b20e, commit c27783c. The slice changes only gotoes-client's
tests: the paused clock, `TCP_NODELAY` on the test server, `support::Reserved`,
and exact-time assertions in three timing tests. Each wrong implementation
below was applied to `crates/gotoes-client/src` in a scratch worktree and
`cargo nextest run -p gotoes-client` (182 tests) was run against the tests
at c27783c. Survivors were also run against the tests at 1d3b20e.

## Summary

| Variant | Area | c27783c | 1d3b20e | Class |
|---|---|---|---|---|
| m01 no wait reset on a start frame | live reconnect wait reset | passes | passes | (a) |
| m02 no wait reset on an event frame | live reconnect wait reset | passes | not run | (b) |
| m03 reset on a 200 connection, not on a frame with an id | live reconnect wait reset | passes | passes | (a) |
| m05 retry deadline counted from the end of the first attempt | retry deadline | caught | | |
| m06 wait first, then check the retry deadline | retry deadline | passes | passes | (a) |
| m07 attempt deadline without the request's extra time | per-attempt deadline | caught | | |
| m08 attempt deadline covers the head only | per-attempt deadline | caught | | |
| m09 connect failure retried only for idempotent requests | connect retry | caught | | |
| m10 retry deadline counted from the latest attempt | retry deadline | caught | | |
| m11 live `next` does not double its reconnect wait | live reconnect waits | passes | passes | (a) |
| m12 live `next` gives up at the retry deadline | live reconnects | caught | | |
| m13 any frame resets the wait, with or without an id | live reconnect wait reset | passes | passes | (b) |
| m14 live open ignores the wait in its deadline check | live open deadline | caught | | |
| m15 quiet deadline of six heartbeats | heartbeat deadline | caught | | |
| m16 live open does not wait between connections | live open waits | caught | | |
| m17 wait doubled before the first wait | retry waits | caught | | |
| m18 heartbeat bound applied after the multiplication | heartbeat deadline | caught | | |
| m19 no wait after a connect failure | connect retry | caught | caught | |
| m20 `std::thread::sleep` for the live wait | live reconnect waits | caught | passes | |

None of the survivors comes from the move to the paused clock: each also
passes the base commit's tests. So they were gaps in the tests before
this slice too. I looked for a weakening and found none (see "Did the paused
clock weaken a test" below). Survivors m01, m03, m06 and m11 are class (a), and
m02 and m13 are class (b), so the verdict is fail.

## Survivors

### m01: a start frame does not reset the reconnect wait (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -203,7 +203,6 @@ impl Live {
                     return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
                 }
                 self.last_id = Some(id);
-                self.delay = FIRST_WAIT;
                 ControlFlow::Continue(())
             }
             Frame::Event { id, event, data } => {
```

Caught by: no test. `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again`
sends an event frame on every connection, and that event resets the wait.
`live::given_a_connection_closed_after_its_start_frame_then_the_reconnect_sends_its_id`
has a connection with only a start frame, but it checks no times.

Class (a). Resetting only when an event arrives is an easy mistake to make.
An idle live stream whose server closes the connection after its longest
live connection (section 11) gets a start frame and no event on each
connection. Under this variant its reconnect waits grow 100, 200, 400 ms
and on to 5 s, when they should stay at 100 ms.

Test needed: several connections, each sending only a start frame and then
closing, followed by one that ends the stream. Assert
`gaps == [100 ms; n]` on the paused clock.

### m02: an event frame does not reset the reconnect wait (class b)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -248,7 +248,6 @@ impl Live {
             return Err(self.malformed(problem, data));
         }
         self.last_id = Some(seq.get());
-        self.delay = FIRST_WAIT;
         Ok(stream_event(event))
     }
 
```

Caught by: no test. Every connection in the tests starts with a start
frame, and that frame resets the wait.

Class (b). The result changes only when a connection's events come
without a start frame before them. Section 7 rules this out, but the client
accepts it (`Live::event` checks the id only against the last id).

Test needed: a reconnect whose connection sends an event with no start
frame and then closes. Assert that the next gap is 100 ms.

### m03: the wait resets when a connection is answered 200, not when a frame with an id arrives (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -166,7 +166,10 @@ impl Live {
             .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
         let limit = self.client.settings.max_response_bytes;
         let response = match Connection::open(response, &self.route, limit) {
-            Ok(connection) => return Ok(connection),
+            Ok(connection) => {
+                self.delay = FIRST_WAIT;
+                return Ok(connection);
+            }
             Err(response) => response,
         };
         let status = response.status();
@@ -203,7 +206,6 @@ impl Live {
                     return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
                 }
                 self.last_id = Some(id);
-                self.delay = FIRST_WAIT;
                 ControlFlow::Continue(())
             }
             Frame::Event { id, event, data } => {
@@ -248,7 +250,6 @@ impl Live {
             return Err(self.malformed(problem, data));
         }
         self.last_id = Some(seq.get());
-        self.delay = FIRST_WAIT;
         Ok(stream_event(event))
     }
 
```

Caught by: no test. In the gaps test every connection is a 200 that also
sends frames with an id, so both rules give 100 ms.
`live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`
has a 200 connection with no frame (heartbeat only), but it counts requests
and checks no times.

Class (a). Resetting the backoff on a successful connect is a common pattern
in SSE clients. A server or proxy that answers 200 `text/event-stream` and
then closes before the start frame, for example during a restart, gets a
reconnect every 100 ms with no backoff.

Test needed: three connections, each answered 200 `text/event-stream`, each
sending a heartbeat comment (or nothing) and then closing, followed by a
good connection. Assert `gaps == [100, 200, 400] ms`.

### m06: wait first, then check the retry deadline (class a)

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -96,12 +96,13 @@ impl Client {
                 Ok(received) => return Ok((received, number)),
                 Err(failure) => TransportError::new(&request.route(), failure),
             };
-            if !request.retry.allows(&failure)
-                || !may_start(started.elapsed(), delay, self.settings.retry_deadline)
-            {
+            if !request.retry.allows(&failure) {
                 return Err(failure);
             }
             tokio::time::sleep(delay).await;
+            if !may_start(started.elapsed(), Duration::ZERO, self.settings.retry_deadline) {
+                return Err(failure);
+            }
             delay = next_wait(delay);
             number += 1;
         }
```

Caught by: no test. Attempts still start at 0, 100, 300 and 700 ms and stop
at the same retry deadline. The only change is that after the last attempt
the call waits one more wait (100 ms up to 5 s) before it returns the
error. `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline`
checks when each attempt starts but not when the error returns. The tests
that use `with_retry_deadline(Duration::ZERO)` check no times, and on the
paused clock the extra wait takes no real time.

Class (a). Writing "sleep, then check the deadline" is an easy reordering
to make. It holds every failing call for one more wait. With
`retry_deadline` zero, which is meant to give no second attempt, every
failing call takes an extra 100 ms. With the default settings it can take
up to 5 s more.

Test needed: in `attempts_within`, record `Instant::now()` when the error
returns. On the paused clock, assert that it is the start of the last
attempt (for example 0 ms for a deadline of 0 or 50 ms, and 300 ms for
450 ms).

### m11: live `next` does not double its reconnect wait (class a)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -104,7 +104,7 @@ impl Live {
                     ControlFlow::Break(item) => return item,
                 },
                 Err(Interruption::Final(error)) => return Some(Err(error)),
-                Err(Interruption::Retry(_)) => self.wait().await,
+                Err(Interruption::Retry(_)) => tokio::time::sleep(self.delay).await,
             }
         }
     }
```

Caught by: no test. Doubling is tested only while the stream opens
(`given_an_open_interrupted_...` counts three attempts in 500 ms). No test
times two or more reconnects in a row after the stream has opened.
`live_errors::given_a_reconnect_answered_5xx_then_the_client_reconnects_again`
makes two failed reconnects but checks only the request count.

Class (a). The author writes the reconnect branch of `next` with its own
sleep instead of `wait()`. A live stream whose server is down then
reconnects every 100 ms for as long as the outage lasts, when the waits
should grow to 5 s.

Test needed: a stream that opens, then a connection that closes, then two
reconnects answered 5xx (or `Step::Hang`), then a good connection. Assert
`gaps == [100, 200, 400] ms` on the paused clock. The connection that
closes first must send no frame with an id after its start, so the 5xx
reconnects come in a row.

### m13: any frame resets the wait, with or without an id (class b)

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -130,6 +130,7 @@ impl Live {
                     return Err(Interruption::Final(self.malformed(problem, "")));
                 }
                 Ok(Some(frame)) => {
+                    self.delay = FIRST_WAIT;
                     self.connection = Some(connection);
                     return Ok(frame);
                 }
```

Caught by: no test.

Class (b). The result changes only when a connection sends a frame
without an id (such as `gotoes.progress`) and then closes before its start
frame, again and again. A conforming server sends the start frame first,
and that frame resets the wait anyway.

Test needed: connections that each send `event: gotoes.progress\ndata: {}\n\n`
and then close, followed by a good one. Assert `gaps == [100, 200, ...] ms`.

## Variants that were caught

- m05, retry deadline counted from the end of the first attempt: `retry::given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made`.
- m07, attempt deadline without `extra_time`: `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`.
- m08, attempt deadline covers the head only: `retry::given_a_response_that_stops_inside_its_body_then_the_attempt_deadline_ends_it`.
- m09, connect failures retried only after any failure (`BeforeSending` not retried): `batch::given_no_server_until_later_then_the_batch_is_sent_once_it_listens`.
- m10, retry deadline counted from the latest attempt: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline`.
- m12, live `next` gives up after the retry deadline: `live_errors::given_a_reconnect_answered_5xx_then_the_client_reconnects_again`.
- m14, live open checks `elapsed > deadline` without the wait: `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`.
- m15, quiet deadline doubled (six heartbeats): `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` (its new exact 400 ms).
- m16, live open does not wait between connections: `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`.
- m17, wait doubled before the first wait: `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` (its new exact starts).
- m18, heartbeat bound applied after multiplying by three: unit test `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes`.
- m19, no wait after a connect failure: both `given_no_server_until_later_...` tests (retry.rs and batch.rs), at both commits.
- m20, live wait with `std::thread::sleep`: refused at c27783c by `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again`, `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` and `live_errors::given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline`. Accepted at 1d3b20e. The slice made the tests stronger here.

## Did the paused clock weaken a test

I found no variant that the base commit's tests refuse and the commit's
tests accept. Every survivor above also passes at 1d3b20e. The exact
assertions the slice adds (attempt starts of 0, 100, 300 and 700 ms; gaps of
100 ms; a quiet gap of 400 ms) refuse m15, m17 and m20. The base commit's
loose bounds accepted m20, and they allowed some variation in the waits.

Variants that measure time with `std::time` and would act differently on
the paused clock are still refused:
- `std::thread::sleep` in the live wait (m20) is refused now.
- The retry deadline measured with `std::time::Instant` would read an
  elapsed time near zero. That gives an extra attempt in the doubling test
  (four attempts where three are expected at 450 ms) and in the live-open
  test, so it is refused. Reasoned from those tests; this variant was not
  run.

The `within()` deadline of 5 s and the 2 s poll in
`live::given_a_stream_dropped_then_its_connection_is_closed` now run on the
virtual clock. A client that hangs or never closes still trips them,
because the clock moves on as soon as every task is waiting.
`support::Reserved` and `TCP_NODELAY` do not change what a test accepts:
a bound port that is not listening still refuses connections, and the
server sends each piece separately.

## Class (c) variants that passed

None. No variant of class (c) was written or passed.
