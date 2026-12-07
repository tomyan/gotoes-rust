Commit: 54fea908d2c4d086b95cb492838b8b4ceac5f22d
Verdict: fail

# Adversary review, slice C3, round 1

Base 2da75c8. Go reference d9c89c7. Each variant was applied in a scratch
worktree and run with `cargo nextest run -p gotoes-server --no-fail-fast`
(`-p gotoes-dev-server` for the dev server); baseline 432 tests over
gotoes-server, gotoes-authorise and gotoes-dev-server pass.

## Variants that passed (fail the slice)

### 1. A store error closes the stream as `StreamEnded` — class (a)

```diff
         Some(Err(error)) => Err((
             error_frame(&store_error_body(&error, Request::Single)),
-            CloseReason::StreamError,
+            CloseReason::StreamEnded,
         )),
```

No test caught it. Go: `sse/handler.go:110` (`CloseReasonStreamError`).
The test named `given_the_end_of_the_stores_stream_or_its_error_then_the_close_reason_says_so`
covers only the `to_sequence` end, not an error. Test needed: an observed
stream whose store stream yields an error records
`ConnectionClosed` with `CloseReason::StreamError` (once, last).

### 2. The end of the store's stream closes as `StreamError` — class (a)

```diff
         None => Err((
             Bytes::from_static(STREAM_END_FRAME),
-            CloseReason::StreamEnded,
+            CloseReason::StreamError,
         )),
```

No test caught it: the only `StreamEnded` test ends at `to_sequence`
(the `reached` branch), never at the store stream's `None`. Go:
`sse/handler.go:106`. Test needed: an observed stream whose store stream
ends (e.g. a store that closes, or a spy stream that returns `None`)
records `CloseReason::StreamEnded`.

### 3. An event that cannot be written closes as `StreamError` — class (b)

```diff
-            Err(body) => Err((error_frame(&body), CloseReason::MarshalError)),
+            Err(body) => Err((error_frame(&body), CloseReason::StreamError)),
```

No test caught it. Go: `sse/handler.go:119`. Class (b): the frame cannot
be written only for a sequence above 2^53 - 1 or a schema type holding a
line break. Test needed: an observed stream over a store that yields such
an event records `CloseReason::MarshalError`.

### 4. `Server::changed` does not carry the observer — class (a)

```diff
             authorisation: self.shared.authorisation.clone(),
-            observer: self.shared.observer.clone(),
+            observer: None,
```

No test caught it: every test calls `with_observer` last. A server built
`.with_observer(..).with_limits(..)` (or `.with_stream_settings`,
`.with_authorisation` after it) loses its observer silently. (Dropping the
authorisation the same way is caught, by the hardening tests and
`public_api_authorisation`, because they call `with_observer` after
`with_authorisation`.) Test needed: a server given `with_observer` and
then `with_limits`, `with_stream_settings` and `with_authorisation` still
reports `observed: true` and its observer sees `ConnectionOpened`.

### 5. Drop prefers the write timeout over the maximum duration — class (a)

```diff
-        let reason = if now >= self.closes_at {
-            CloseReason::MaxDuration
-        } else if take_timed_out() {
+        let reason = if take_timed_out() {
             CloseReason::WriteTimeout
+        } else if now >= self.closes_at {
+            CloseReason::MaxDuration
         } else {
```

No test caught it. A client that stops reading near the end of the
connection's maximum duration: the write times out after `closes_at`.
Go checks the context first (`contextOrStreamCloseReason`,
`sse/handler.go:86,138-150`) and reports `MaxDuration`. Test needed: in a
paused-time test, a stream response whose maximum duration has passed is
dropped in a task that has just timed out a write
(`time_out_in_this_task`); the observer records `MaxDuration`.

### 6. The newest kept event is the first kept, not the last — class (a)

```diff
-        kept = Some(item?.event.metadata.seq);
+        let seq = item?.event.metadata.seq;
+        kept.get_or_insert(seq);
```

No test caught it: `given_a_filter_map_when_starting_from_now_then_the_start_frame_is_the_newest_event_it_keeps`
keeps exactly one event, so first and last kept agree. With events 1..6,
a filter/map that keeps 3 and 4 and leaves out 5 and 6, a `from_now`
stream reads `LatestN(4)` = 3..6 and the variant's start frame is `id: 3`
in place of `id: 4`; a client resuming from it receives event 4 twice.
Test needed: that case, asserting `id: 4`.

### 7. `TIMED_OUT` is never pruned — class (a)

```diff
     let mut timed_out = TIMED_OUT.lock().unwrap_or_else(PoisonError::into_inner);
-    timed_out.retain(|(_, at)| at.elapsed() < KEPT_FOR);
     timed_out.push((task, Instant::now()));
```

No test caught it. An entry is taken only by a stream response that has
an observer (`Frames::drop` returns early without one), so on a server
without an observer every timed-out connection, and with one every
timed-out non-stream connection, leaves an entry for ever: memory grows
without bound and each `take_timed_out` scans it. Test needed (in
`write_timeout/tests.rs`, which can read `super::TIMED_OUT`): a timed-out
write not taken, then, more than `KEPT_FOR` later, another timed-out write
in another task; the list holds only the second entry.

### 8. `TIMED_OUT` pruned with the comparison inverted — class (a)

```diff
-    timed_out.retain(|(_, at)| at.elapsed() < KEPT_FOR);
+    timed_out.retain(|(_, at)| at.elapsed() >= KEPT_FOR);
```

No test caught it. Old entries are kept for ever (as variant 7), and a
fresh entry of another connection is removed when a second connection
times out before the first one's response is dropped, so the first
reports `RequestCancelled`. The test for variant 7 refuses this as well
(add: two fresh entries of two tasks are both kept).

### 9. The dev server serves without the write timeout — class (a)

```diff
-    let listener = server.write_timeout_listener(listener);
     match axum::serve(listener, server.into_router()).await {
```

No test caught it (gotoes-dev-server's 10 tests pass). The binary's
documented behaviour, "a write that waits longer than the default write
timeout ends its connection", is lost. An end-to-end test would wait out
the 10 s default, so a test needs the binary's serving step as a function
whose listener type is `WriteTimeoutListener<TcpListener>` (the type
then pins it), or a test that a dev server whose client stops reading a
stream is disconnected.

### 10. `poll_shutdown` without the deadline — class (b)

```diff
         match Pin::new(&mut this.io).poll_shutdown(context) {
-            Poll::Pending => this.wait(context, Poll::Pending),
+            Poll::Pending => Poll::Pending,
```

No test caught it. A TCP shutdown does not wait, so only a listener
whose connection's shutdown writes (TLS's `close_notify`) to a client
that stopped reading at the close is affected: the connection is held for
ever. Test needed: a `WriteTimeoutIo` over an IO whose `poll_shutdown`
stays pending fails the shutdown with `TimedOut` after the timeout.

## Variants that passed but do not fail the slice

### 11. `Visible` keeps its store stream after a filter/map error — no result changes

```diff
             Err(error) => {
-                self.events = None;
                 Some(Poll::Ready(Some(Err(Served::FilterMap(FilterMapFailure(
```

No test caught it. Every user of `Visible` (query lines, frames, the
start reads, `visible_event`) stops polling at the first error and drops
the stream, so no response or observation changes for any input; the
store stream lives until the response is dropped, microseconds later. It
is neither (a) nor (b) as written (no results change), and is listed here
for the record. Test that would refuse it: in `visible/tests.rs`, poll
once more after the error and assert `None` and that the store stream was
dropped.

No class (c) variant passed.

## Variants the tests refused

| Variant | Caught by |
|---|---|
| `write_timeout_listener` uses `StreamSettings::default().write_timeout` | `write_timeout::tests::slow_reader::given_a_client_that_stops_reading_...` |
| stamp's refusal written as `write authorisation failed:` | `authorised_write_tests::given_an_origin_without_an_actor_when_appending_...` |
| `Server::changed` drops the authorisation | hardening `given_a_bounded_lifetime_...`, `given_a_filter_map_that_rejects_a_suffix_...`, `public_api_authorisation` |
| the 401 carries the resolver's error text | `authorised_read_tests::given_no_caller_when_querying_...` and 3 more |
| `newest` reads only `LatestN(1)` | `stream::authorised_tests::given_a_filter_map_when_starting_from_now_...` |
| `newest` stops when `read <= count` | same |
| write intent built without the namespace | `authorised_write_tests::given_an_append_when_resolving_the_write_scope_...` |
| selector start's first read without the filter/map | `stream::authorised_tests::given_a_selector_start_when_the_first_selected_event_is_left_out_...` |

Also read and judged covered without running a variant: `visible_event`'s
start, `to_seq` and primary read (`given_a_read_by_sequence_then_it_is_a_historical_read_from_the_primary_...`),
the 401 before the body or scope on every route, batch refusal before the
body, the 400 before the scope on the stream, the deadline kept across
partial writes and cleared on a completed flush, `take_timed_out` per task
and once, and the observer's opened/event/heartbeat/max-duration order.
