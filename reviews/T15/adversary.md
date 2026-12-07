Commit: 7ad23398df5fb0c3e11da99faa2f20b048db4a70
Verdict: pass

# Adversary review of T15, round 1

Base: 1d3b20eb6df5c2ca3f50e8a4d46e928de1337162. Each attempt was applied
alone to a scratch worktree at the reviewed commit and run with
`timeout 900 cargo nextest run -p gotoes-server --no-fail-fast`
(`CARGO_BUILD_JOBS=4`). The unmutated commit passes 319 of 319 tests in
`gotoes-server` and 182 of 182 in `gotoes-client`. The client run covers the
contract suites that now use `serve_router` and `serve_on_loopback`.

## Attempts refused by a test

### 1. `after` without the cap

```diff
-    Instant::now() + duration.min(LONGEST_WAIT)
+    Instant::now() + duration
```
Refused by `routes::stream::timing_tests::given_the_longest_durations_then_a_stream_is_served`, which panics with an instant overflow.

### 2. `after` with `max` in place of `min`

```diff
-    Instant::now() + duration.min(LONGEST_WAIT)
+    Instant::now() + duration.max(LONGEST_WAIT)
```
Refused by 15 tests. Among them are `timing_tests::given_a_store_that_answers_slowly_then_the_maximum_duration_is_counted_from_the_request`, `close_reason_tests::given_a_write_timeout_after_the_maximum_duration_then_the_connection_closes_as_maximum_duration` and `stream live::given_the_server_closes_a_connection_then_the_client_resumes_after_the_last_event`.

### 3. `after` ignoring its argument

```diff
-    Instant::now() + duration.min(LONGEST_WAIT)
+    Instant::now() + LONGEST_WAIT
```
Refused by 14 tests, including `timing_tests::given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval` and `protocol streams::given_an_idle_stream_then_a_heartbeat_comes_within_three_intervals`.

### 4 to 7. A wrong value for `LONGEST_WAIT`

```diff
-pub(crate) const LONGEST_WAIT: Duration = Duration::from_hours(24 * 365 * 30);
+pub(crate) const LONGEST_WAIT: Duration = Duration::from_hours(24 * 365 * 3);
```
The test also refused `24 * 365` (1 year), `24 * 365 * 31`, `24 * 365 * 300` and `24 * 360 * 30`. It refused each one with `given_the_longest_durations_then_a_stream_is_served`, which checks that the `gotoes-heartbeat-ms` header equals `946080000000`.

### 8. `forbidden` with the wrong kind

```diff
-    ErrorBody::new(ErrorKind::Forbidden, message)
+    ErrorBody::new(ErrorKind::Unauthenticated, message)
```
Refused by 11 tests, including `authorised_write_tests::given_a_batch_when_appending_then_it_is_refused_before_its_body_is_read`, `authorised_read_tests::given_a_grant_go_refuses_when_querying_then_it_is_refused_without_a_query` and `stream::authorised_tests::given_a_grant_go_refuses_when_connecting_then_it_is_refused_before_a_query`.

### 9. `forbidden` ignoring its message

```diff
-    ErrorBody::new(ErrorKind::Forbidden, message)
+    { let _ = message.into(); ErrorBody::new(ErrorKind::Forbidden, "forbidden") }
```
Refused by 10 tests, including `authorised_write_tests::given_an_empty_scope_when_appending_then_it_is_refused_with_gos_text` and `given_a_batch_when_appending_then_it_is_refused_before_its_body_is_read`.

### 10. `batch_allowed` reversed

```diff
-        Some(_) => Err(forbidden(BATCH_REFUSED)),
-        None => Ok(()),
+        Some(_) => Ok(()),
+        None => Err(forbidden(BATCH_REFUSED)),
```
Refused by 22 tests, including the unauthorised `batch_tests` and the protocol suite's `batches`.

### 11. `batch_allowed` that always allows

```diff
-        Some(_) => Err(forbidden(BATCH_REFUSED)),
+        Some(_) => Ok(()),
```
Refused by `authorised_write_tests::given_a_batch_when_appending_then_it_is_refused_before_its_body_is_read`.

### 12. `batch_allowed` with other text

```diff
-        Some(_) => Err(forbidden(BATCH_REFUSED)),
+        Some(_) => Err(forbidden("batch append refused")),
```
Refused by the same test.

### 13. The filter/map's error read as "leave the event out"

```diff
-                .map_err(|error| -> BoxError { Box::new(error) })?;
+                .ok().flatten();
```
Refused by 4 tests. They are `authorised_read_tests::given_a_filter_map_that_fails_when_querying_then_the_read_ends_with_its_error`, `given_a_filter_map_that_fails_on_the_first_event_when_querying_then_the_error_is_the_answer`, `stream::authorised_tests::given_a_filter_map_that_fails_in_the_start_reads_then_the_answer_is_internal_before_the_stream` and `given_a_filter_map_that_fails_on_a_live_event_then_the_stream_ends_with_its_error`.

### 14. The filter/map's data ignored (the original is delivered)

```diff
+        let original = data.clone();
         let mapped = filter_map
 ...
-            Ok(mapped.map(|data| Event { metadata, data }))
+            Ok(mapped.map(|_| Event { metadata, data: original }))
```
Refused by 3 tests, including `stream::authorised_tests::given_a_filter_map_when_an_event_is_delivered_then_the_frame_holds_its_data` and `authorised_read_tests::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data`.

### 15. The filter/map's `None` read as "keep the original"

```diff
-            Ok(mapped.map(|data| Event { metadata, data }))
+            Ok(Some(Event { metadata, data: mapped.unwrap_or(original) }))
```
(This attempt also clones `original` as in attempt 14.) Refused by 7 tests, including `stream::authorised_tests::given_a_filter_map_when_starting_from_now_then_the_start_frame_is_the_newest_event_it_keeps` and `hardening_tests::given_a_filter_map_that_rejects_a_suffix_when_reconnecting_then_the_suffix_is_read_again`.

### 16. The filter/map leaves every event out

```diff
-            Ok(mapped.map(|data| Event { metadata, data }))
+            { let _ = mapped; Ok(None) }
```
Refused by 8 tests (failures) and 1 timeout.

### 17. The heartbeat header without the cap (a use of the moved constant)

```diff
-    let duration = heartbeat.get().min(LONGEST_WAIT);
+    let duration = heartbeat.get();
```
Refused by `given_the_longest_durations_then_a_stream_is_served`.

## Attempts that passed

Neither survivor is new with T15. Each passes at the base commit too, and
T15 changes neither line except where `LONGEST_WAIT` is imported from.
Neither one changes any result an application can observe, so neither
belongs to class (a) or (b).

### 18. The write timeout without the cap (passed; pre-existing)

```diff
-        let timeout = self.timeout.get().min(LONGEST_WAIT);
+        let timeout = self.timeout.get();
```
(`crates/gotoes-server/src/write_timeout.rs:145`.) No test caught it. The
mutant gives the same deadline as the original, because `tokio::time::sleep`
caps every delay at the same 30 years itself (`safe_delay`, `tokio/src/time/mod.rs`,
`86400 * 365 * 30` seconds). The only difference is the `Debug` text in the
`io::Error` message ("within 18446744073709551615.999…s" in place of "within
946080000s"). That message is made only after a write has been pending for
30 years, and it goes to hyper, which no application reads. The variant is
equivalent in behaviour, so it is not class (a) or (b). A test of the
message would need a paused clock advanced by 30 years with a
`Duration::MAX` write timeout, and would check the error's text.

### 19. The heartbeat interval without the cap (passed; pre-existing)

```diff
-        let interval = timing.heartbeat.get().min(LONGEST_WAIT);
+        let interval = timing.heartbeat.get();
```
(`crates/gotoes-server/src/routes/stream/frames.rs:106`.) No test caught it.
The first tick is still `after(interval)`, which is at most 30 years from the
moment `Frames` is made. `tokio::time::Interval` would compute
`timeout + Duration::MAX` and panic when that first tick fires. It never
fires, for any setting: `closes_at` is `after(max_connection_duration)`. That
is at most 30 years from the request, which comes before `Frames` is made,
and `poll_next` checks the close before the heartbeat. The connection
therefore closes before or at the first tick of a heartbeat of 30 years or
more. The variant is equivalent, so it is not class (a) or (b). No test can
refuse it while `poll_next` keeps that order.

## Class (c) variants that passed

None.

## Summary

Every wrong implementation of the code that T15 moved or changed was refused:
`after`, `LONGEST_WAIT`, `forbidden`, `batch_allowed` and the filter/map's
answer. The two survivors are pre-existing uses of `LONGEST_WAIT` whose cap
is redundant given tokio's own cap and the close-before-heartbeat order, and
neither changes any observable result.
