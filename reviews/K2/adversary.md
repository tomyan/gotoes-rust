Commit: 84961930e14f6e80553ea8b19e19a69671fbffa0
Verdict: fail

# Adversary review, slice K2, round 1

Base ad52644, reviewed 8496193 (`gotoes-client`). Each attempt was applied
alone in a scratch worktree and run with
`timeout 300 cargo nextest run -p gotoes-client --no-fail-fast` (136 tests
at the commit, all passing). The intended behaviour was read from
MAPPING.md (rows for §6, §7, `Settings` and retries), TIDY.md and
PROTOCOL.md §7 and §11.

Summary: 19 attempts. 5 caught; 14 passed: 7 of class (a), 5 of
class (b), 2 of class (c). Most of the gaps are in the live stream's timing: the
reconnect wait, the heartbeat deadline and the bound on each frame. The
historical body's deadline for each piece and repeated `Last-Event-ID`
headers are not tested either.

## Attempts the tests caught

### m09: a carriage return that is the last byte of a closed connection is not read as a line end
```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -143,7 +143,6 @@ impl Live {
                 Ok(Chunk::Data(bytes)) => connection.lines.push(&bytes),
                 Ok(Chunk::End) => {
                     connection.ended = true;
-                    connection.lines.end();
                 }
                 Err(error) => return Err(Interruption::Retry(error.into())),
             }
```

Caught by `live::given_frames_ended_by_cr_lf_or_cr_and_split_anywhere_then_they_are_read`.

### m12: the snapshot handed to the builder in reverse order
```diff
--- a/crates/gotoes-client/src/stream.rs
+++ b/crates/gotoes-client/src/stream.rs
@@ -52,7 +52,7 @@ impl Reader {
                 let item = live.next().await;
                 (item, Self::Live(live))
             }
-            Self::Read(mut events) => (events.pop_front().map(Ok), Self::Read(events)),
+            Self::Read(mut events) => (events.pop_back().map(Ok), Self::Read(events)),
             Self::Failed(error) => (Some(Err(error)), Self::Ended),
             Self::Ended => (None, Self::Ended),
         }
```

Caught by `snapshot::given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended`.

### m15: percent-encoding written with lower-case hexadecimal digits
```diff
--- a/crates/gotoes-client/src/query.rs
+++ b/crates/gotoes-client/src/query.rs
@@ -178,7 +178,7 @@ fn percent_encode(bytes: &[u8]) -> String {
             text.push(char::from(byte));
         } else {
             // Writing to a `String` does not fail.
-            let _ = write!(text, "%{byte:02X}");
+            let _ = write!(text, "%{byte:02x}");
         }
     }
     text
```

Caught by `query::tests::given_bytes_then_only_unreserved_characters_are_written_as_they_are`.

### m16: a resumed start frame refused only when it is below the Last-Event-ID
```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -193,7 +193,7 @@ impl Live {
     fn step(&mut self, frame: Frame) -> Step {
         match frame {
             Frame::Start(id) => {
-                if self.last_id.is_some_and(|last| id != last) {
+                if self.last_id.is_some_and(|last| id < last) {
                     let problem = format!(
                         "a start frame whose id {id} is not the Last-Event-ID sent, {}",
                         self.last_id.unwrap_or_default()
```

Caught by `live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error` (resumed 4).

### m17: the snapshot read with no filters
```diff
--- a/crates/gotoes-client/src/store.rs
+++ b/crates/gotoes-client/src/store.rs
@@ -142,7 +142,7 @@ impl ConsistentSnapshotStore for Client {
     {
         let from_primary = HistoricalRead::default().with_from_primary(true);
         let options = QueryOptions::default().with_delivery(Delivery::Historical(from_primary));
-        let mut snapshot = QueryStream::open(self, &filters, &options).await;
+        let mut snapshot = QueryStream::open(self, &[], &options).await;
         let mut events = VecDeque::new();
         while let Some(item) = next(&mut snapshot).await {
             events.push_back(item.map_err(SnapshotError::Store)?);
```

Caught by `snapshot::given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended`.

I also read through the following without building a mutant, because a
test asserts each one: Retry::BeforeSending on the historical query
(`query::given_a_query_unanswered_once_then_it_is_sent_again`), `from_primary`
written as `false` (`query_request::..._then_both_are_written`, second half),
a start time left in its own offset (+02:00 case), `<` in place of `<=` for an
event not above the last id (`live::given_an_event_not_above_the_last_id...`),
the schema-type check of an event frame (table in
`live::given_frames_section_7_does_not_define...`), `trim_start` in place of
removing one leading space (`frame::tests`, `data:  1}`), a line limit
compared with `>=` (`lines::tests`, `frame::tests`), and a 4xx on a reconnect
read as a 5xx (`live_errors`).

## Class (a) attempts that passed

### m01: the reconnect wait is never reset to 100 ms — class (a)
```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -201,7 +201,6 @@ impl Live {
                     return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
                 }
                 self.last_id = Some(id);
-                self.delay = FIRST_RETRY_DELAY;
                 ControlFlow::Continue(())
             }
             Frame::Event { id, event, data } => {
@@ -246,7 +245,6 @@ impl Live {
             return Err(self.malformed(problem, data));
         }
         self.last_id = Some(seq.get());
-        self.delay = FIRST_RETRY_DELAY;
         Ok(stream_event(event))
     }
 
```

No test caught it. MAPPING.md §7 row: "the wait starting at 100 ms again after a
connection that sent a frame with an `id`". A server closes every live
connection after 5 minutes (§11). Without the reset, the wait has doubled
to 5 s by the sixth reconnect, and from then on every reconnect of a
long-lived stream waits 5 s. Forgetting the reset is an easy mistake.
**Test needed:** a stream of at least four connections, each of which sends a start
frame and an event and then closes, read to its end within a bound that
fails if the waits double (100+200+400+800 ms against 4 x 100 ms). Or time
the gap between the requests the server receives.

### m03: a connection treated as closed after two heartbeat intervals, not three — class (a)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -84,5 +84,5 @@ fn quiet<B>(response: &http::Response<B>) -> Duration {
         .and_then(|milliseconds| u64::try_from(milliseconds).ok())
         .map_or(DEFAULT_HEARTBEAT, Duration::from_millis)
         .min(LONGEST_HEARTBEAT)
-        .saturating_mul(3)
+        .saturating_mul(2)
 }
```

No test caught it. PROTOCOL.md §7 says the client "must treat a connection with no frame for three
heartbeat intervals as closed". `live::given_heartbeats_within_the_interval_then_the_connection_is_kept`
uses gaps of 60 ms against a 50 ms interval (just over 1x), so only
a multiplier of 1 fails. A heartbeat that arrives late, more than two intervals
after the last frame, causes a reconnect that the protocol does not allow.
**Test needed:** a 50 ms heartbeat and gaps of about 120 ms (between 2x
and 3x), with the assertion that one connection is made.

### m04: a connection treated as closed after ten heartbeat intervals — class (a)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -84,5 +84,5 @@ fn quiet<B>(response: &http::Response<B>) -> Duration {
         .and_then(|milliseconds| u64::try_from(milliseconds).ok())
         .map_or(DEFAULT_HEARTBEAT, Duration::from_millis)
         .min(LONGEST_HEARTBEAT)
-        .saturating_mul(3)
+        .saturating_mul(10)
 }
```

No test caught it. `live::given_a_connection_quiet_for_three_heartbeats_then_the_client_reconnects`
checks only that a reconnect happens at some point before the test's 5 s deadline.
A dead connection (half-open TCP) would then be noticed after 150 s,
not 45 s. **Test needed:** the same test, also asserting that the second
request arrives within about 3 x 50 ms plus the first wait (for example, under
400 ms after the last event).

### m18: the quiet deadline is `Settings::request_timeout` and the heartbeat header is ignored — class (a)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -56,11 +56,11 @@ impl Connection {
         response: Response<Incoming>,
         route: &str,
         limit: usize,
+        quiet: Duration,
     ) -> Result<Self, Response<Incoming>> {
         if response.status() != http::StatusCode::OK || !media_type_is(&response, EVENT_STREAM) {
             return Err(response);
         }
-        let quiet = quiet(&response);
         Ok(Self {
             body: Body::new(response, route, quiet),
             lines: Lines::at_any_line_end(limit),
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -165,7 +165,7 @@ impl Live {
             .await
             .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
         let limit = self.client.settings.max_response_bytes;
-        let response = match Connection::open(response, &self.route, limit) {
+        let response = match Connection::open(response, &self.route, limit, self.client.settings.request_timeout) {
             Ok(connection) => return Ok(connection),
             Err(response) => response,
         };
```

No test caught it. This ignores an argument: the `GoToES-Heartbeat-Ms` header. The test client's
request timeout is 2 s, which is inside the quiet test's 5 s deadline. In use, an
application that lowers `request_timeout` below 15 s would have every idle live
connection cut and remade each `request_timeout`. **Test needed:** the timing
assertion of m04, and a connection whose stated heartbeat (for example
300 ms) is longer than a short `request_timeout` (for example 200 ms),
with pauses of about 400 ms between frames, asserting that one connection is made.

### m05: the size of a frame is not reset after each frame, so the limit applies to the whole connection — class (a)
```diff
--- a/crates/gotoes-client/src/stream/frame.rs
+++ b/crates/gotoes-client/src/stream/frame.rs
@@ -51,7 +51,9 @@ impl Fields {
     /// malformed.
     pub(crate) fn line(&mut self, line: &[u8], limit: usize) -> Option<Frame> {
         if line.is_empty() {
+            let size = self.size;
             let fields = std::mem::take(self);
+            self.size = size;
             return fields.frame();
         }
         let Ok(line) = std::str::from_utf8(line) else {
```

No test caught it. MAPPING.md says the bound "is on ... each frame of a live stream, since
the body as a whole has no bound". The only test with a small limit
(`live::given_a_frame_longer_than_the_client_reads...`) fails on the first
event frame, and `frame::tests` never reads two frames under a tight limit.
With this attempt, a busy connection fails once 32 MiB have passed in total.
Counting bytes for each connection, not each frame, is an easy mistake.
**Test needed:** several frames, each under `max_response_bytes` and
together over it, read without error (unit test on `Fields`, or a live
test with a limit of about 1.5 x one event frame and three events).

### m13: `Last-Event-ID` appended on each reconnect, not replaced — class (a)
```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -154,7 +154,7 @@ impl Live {
     /// `Last-Event-ID`.
     async fn connect(&mut self) -> Result<Connection, Interruption> {
         if let Some(id) = self.last_id {
-            self.request.headers.insert(
+            self.request.headers.append(
                 HeaderName::from_static("last-event-id"),
                 HeaderValue::from(id),
             );
```

No test caught it. `insert` and `append` are easy to confuse. From the third
connection on, the request carries two `Last-Event-ID` values, the stale
one first. A server that reads the first value resumes from the old id, so
the client either receives events again or, as here, refuses the
start frame and stops the stream. The tests that check the header
(`last_event_ids`) have only two connections and read `.get` (the first
value). **Test needed:** three connections with a different last id at each
reconnect (for example events 1, then 2, then the end), asserting that every
request carries exactly one `Last-Event-ID` (`get_all(..).count() == 1`) and
that the values are [none, 1, 2].

### m14: one deadline for the whole historical body, not one for each piece — class (a)
```diff
--- a/crates/gotoes-client/src/stream/historical.rs
+++ b/crates/gotoes-client/src/stream/historical.rs
@@ -31,6 +31,7 @@ pub(crate) struct Historical {
     body: Body,
     lines: Lines,
     route: String,
+    deadline: tokio::time::Instant,
 }
 
 impl Historical {
@@ -60,6 +61,7 @@ impl Historical {
             body: Body::new(response, &route, settings.request_timeout),
             lines: Lines::at_line_feeds(settings.max_response_bytes),
             route,
+            deadline: tokio::time::Instant::now() + settings.request_timeout,
         })
     }
 
@@ -78,7 +80,7 @@ impl Historical {
                     ControlFlow::Continue(()) => {}
                     ControlFlow::Break(item) => return item,
                 },
-                Ok(Next::More) => match self.body.next().await {
+                Ok(Next::More) => match tokio::time::timeout_at(self.deadline, self.body.next()).await.unwrap_or_else(|_| Err(crate::TransportError::new(&self.route, crate::transport_error::Failure::TimedOut(std::time::Duration::ZERO)))) {
                     Ok(Chunk::Data(bytes)) => self.lines.push(&bytes),
                     Ok(Chunk::End) => {
                         let problem = "the response ended without a last line: it was cut off";
```

No test caught it. MAPPING.md `Settings` row: `request_timeout` is "then the longest wait for each piece of a
historical response's body". Keeping K1's deadline of one attempt over the whole
response is the obvious mistake. With it, a large historical query
that takes more than 30 s in total fails partway through.
`query::given_events_sent_one_at_a_time...` pauses 3 s, which is longer than the test client's 2 s,
but it reads only the first item. **Test needed:** a body sent as pieces
each within `request_timeout` but together longer than it (for example
200 ms timeout, five pieces 100 ms apart), read to its end without error.

## Class (b) attempts that passed

### m02: no 5-minute cap on the heartbeat interval a server states — class (b)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -83,6 +83,5 @@ fn quiet<B>(response: &http::Response<B>) -> Duration {
         .filter(|&milliseconds| milliseconds > 0)
         .and_then(|milliseconds| u64::try_from(milliseconds).ok())
         .map_or(DEFAULT_HEARTBEAT, Duration::from_millis)
-        .min(LONGEST_HEARTBEAT)
         .saturating_mul(3)
 }
```

No test caught it. MAPPING.md requires the cap "so that a server cannot remove the deadline".
It changes results only for a header above 300000 ms. **Test needed:** a unit
test of `connection::quiet` on an `http::Response<()>` whose header is
`"999999999"`, expecting 15 min (3 x 5 min).

### m10: the default heartbeat (header absent) is 60 s, not 15 s — class (b)
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -18,7 +18,7 @@ const HEARTBEAT_HEADER: &str = "gotoes-heartbeat-ms";
 
 /// The heartbeat interval when the server states none: the Rust server's
 /// default, `PROTOCOL.md` section 11.
-const DEFAULT_HEARTBEAT: Duration = Duration::from_secs(15);
+const DEFAULT_HEARTBEAT: Duration = Duration::from_secs(60);
 
 /// The longest heartbeat interval taken from a server: section 11's
 /// longest live connection, 5 minutes, so that no header removes the
```

No test caught it. Section 7 says the server states its interval, so a missing header is
outside the protocol. Changing a constant is a mistake an author can make by accident, and the code gives
the number's source. Tests with real time cannot wait 45 s. **Test needed:** a
unit test of `connection::quiet` on a response without the header, and with
each value refused in `given_a_heartbeat_header_of_0_or_not_an_integer...`,
expecting 45 s, and with `"50"` expecting 150 ms.

### m06: the media type checked with `contains`, not compared — class (b)
```diff
--- a/crates/gotoes-client/src/stream/body.rs
+++ b/crates/gotoes-client/src/stream/body.rs
@@ -76,5 +76,5 @@ pub(crate) fn media_type_is(response: &Response<Incoming>, expected: &str) -> bo
         .get(CONTENT_TYPE)
         .and_then(|value| value.to_str().ok())
         .and_then(|value| value.split(';').next())
-        .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case(expected))
+        .is_some_and(|media_type| media_type.to_ascii_lowercase().contains(expected))
 }
```

No test caught it. This compares less than it should: `application/x-ndjson-seq`, or
`foo/text/event-stream`, is accepted. Only a server outside the protocol sends such a type.
**Test needed:** add a near-miss type (for example
`application/x-ndjson2`) to `query::given_a_200_that_is_not_ndjson...` and
`text/event-streams` to `live_errors::given_a_reconnect_answered_with_another_response...`.

### m08: the first `id` field of a frame kept, not the last — class (b)
```diff
--- a/crates/gotoes-client/src/stream/frame.rs
+++ b/crates/gotoes-client/src/stream/frame.rs
@@ -78,7 +78,7 @@ impl Fields {
         let (name, value) = line.split_once(':').unwrap_or((line, ""));
         let value = value.strip_prefix(' ').unwrap_or(value).to_owned();
         match name {
-            "id" => self.id = Some(value),
+            "id" => { if self.id.is_none() { self.id = Some(value) } }
             "event" => self.event = Some(value),
             "data" => match &mut self.data {
                 Some(data) => {
```

No test caught it. In the Server-Sent Events format, a field written twice takes its last value, as the crate
reads section 2's JSON. A server following section 7 writes one `id`
per frame. **Test needed:** a frame with `id: 1\nid: 2` in
`frame::tests::given_each_form_of_section_7_then_it_is_read`, expecting
`Start(2)`. Also `event` written twice.

### m11: any `done` value except `false` read as the end — class (b)
```diff
--- a/crates/gotoes-client/src/stream/historical.rs
+++ b/crates/gotoes-client/src/stream/historical.rs
@@ -109,7 +109,7 @@ impl Historical {
                     .map_err(|problem| self.malformed(problem, line)),
             ));
         }
-        if fields.get("done").is_some_and(|done| done.get() == "true") {
+        if fields.get("done").is_some_and(|done| done.get() != "false") {
             return ControlFlow::Break(None);
         }
         if fields.contains_key("error") {
```

No test caught it. `{"done":null}`, `{"done":1}` and `{"done":"true"}` silently end the stream, when they
should be a response error. Only a server outside section 6 sends them. **Test needed:**
add `{"done":null}` and `{"done":"true"}` to the table of
`query::given_lines_that_are_not_of_section_6_then_each_is_a_response_error`.

## Class (c) attempts that passed (they do not fail the slice)

### m07: `EmptyNamespace` always names filter 0
```diff
--- a/crates/gotoes-client/src/query.rs
+++ b/crates/gotoes-client/src/query.rs
@@ -126,7 +126,7 @@ fn wire_filter(position: usize, filter: &Filter) -> Result<WireFilter<'_>, Error
     };
     if filter.namespace.as_deref() == Some("") {
         return Err(unsupported(UnsupportedReason::EmptyNamespace {
-            filter: position,
+            filter: 0,
         }));
     }
     Ok(WireFilter {
```

No test caught it. This hard-codes the one position the test uses. `NoOwners` is tested at
position 1, `EmptyNamespace` only at 0. **Test that would refuse it:** put
the filter with namespace `Some("")` second in
`query_request::given_a_filter_the_wire_cannot_carry...`, expecting
`EmptyNamespace { filter: 1 }`.

### m18 (constant form): the quiet deadline fixed at 2 s
```diff
--- a/crates/gotoes-client/src/stream/connection.rs
+++ b/crates/gotoes-client/src/stream/connection.rs
@@ -60,7 +60,7 @@ impl Connection {
         if response.status() != http::StatusCode::OK || !media_type_is(&response, EVENT_STREAM) {
             return Err(response);
         }
-        let quiet = quiet(&response);
+        let quiet = Duration::from_secs(2);
         Ok(Self {
             body: Body::new(response, route, quiet),
             lines: Lines::at_any_line_end(limit),
```

No test caught it. This uses the test client's request timeout as a constant, which is a
contrived edit. The tests requested for m04 and m18 above would refuse it.

## Tests needed before this slice passes

1. A reconnect wait that is reset after a frame with an `id` (m01).
2. A heartbeat deadline of exactly three intervals: kept at about 2.4x, a reconnect
   by about 3x plus the wait, and the header used even when it is longer than
   `request_timeout` (m03, m04, m18).
3. A bound on each frame: frames that are each under `max_response_bytes` but together over it (m05).
4. Exactly one `Last-Event-ID` on each reconnect, across three connections (m13).
5. A deadline for each piece of the historical body: a body longer than
   `request_timeout` in total, read to its end (m14).
6. Unit tests of `quiet()` for the cap and the default (m02, m10); near-miss
   media types (m06); a repeated `id` field (m08); `done` values that are
   not `true` (m11).
