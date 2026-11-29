Commit: 90f0b05623aebb918657b48651e979de49fcba3f
Verdict: fail
# S1 adversary review

Base `dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4`, Go reference `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

54 wrong implementations of `crates/gotoes-server` were written, each as one edit to a scratch worktree of the commit, and each was run with `cargo nextest run --workspace --all-targets` (158 tests pass on the unedited commit). 39 were refused by a test. 15 were accepted by the tests; each of those was then formatted and run through `scripts/check full`, which exited 0 for every one, so no lint, structure check or documentation check refuses them either.

Of the 15 accepted: 11 count against the verdict (2 of class (a), 1 of class (b), 8 of class (c)), 3 are bounds beyond every size the tests use and do not count, and 1 is not a wrong implementation by any stated rule and is recorded only.

The verdict is fail because of S01: `with_defaults` is tested with a set `max_connection_duration` of 1 ns but a set `write_timeout` of 24 hours only, so the write timeout can be compared in whole seconds and every test still passes. One test (named under S01) refuses S01, S03, S08, S09 and S19 together.

The frames, the resume options, the observation values and `validate` are covered closely: the 3084-row and 2762-row tables refused every plausible mistake tried against them but one (R01, a `Last-Event-ID` of white space alone), and the rest of what passed there needed an edit made to fit the tables.

## Accepted by the tests: counted

### S01-write-timeout-under-a-second-defaulted: class (a)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -73,7 +73,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.as_secs() == 0 {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

No test caught it; `scripts/check full` exits 0.

`as_secs() == 0` in place of `is_zero()` for the write timeout. A write timeout of 500 ms, or any value under one second, is replaced by 15 s. An application that sets a short write timeout gets a limit thirty times longer and is told nothing. The same edit on `max_connection_duration` is caught (S02), because that field is tested with 1 ns; `write_timeout` is tested only with zero and with 24 hours.

Test needed: In `settings/tests.rs`, `given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`: also give `write_timeout: Duration::from_nanos(1)` (and a value such as 500 ms) and assert it is kept. Better, one test that runs `with_defaults` over a list of set values for each limit (1 ns, 1 ms, 999 ms, 1 s, 24 h, `Duration::MAX`) and asserts each is returned unchanged; that test also refuses S03, S08, S09 and S19.

### S03-write-timeout-under-a-millisecond-defaulted: class (a)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -73,7 +73,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.as_millis() == 0 {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

No test caught it; `scripts/check full` exits 0.

The same mistake with `as_millis() == 0`: a write timeout under one millisecond is replaced by 15 s. Less likely to be set by an application than a value under a second, but the same careless edit.

Test needed: The test named for S01.

### R01-blank-header-is-no-header: class (b)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.trim().is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

`value.trim().is_empty()` in place of `value.is_empty()`. A `Last-Event-ID` that is only white space (`" "`, `"\t"`) is treated as no header and the stream starts from the configured options; Go's `streamOptions` refuses it with 400. The edit is one a careless author could make. Class (b) and not (a) because HTTP servers remove leading and trailing white space from a header value before the application sees it, so a handler built on one passes `""`; a caller that reads the header bytes itself can send it. The table has ` 7`, `7 `, `\t7` and `7\n` but no value that is white space alone.

Test needed: Add `" "`, `"\t"` and `"\n"` to the IDs in `golden/gen/sse_gen_test.go.txt` and regenerate `golden/sse_internal.json` (Go refuses each), and add `" "` to the refused list in `resume/tests.rs`, `given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`.

### S08-write-timeout-above-48-hours-defaulted: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -73,7 +73,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero() || self.write_timeout > Duration::from_hours(48) {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

No test caught it; `scripts/check full` exits 0.

A write timeout above 48 hours is replaced by the default. `with_defaults` is tested with one set write timeout (24 hours), which is one example and not a range of sizes, so the exception for bounds does not apply.

Test needed: The test named for S01.

### S09-max-duration-capped-large: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -70,7 +70,7 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero() || self.max_connection_duration > Duration::from_hours(2) {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

No test caught it; `scripts/check full` exits 0.

A maximum connection duration above two hours is replaced by five minutes. `with_defaults` is tested with one set maximum (1 ns); the table in `golden/sse.json` has 1 s, but its test reads only what `validate` returns. One example, so the exception for bounds does not apply.

Test needed: The test named for S01.

### S19-write-timeout-above-max-duration-defaulted: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -73,7 +73,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero() || (self.write_timeout > self.max_connection_duration && self.write_timeout != Duration::from_hours(24)) {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

No test caught it; `scripts/check full` exits 0.

A write timeout longer than the maximum connection duration is replaced by the default, except the one value the test uses. Written to show that the only set write timeout `with_defaults` is tested with is 24 hours; without the exception for 24 hours the edit is caught by `given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`.

Test needed: The test named for S01, with a set write timeout longer than a set maximum.

### F07-strip-one-trailing-cr: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_suffix(b"\r").unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it; `scripts/check full` exits 0.

One carriage return at the end of the data is removed. Go writes it. The tables hold data with a carriage return in the middle (`one\rtwo`, `one\r\ntwo`) and data ending in a line feed, but none ending in a carriage return. Compact JSON never ends in one, so no application input changes; the edit is deliberate.

Test needed: A frame case whose data ends in `\r` (and one ending in `\r\n`) in `golden/gen/sse_gen_test.go.txt`, or in `frame/tests.rs`, `given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`.

### F09-data-byte-0x7f-dropped: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend(data.iter().copied().filter(|byte| *byte != 0x7f));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it; `scripts/check full` exits 0.

Every byte 0x7f is removed from the data. The data in the tests holds 0x00, 0x80, 0xfe and 0xff among the bytes that are not text, and not 0x7f. Any one byte value the tests do not use can be dropped in the same way. Deliberate; valid JSON holds no raw 0x7f only by convention, so class (c) and not (b).

Test needed: In `frame/tests.rs`, a test that passes all 256 byte values as the data (`(0..=255).collect::<Vec<u8>>()`) and asserts the frame is the prefix, those 256 bytes and `\n\n`.

### R11-nul-header-is-no-header: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.trim_matches('\0').is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

A header value made only of NUL bytes is treated as no header. A deliberate edit; an HTTP server refuses a NUL in a header.

Test needed: A refused-ID case `"\0"` in the same two places as for R01.

### S10-heartbeat-far-above-max-duration-refused: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,7 +87,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (!self.max_connection_duration.is_zero() && self.heartbeat > self.max_connection_duration.saturating_mul(4_000_000_000)) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it; `scripts/check full` exits 0.

A heartbeat more than 4,000,000,000 times the maximum connection duration is refused. The plain form of this mistake (a heartbeat longer than the maximum is refused) is caught, as S15. The factor was chosen to pass the one table row that has a heartbeat of 1 s with a maximum of 1 ns; it is a deliberate edit.

Test needed: Rows in `golden/sse.json` (the `config` cases of `golden/gen/main.go`) with a heartbeat of an hour or more against a maximum of 1 ns.

### S14-heartbeat-above-write-timeout-over-a-second-refused: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,7 +87,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (!self.write_timeout.is_zero() && self.heartbeat > self.write_timeout && self.write_timeout > Duration::from_secs(1)) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it; `scripts/check full` exits 0.

A heartbeat longer than the write timeout is refused when the write timeout is above one second. The plain form (S16) is caught; the extra condition was chosen to pass the table, whose only write timeouts are 0, 1 ns and one hour against heartbeats of 1 ns and 1 s. Deliberate.

Test needed: Rows in `golden/sse.json` with a heartbeat longer than a write timeout that is itself above one second, for example a heartbeat of one minute with a write timeout of 15 s.

## Accepted by the tests: bounds beyond every size the tests use (not counted)

Each is a limit above the largest size any test uses, and the tests cover a range of sizes for the value concerned.

### F06-data-capped-at-64-bytes

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(&data[..data.len().min(64)]);
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. Only the first 64 bytes of the data are written. The tests use data of 0 to 33 bytes, at 13 different values, so a range is covered and the bound is beyond it. A frame test with data of a few kilobytes would move the bound a careless fixed buffer has to exceed; real quote events are longer than 33 bytes.

### F08-schema-type-capped-at-32-chars

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -27,7 +27,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {schema_type:.32}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it. Only the first 32 characters of the schema type are written. The tests use schema types of 0 to 21 characters.

### R10-more-than-19-chars-refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()).map(|value| if value.len() > 19 { "x" } else { value }) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it. A `Last-Event-ID` longer than 19 characters is refused, so `00000000000000000007` is refused where Go accepts it. The tests accept IDs of 1 to 19 characters and refuse two of 19 and 20.

## Accepted by the tests: not a wrong implementation (not counted)

### O02-display-ignores-padding

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -34,7 +34,7 @@ impl ObservationType {
 
 impl fmt::Display for ObservationType {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.write_str(self.as_str())
+        formatter.pad(self.as_str())
     }
 }
 
```

`Display` for `ObservationType` written with `formatter.pad`, so that `format!("{kind:>20}")` pads. The tests accept it. Not counted: Go has no counterpart, `MAPPING.md` does not say whether a width applies, and the result of `to_string()` and `{}` is the same. Recorded so that the choice is made on purpose; a test of `format!("{:>20}", CloseReason::StreamEnded)` would fix either behaviour.

## Refused by the tests

Test names are in `gotoes-server`; a name with no module is in `tests/public_api.rs`.

### F01-lossy-utf8

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(String::from_utf8_lossy(data).as_bytes());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Caught by:

- `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F02-trim-data-end

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.trim_ascii_end());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Caught by:

- `table_tests::given_each_event_then_its_frame_is_gos`

### F03-data-per-line

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -27,8 +27,14 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    let mut frame = format!("id: {sequence}\nevent: {schema_type}\n").into_bytes();
+    for (index, line) in data.split(|byte| *byte == b'\n').enumerate() {
+        if index > 0 {
+            frame.push(b'\n');
+        }
+        frame.extend_from_slice(b"data: ");
+        frame.extend_from_slice(line);
+    }
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Caught by:

- `frame::tests::given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F04-unsigned-sequence

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -27,7 +27,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {}\nevent: {schema_type}\ndata: ", sequence.unsigned_abs()).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F05-trim-schema-type

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -27,7 +27,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", schema_type.trim()).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `table_tests::given_each_event_then_its_frame_is_gos`

### F10-heartbeat-crlf

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -6,7 +6,7 @@ mod tests;
 
 /// A comment line and the blank line that ends a frame. A comment carries
 /// no `id`, so it does not change the client's `Last-Event-ID`.
-const HEARTBEAT: &[u8] = b": heartbeat\n\n";
+const HEARTBEAT: &[u8] = b": heartbeat\r\n\r\n";
 
 /// The frame written when a stream has been idle for the heartbeat
 /// interval: `: heartbeat\n\n`. It reports that the connection is open and
```

Caught by:

- `frame::tests::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor`
- `given_only_public_items_then_frames_are_built`
- `table_tests::given_the_heartbeat_frame_then_it_is_gos`

### F11-empty-schema-type-omits-event-line

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -27,7 +27,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\n").into_bytes();
+    if !schema_type.is_empty() {
+        frame.extend_from_slice(format!("event: {schema_type}\n").as_bytes());
+    }
+    frame.extend_from_slice(b"data: ");
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_empty_data_or_an_empty_schema_type_then_the_field_is_written_with_nothing_after_the_space`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F12-no-second-blank-line-when-data-ends-in-newline

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,6 +29,8 @@ pub fn heartbeat_frame() -> &'static [u8] {
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
-    frame.extend_from_slice(b"\n\n");
+    while !frame.ends_with(b"\n\n") {
+        frame.push(b'\n');
+    }
     frame
 }
```

Caught by:

- `table_tests::given_each_event_then_its_frame_is_gos`

### O01-display-debug-name

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,7 +75,7 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.write_str(self.as_str())
+        fmt::Debug::fmt(self, formatter)
     }
 }
 
```

Caught by:

- `given_each_variant_then_it_can_be_matched_and_its_text_is_gos`
- `observability::tests::given_each_close_reason_then_its_text_is_gos_constant`
- `table_tests::given_each_close_reason_then_its_text_is_gos`

### R02-parse-u64

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,8 +56,8 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+    match last_event_id.parse::<u64>().map(i64::try_from) {
+        Ok(Ok(sequence)) => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R03-trim-before-parse

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.trim().parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R04-zero-refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence > 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R05-empty-not-skipped

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_stream_is_set`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R06-never-below-configured-since

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,10 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => {
+            let floor = configured.since_sequence.unwrap_or(sequence);
+            Ok(resume_after(options, sequence.max(floor)))
+        },
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R07-resume-keeps-latest-n

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -75,6 +75,5 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_time = None;
     options.from_interval = None;
     options.from_latest_schema_type = None;
-    options.latest_n = None;
     options
 }
```

Caught by:

- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R08-resume-drops-upper-bound-below-cursor

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,8 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    if options.to_sequence.is_some_and(|upper| upper <= sequence) {
+        options.to_sequence = None;
+    }
     options
 }
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R09-stream-not-set-without-header

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -54,7 +54,7 @@ pub fn stream_options(
         ..configured.clone()
     };
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
-        return Ok(options);
+        return Ok(configured.clone());
     };
     match last_event_id.parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
```

Caught by:

- `given_only_public_items_then_stream_options_are_resolved_and_resumed`
- `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`
- `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_stream_is_set`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R12-leading-plus-stripped-by-hand

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.trim_start_matches('+').parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Caught by:

- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R13-resume-clears-from-primary

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    options.from_primary = false;
     options
 }
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R14-refusal-display-with-status

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -23,7 +23,7 @@ pub struct RequestRefusal {
 
 impl fmt::Display for RequestRefusal {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.write_str(&self.message)
+        write!(formatter, "{} {}", self.status, self.message)
     }
 }
 
```

Caught by:

- `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`
- `resume::tests::given_a_refusal_then_it_is_an_error_whose_text_is_the_message`

### R15-status-422

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -9,7 +9,7 @@ use gotoes::QueryOptions;
 mod tests;
 
 /// The HTTP status 400 Bad Request.
-const BAD_REQUEST: u16 = 400;
+const BAD_REQUEST: u16 = 422;
 
 /// An HTTP status and message to answer a request with, written before any
 /// stream headers.
```

Caught by:

- `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`
- `resume::tests::given_a_refusal_then_it_is_an_error_whose_text_is_the_message`
- `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R16-leading-zeros-stripped-then-empty

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.trim_start_matches('0').parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R17-resume-saturates-at-configured-upper-bound

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,10 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => {
+            let upper = configured.to_sequence.unwrap_or(i64::MAX);
+            Ok(resume_after(options, sequence.min(upper)))
+        },
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R18-cursor-above-upper-bound-refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 && configured.to_sequence.is_none_or(|upper| sequence <= upper) => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R19-resume-clears-at-least-sequence

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    options.at_least_sequence = None;
     options
 }
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R20-resume-clears-stream

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    options.stream = false;
     options
 }
```

Caught by:

- `given_only_public_items_then_stream_options_are_resolved_and_resumed`
- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`
- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R21-largest-sequence-refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if (0..i64::MAX).contains(&sequence) => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted_and_no_more`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### S02-max-duration-under-a-second-defaulted

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -70,7 +70,7 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.as_secs() == 0 {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

### S04-validate-with-stream-set

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -90,8 +90,11 @@ impl StreamSettings {
         if self.heartbeat.is_zero() {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
-        self.query_options
-            .validate()
+        QueryOptions {
+            stream: true,
+            ..self.query_options.clone()
+        }
+        .validate()
             .map_err(StreamSettingsError::QueryOptions)
     }
 }
```

Caught by:

- `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S05-heartbeat-under-a-second-refused

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,7 +87,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.as_secs() == 0 {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Caught by:

- `settings::tests::given_valid_settings_then_they_are_accepted_with_or_without_defaults`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S06-validate-order-reversed

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,11 +87,12 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
+        self.query_options
+            .validate()
+            .map_err(StreamSettingsError::QueryOptions)?;
         if self.heartbeat.is_zero() {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
-        self.query_options
-            .validate()
-            .map_err(StreamSettingsError::QueryOptions)
+        Ok(())
     }
 }
```

Caught by:

- `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`
- `settings::tests::given_a_zero_heartbeat_and_refused_options_then_the_heartbeat_is_reported_first`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S07-write-timeout-capped-at-max-duration

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -76,6 +76,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        self.write_timeout = self.write_timeout.min(self.max_connection_duration);
         self
     }
 
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

### S11-source-none

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -61,7 +61,7 @@ impl std::error::Error for StreamSettingsError {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
             Self::HeartbeatNotPositive => None,
-            Self::QueryOptions(reason) => Some(reason),
+            Self::QueryOptions(_) => None,
         }
     }
 }
```

Caught by:

- `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`
- `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`

### S12-display-debug-reason

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -52,7 +52,7 @@ impl fmt::Display for StreamSettingsError {
             Self::HeartbeatNotPositive => {
                 formatter.write_str("SSE heartbeat must be greater than zero")
             }
-            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason}"),
+            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason:?}"),
         }
     }
 }
```

Caught by:

- `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`
- `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`
- `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S13-write-timeout-default-is-max-default

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
-            self.write_timeout = DEFAULT_WRITE_TIMEOUT;
+            self.write_timeout = DEFAULT_WRITE_TIMEOUT.min(self.max_connection_duration);
         }
         self
     }
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

### S15-heartbeat-above-max-duration-refused

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,7 +87,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (!self.max_connection_duration.is_zero() && self.heartbeat > self.max_connection_duration) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S16-heartbeat-not-below-write-timeout-refused

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -87,7 +87,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (!self.write_timeout.is_zero() && self.heartbeat >= self.write_timeout) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S17-defaults-also-set-stream

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -76,6 +76,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        self.query_options.stream = true;
         self
     }
 
```

Caught by:

- `given_only_public_items_then_settings_are_built_defaulted_and_validated`
- `settings::tests::given_limits_of_zero_then_each_takes_its_default_and_nothing_else_changes`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S18-write-timeout-defaulted-only-when-max-is

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -72,8 +72,10 @@ impl StreamSettings {
     pub fn with_defaults(mut self) -> Self {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
-        }
-        if self.write_timeout.is_zero() {
+            if self.write_timeout.is_zero() {
+                self.write_timeout = DEFAULT_WRITE_TIMEOUT;
+            }
+        } else if self.write_timeout.is_zero() && self.max_connection_duration < Duration::from_nanos(1) {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

