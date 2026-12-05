Commit: abd87e8a794f9136ec6ff78c05f6458904b12ff9
Verdict: capped

# Adversary review, slice K2, round 2 (the last)

Reviewed abd87e8. It adds tests for the survivors of round 1 (reviewed at
8496193, report committed in c1d2f48) and fixes the cold and fidelity
findings (`git diff 8496193 abd87e8`). Each attempt was applied alone in
a scratch worktree and run with
`timeout 300 cargo nextest run -p gotoes-client --no-fail-fast` (149 tests
at the commit, all passing).

Summary: the 14 survivors of round 1 were run again, and all are now
caught. I tried 6 new wrong implementations of the changed code. 5 were
caught; 1 of class (a) passed. This is round two, so the verdict is
`capped`.

## Round-one survivors, run again

All 14 now fail. Where a diff no longer applied (m02, m03, m04, m14),
the same change was made by hand on abd87e8. The test that catches each:

| Attempt | Class in round 1 | Caught by |
|---|---|---|
| m01 reconnect wait never reset to 100 ms | (a) | `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again` |
| m02 no 5-minute cap on the stated heartbeat | (b) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| m03 two heartbeat intervals | (a) | the same unit test; `live_timing::given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept` |
| m04 ten heartbeat intervals (also tried: four) | (a) | the same unit test; `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` (ten) |
| m05 frame size not reset after a frame | (a) | `stream::frame::tests::given_frames_each_within_the_limit_then_the_limit_starts_again_at_each`; `live_timing::given_frames_each_within_the_limit_then_together_they_may_pass_it` |
| m06 media type checked with `contains` | (b) | `query::given_a_200_that_is_not_ndjson_then_it_is_a_response_error`; `live_errors::given_a_reconnect_answered_with_another_response_then_the_stream_stops_at_it` |
| m07 `EmptyNamespace` always names filter 0 | (c) | `query_request::given_a_filter_the_wire_cannot_carry_then_it_is_not_supported_and_nothing_is_sent` |
| m08 first `id` field of a frame wins | (b) | `stream::frame::tests::given_a_field_written_twice_in_a_frame_then_its_last_value_is_read` |
| m10 default heartbeat 60 s | (b) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| m11 any `done` value but `false` ends the stream | (b) | `query::given_lines_that_are_not_of_section_6_then_each_is_a_response_error` |
| m13 `Last-Event-ID` appended rather than replaced | (a) | `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again` (its `last_event_ids` assertion) |
| m14 one deadline for the whole historical body | (a) | `query::given_a_body_whose_pieces_together_take_longer_than_the_request_timeout_then_it_is_read` |
| m18 quiet deadline is `request_timeout` | (a) | `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after`; `live_timing::given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept` |
| m18 (constant 2 s form) | (c) | `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` |

## New attempts against the changed code

### n01: `Lines::end` changed back to end only a trailing carriage return
```diff
--- a/crates/gotoes-client/src/stream/lines.rs
+++ b/crates/gotoes-client/src/stream/lines.rs
@@ -56,7 +56,7 @@ impl Lines {
     /// is a line, and a carriage return that is the last byte received
     /// ends its line, since no line feed can follow it.
     pub(crate) fn end(&mut self) {
-        if !self.pending.is_empty() {
+        if self.carriage_return_ends && self.pending.last() == Some(&b'\r') {
             self.pending.push(b'\n');
         }
     }
```

Caught by `stream::lines::tests::given_bytes_left_at_the_end_then_they_are_the_last_line` and `query::given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line`.

### n08: the historical `ended` flag ignored, so every end of the body calls `Lines::end` again
```diff
--- a/crates/gotoes-client/src/stream/historical.rs
+++ b/crates/gotoes-client/src/stream/historical.rs
@@ -84,7 +84,7 @@ impl Historical {
                 },
                 Ok(Next::More) => match self.body.next().await {
                     Ok(Chunk::Data(bytes)) => self.lines.push(&bytes),
-                    Ok(Chunk::End) if !self.ended => {
+                    Ok(Chunk::End) if !self.ended || true => {
                         self.ended = true;
                         self.lines.end();
                     }
```

Caught: it loops without end, and `query::given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line`, `query::given_a_response_that_ends_without_a_last_line_then_it_is_cut_off` and `snapshot::given_a_snapshot_whose_read_fails_then_the_builder_is_not_called` time out.

### n02: a heartbeat header too large for a `u64` read as no value (default 45 s) instead of as above every bound
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -79,7 +79,7 @@ fn milliseconds(text: &str) -> Option<u64> {
     if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
         return None;
     }
-    Some(text.parse().unwrap_or(u64::MAX))
+    text.parse().ok()
 }
 
 /// How long a connection may send nothing before it is treated as closed:
```

Caught by `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` (the 23-digit row).

### n04: an empty heartbeat header accepted as digits (it parses to `u64::MAX`, so 15 min)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -76,7 +76,7 @@ impl Connection {
 /// `text` as a whole number of milliseconds: decimal digits only, one too
 /// large for a `u64` read as `u64::MAX`, since it is above every bound.
 fn milliseconds(text: &str) -> Option<u64> {
-    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
+    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
         return None;
     }
     Some(text.parse().unwrap_or(u64::MAX))
```

Caught by `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` (the `""` row).

I read the other changes without building a mutant, because a test
asserts each one. Formatting `from_time` with the unchecked `to_offset`
panics on the -05:00 time in
`query_request::given_a_start_time_after_9999_in_utc_then_it_is_an_encode_error`.
Reading every unreadable error body as a reconnect (the code before the
fix) is caught by
`live_errors::given_an_error_response_not_5xx_whose_body_is_not_read_then_it_is_not_made_again`.
The `reads` text of a refused stream is asserted in
`query::given_a_refused_query_then_the_refusal_is_the_streams_item`.

## Class (a) attempts that passed

### n03: a 5xx whose body cannot be read stops the stream rather than reconnecting — class (a)
```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -186,7 +186,7 @@ impl Live {
             .client
             .read_whole(&self.request, response, 1)
             .await
-            .map_err(interruption)?;
+            .map_err(Interruption::Final)?;
         Err(interruption(refusal(&self.route, &answer)))
     }
 
```

No test caught it. Section 7 says the client gives up only on an error
response that is not 5xx. The fix in abd87e8 made a 4xx whose body cannot
be read final. Writing `Interruption::Final` for every body that cannot
be read, and not only the 4xx case, is the easy slip when making that
fix. This changes results for realistic inputs. A server or proxy that is
restarting can answer 502/503 and then close the connection before the
body is sent, or send nothing more until `request_timeout` passes. Either
way, the live stream stops at a transport error when it should reconnect.
This applies both to opening (where `retry_deadline` should still allow
another attempt) and to a reconnect. The new test
`given_an_error_response_not_5xx_whose_body_is_not_read_then_it_is_not_made_again`
covers only the 4xx side; every 5xx in the suite has a body that can be
read. **Test that would refuse it:** a reconnect answered 503 with a body
longer than `max_response_bytes` (the `short_reading` client and a long
body, as in the 4xx test), then a connection that sends `start(1)`,
`event(2)` and the end. The stream should read [1, 2], with 3 requests
received.

## Class (c) attempts that passed

None in this round. The round-one class (c) attempts (m07 and m18 in its
constant form) are now caught, as the table above shows.

## Entries for TIDY.md

- `reviews/K2/adversary.md`, n03, class (a): in `gotoes-client`'s
  `Live::connect` (`src/stream/live.rs`), a 5xx whose body cannot be read
  (longer than `max_response_bytes`, broken, or not read within
  `request_timeout`) is read as a reconnect, but no test asserts it.
  Writing `.map_err(Interruption::Final)` passes the suite. Test needed:
  open a live stream, then answer a reconnect with a 503 whose body is
  longer than `max_response_bytes` (client of 500 bytes, as
  `live_errors::short_reading`), then a connection with `start(1)`,
  `event(2)` and `gotoes.stream_end`. Assert that the stream reads
  [1, 2] and the server received 3 requests. Do the same for opening
  (503 with a long body, then a connection that opens).
