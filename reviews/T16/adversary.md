Commit: 15bc4ab684c274632931b8287b58bd89ac906259
Verdict: fail

# Adversary review of slice T16, round 1

Base 319daa7 (origin/main), commit 15bc4ab. The slice changes tests only:
`live_errors.rs`, `live_timing.rs`, `query.rs`, `read.rs`, `retry.rs` and
`support.rs` (new `Step::Stalled`) in `crates/gotoes-client/tests/client`.
No file in `crates/gotoes-client/src` changes.

I worked in a scratch worktree at 15bc4ab with its own target directory and
`CARGO_BUILD_JOBS=4`. Each variant below was applied to
`crates/gotoes-client/src` and run with
`timeout 600 cargo nextest run -p gotoes-client --no-fail-fast`. The
baseline run passed all 191 tests.

## T14's survivors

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

## Further variants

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

### q01: a connect failure on a reconnect ends the stream (class a)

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

### q02: live open's wait doubled with no 5 s bound (class a)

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

### q03: a transport failure reading a 5xx body ends the live stream (class a)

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

### q08: live open counts the retry deadline from the first failure (class a)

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

## Variants that were caught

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

## The new tests themselves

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

## Class (c) variants that passed

None.

## Tests needed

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
