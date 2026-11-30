Commit: 0435139e00bb54076c0607172eee6344b74a6c19
Verdict: pass
# S1 adversary review, round five

Base `a5feaf35c5edd2525568868b541a95b42f42a6ca`, Go reference `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`sse/protocol.go`, `sse/query_options.go`, `sse/config.go`). This replaces the report on `3893356`. The library code is unchanged since `4ffe206`. `0435139` extends `given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused` to 2^k + 7 for every `k` in `63..=300`, built by decimal doubling and refused bare, with `-`, with `+` and with leading zeros. It adds a test of the doubling helper, and adds 2^128 + 7 to the Last-Event-ID rows of the Go table. For this review `golden/sse_internal.json` was regenerated from Go `9bdd029` with the checked-in generator; it is byte-for-byte the committed file.

94 wrong implementations of `crates/gotoes-server` were written, each as one edit to a fresh scratch worktree of the commit, and run with `timeout 300 cargo nextest run -p gotoes-server --no-fail-fast`, `CARGO_TARGET_DIR` unset (50 tests pass on the unedited commit). 57 were refused by a test. 37 passed the tests: 32 of class (c), 4 bounds beyond every size the tests use, and 1 that no value the types hold can observe. None is of class (a) or (b).

## Verdict

Pass. X41 (the class (b) variant of round four, a wrapping `u128` accumulator) is now refused by the overflow test and by the table. The same holds for every parser variant tried against `Last-Event-ID` overflow: X37 (64-bit wrapping), X38 (plain arithmetic), X42 (64-bit wrapping with a 40-digit cap), X01 (128-bit parse with `as`), R46 (saturating above 40 digits), X43 (float parse), X44 (only the last 19 digits read) and X45 (only the first 19 characters read). Because the loop runs to 2^300 and no standard Rust integer is wider than 128 bits, it refuses a wrapping accumulator of any width an author can write without a big-integer crate.

Every other plausible careless mistake tried was refused: an unsigned or `u64::cast_signed` parse; a trimmed or partly trimmed header; a sign refused; a zero refused; a clamp; a cursor plus one; a field not cleared or not kept on resume; a resume built from a fresh `QueryOptions`; lossy or normalised data; a trimmed schema type; an unsigned sequence; `write!` or `write_str` in place of `pad` in `Display`; the Go constant name in place of its value (`max_duration`); a debug-formatted reason; no error source; the validation order reversed; the options validated as a live query; the defaults swapped or tied together; and a limit compared in seconds or milliseconds.

What passed is listed below so that the founder can read what the rule let through. Each of the 32 class (c) variants is an edit made on purpose. It treats differently a value, or a class of values, that no test holds, and several were made by taking a caught mistake and excusing the tested values from it. The family tests T1 to T11 would refuse all 32.

## Tests that would refuse the families that passed

- **T1.** In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the data `\xef\xbb\xbf{}` and `{}\n\n\n`. One test refuses F22, F23, F27, F35 and F33, and any edit that drops or changes one byte value at the start or end of the data.
- **T2.** In `frame/tests.rs`, a test that, for every ASCII character `c` and for `\u{feff}`, passes the schema types `c`, `cq` and `qc` and asserts the `event:` line holds them unchanged. Refuses F24, F25 and F26.
- **T3.** Frame rows for the sequences -2, -10, -12346 and `i64::MIN + 1`; better, a loop in `frame/tests.rs` over `-1000..=1000` and `i64::MIN..i64::MIN + 1000` that compares the `id:` line with `sequence.to_string()`. Refuses F32 and every edit that singles out negative sequences.
- **T4.** Add `"7\r"`, `"\r"`, `"\u{b}7"`, `"7\u{c}"`, `"\u{a0}7"`, `"null"`, `"undefined"` and `"NaN"` to the IDs in `golden/gen/sse_gen_test.go.txt` (Go refuses each) and to `given_text_that_is_not_a_sequence_then_it_is_refused`. As a family test: for every `char` in `'\0'..='\u{ff}'` that is not an ASCII digit, `+` or `-`, the values `c`, `c7` and `7c` are refused. Refuses R30, R31, R32 and R37 together.
- **T5.** A second set of configured values in `options_for` and in the Go generator (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and -1, at least -1), recorded for `streamOptions` and `resumeAfter`. Refuses R38, R39, R40, R50, R42, R49, R44 and R43.
- **T6.** Add the ID `"9"` (the table's `to_sequence`) and the resume sequence 9 to `golden/gen/sse_gen_test.go.txt`; or resume after `"9"` as well as `"12"` in `given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`.
- **T7.** In `settings/tests.rs`, run `validate` over the lengths list of `given_a_limit_of_any_length_above_zero_then_it_is_kept`, with 1.5 s, 15 s and 5 minutes added, as the heartbeat, and assert each is accepted. Refuses S33, S34 and S52.
- **T8.** Add `Duration::from_secs(15)` and `Duration::from_mins(5)` to `lengths` in `given_a_limit_of_any_length_above_zero_then_it_is_kept`. Refuses S35 and S36.
- **T9.** In `given_each_configuration_when_validated_then_the_result_is_gos`, also assert that `with_defaults` returns the heartbeat and the query options it was given. Refuses S38 and S40.
- **T10.** A case `from_now: true, latest_n: Some(0)` in `given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`.
- **T11.** `format!("{:*^16}", CloseReason::StreamEnded) == "**stream_ended**"` and `format!("{:->12}", ObservationType::EventSent) == "--event_sent"` in `given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`; and for widths `0..=300`, `format!("{:w$}", reason).len() == max(w, len)` for every variant of both enums. Refuses O14 and O15.

## Accepted by the tests: class (c), listed and not counted (founder decision, 2026-11-29)

### F22: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..e5ee99a 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. A UTF-8 byte order mark at the start of the data is removed. Test that would refuse it: T1.

### F23: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..62747dc 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_suffix(b"\t").unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. One trailing tab of the data is removed. Test that would refuse it: T1.

### F27: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..21a6da9 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_prefix(b" ").filter(|rest| !rest.is_empty()).unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. One leading space of data longer than one byte is removed. Test that would refuse it: T1.

### F35: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..3dae0c9 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_prefix(b"\n").filter(|rest| rest.len() > 1).unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. A leading line feed of data longer than two bytes is removed. Test that would refuse it: T1.

### F33: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..b2a9b06 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -30,6 +30,6 @@ pub fn heartbeat_frame() -> &'static [u8] {
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
-    frame.extend_from_slice(b"\n\n");
+    if !data.ends_with(b"\n\n\n") { frame.extend_from_slice(b"\n\n"); }
     frame
 }
```

No test caught it. No terminating blank line when the data ends in three line feeds. Test that would refuse it: T1.

### F24: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..b2cee8a 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", schema_type.replace('\t', " ")).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it. A tab in the schema type is written as a space. Test that would refuse it: T2.

### F25: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..de0d067 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", schema_type.strip_suffix('\n').unwrap_or(schema_type)).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it. One trailing line feed of the schema type is removed. Test that would refuse it: T2.

### F26: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..b1e3cdf 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", schema_type.trim_start_matches('\u{feff}')).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it. A leading byte order mark of the schema type is removed. Test that would refuse it: T2.

### F32: class (c)

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..200e15f 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {}\nevent: {schema_type}\ndata: ", if sequence < -1 && sequence != i64::MIN { 0 } else { sequence }).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it. Negative sequences other than -1 and `i64::MIN` (the two the tests use) are written as 0. Test that would refuse it: T3.

### R30: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..b3d60c3 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.map(|value| value.strip_suffix('\r').unwrap_or(value)).filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it. A trailing carriage return of the header is removed. Test that would refuse it: T4.

### R31: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..ad0d631 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.map(|value| value.trim_matches(|c| c == '\u{b}' || c == '\u{c}')).filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it. Vertical tabs and form feeds around the header are removed. Test that would refuse it: T4.

### R32: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..4c40195 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.map(|value| value.trim_matches('\u{a0}')).filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it. No-break spaces around the header are removed. Test that would refuse it: T4.

### R37: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..8703f13 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty() && *value != "null") else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it. The header `null` is treated as no header. Test that would refuse it: T4.

### R38: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..74f21a3 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -75,6 +75,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_time = None;
     options.from_interval = None;
     options.from_latest_schema_type = None;
-    options.latest_n = None;
+    options.latest_n = options.latest_n.filter(|count| *count == 0);
     options
 }
```

No test caught it. A configured `latest_n` of 0 is kept on resume. Test that would refuse it: T5.

### R39: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..c197e34 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -74,7 +74,7 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
-    options.from_latest_schema_type = None;
+    options.from_latest_schema_type = options.from_latest_schema_type.filter(String::is_empty);
     options.latest_n = None;
     options
 }
```

No test caught it. An empty configured `from_latest_schema_type` is kept on resume. Test that would refuse it: T5.

### R40: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..00f012d 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -73,7 +73,7 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
     options.from_time = None;
-    options.from_interval = None;
+    options.from_interval = options.from_interval.filter(std::time::Duration::is_zero);
     options.from_latest_schema_type = None;
     options.latest_n = None;
     options
```

No test caught it. A zero configured `from_interval` is kept on resume. Test that would refuse it: T5.

### R50: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..5c99470 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -72,7 +72,7 @@ pub fn stream_options(
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
-    options.from_time = None;
+    options.from_time = options.from_time.filter(|at| at.unix_timestamp() < 0);
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
```

No test caught it. A configured `from_time` before 1970 is kept on resume. Test that would refuse it: T5.

### R42: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..0a66aeb 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,6 +71,7 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
+    if options.to_sequence.is_some_and(|to| to < 0) { options.to_sequence = None; }
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

No test caught it. A negative configured upper bound is dropped on resume. Test that would refuse it: T5.

### R49: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..73e421e 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,6 +71,7 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
+    if options.to_sequence == Some(0) { options.to_sequence = None; }
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

No test caught it. A configured upper bound of 0 is dropped on resume. Test that would refuse it: T5.

### R44: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..a4669bd 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,6 +71,7 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
+    if options.at_least_sequence.is_some_and(|at| at < 0) { options.at_least_sequence = None; }
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

No test caught it. A negative configured `at_least_sequence` is dropped on resume. Test that would refuse it: T5.

### R41: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..c29da65 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,6 +71,7 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
+    if options.to_sequence == Some(sequence) { options.to_sequence = None; }
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

No test caught it. The upper bound is dropped when it equals the cursor. Test that would refuse it: T6.

### R43: class (c)

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..ded4d54 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => Ok(resume_after(options.clone(), options.since_sequence.filter(|since| *since > 12346).map_or(sequence, |since| since.max(sequence)))),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

No test caught it. The resume never goes below a configured `since_sequence` above 12346 (the largest the tests use). Test that would refuse it: T5.

### S33: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..35d3657 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (self.heartbeat.as_secs() > 0 && self.heartbeat.subsec_nanos() > 0) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it. A heartbeat with whole and fractional seconds is refused. Test that would refuse it: T7.

### S34: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..d21225a 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (self.heartbeat > Duration::from_nanos(1) && self.heartbeat < Duration::from_secs(1)) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it. A heartbeat between 1 ns and 1 s (exclusive) is refused. Test that would refuse it: T7.

### S52: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..497b3e9 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat == Duration::from_secs(15) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it. A heartbeat of exactly 15 s is refused. Test that would refuse it: T7.

### S35: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..8b30294 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,7 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero() || self.max_connection_duration == DEFAULT_WRITE_TIMEOUT {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

No test caught it. A maximum duration equal to the write timeout default is replaced by its own default. Test that would refuse it: T8.

### S36: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..a248bbe 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero() || self.write_timeout == DEFAULT_MAX_CONNECTION_DURATION {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

No test caught it. A write timeout equal to the maximum duration default is replaced by its own default. Test that would refuse it: T8.

### S38: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..5640d19 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        self.heartbeat = self.heartbeat.min(Duration::from_hours(2));
         self
     }
```

No test caught it. `with_defaults` caps the heartbeat at 2 h. Test that would refuse it: T9.

### S40: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..5700aa4 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        if self.query_options.latest_n == Some(0) { self.query_options.latest_n = None; }
         self
     }
```

No test caught it. `with_defaults` drops a `latest_n` of 0. Test that would refuse it: T9.

### S53: class (c)

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..2ecee52 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -92,6 +92,7 @@ impl StreamSettings {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
+            .clone().latest_n.filter(|n| *n == 0).map_or_else(|| self.query_options.clone(), |_| QueryOptions { latest_n: None, ..self.query_options.clone() })
             .validate()
             .map_err(StreamSettingsError::QueryOptions)
     }
```

No test caught it. `validate` ignores a `latest_n` of 0, so `from_now` with `latest_n: Some(0)` is accepted. Test that would refuse it: T10.

### O14: class (c)

```diff
diff --git a/crates/gotoes-server/src/observability.rs b/crates/gotoes-server/src/observability.rs
index 090b53e..b710d89 100644
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,7 +75,9 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        let text = &self.as_str()[..formatter.precision().unwrap_or(usize::MAX).min(self.as_str().len())];
+        let pad = formatter.width().unwrap_or(0).saturating_sub(text.len());
+        if matches!(formatter.align(), Some(fmt::Alignment::Left)) { write!(formatter, "{text}{}", " ".repeat(pad)) } else { write!(formatter, "{}{text}", " ".repeat(pad)) }
     }
 }
```

No test caught it. `CloseReason` pads by hand: the fill character and centring are ignored. Test that would refuse it: T11.

### O15: class (c)

```diff
diff --git a/crates/gotoes-server/src/observability.rs b/crates/gotoes-server/src/observability.rs
index 090b53e..e561a9e 100644
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,6 +75,7 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
+        if formatter.width().is_some_and(|width| width > 64) { return formatter.write_str(self.as_str()); }
         formatter.pad(self.as_str())
     }
 }
```

No test caught it. A width above 64 is ignored by `CloseReason`'s `Display`. The earlier round listed it as a bound; it is a check placed where no test reaches, so it is class (c) under the rule as now written. The tests use widths 12 and 16 only. Test that would refuse it: T11.

## Accepted by the tests: bounds beyond every size the tests use (not counted)

### F20

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..7fe254e 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(&data[..data.len().min(1 << 20)]);
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it. Data is cut at 1 MiB. The frame tests cover lengths from 0 to 5 kB.

### R33

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..868bb96 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<i64>().ok().filter(|_| last_event_id.len() <= 40).ok_or(()) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

No test caught it. A header of more than 40 characters is refused. The tests accept digit strings of 1 to 40 characters.

### S31

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..e10e2d0 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat > Duration::from_hours(24) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it. A heartbeat above 24 h is refused. The tests accept heartbeats from 1 ns to 1 h.

### S32

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..b8cbe4c 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat > Duration::from_hours(1) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it. A heartbeat above 1 h is refused. The tests' largest heartbeat is 1 h.

## Accepted by the tests: not observable for any value the types hold (not counted)

### S41: store reason cut at 200 characters

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..37c6be8 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -53,7 +53,7 @@ impl fmt::Display for StreamSettingsError {
             Self::HeartbeatNotPositive => {
                 formatter.write_str("SSE heartbeat must be greater than zero")
             }
-            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason}"),
+            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason:.200}"),
         }
     }
 }
```

No test caught it. Every `QueryOptionsError` text is under 200 characters (the longest, `NegativeAtLeastSequence(i64::MIN)`, is under 100), so no input changes the result today. It would become observable if the store gains a longer reason; T13 would then be a reason longer than 200 characters asserted whole.

## Refused by the tests

### S01

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..97a41fb 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.as_secs() == 0 {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Refused by: `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`.

### S03

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..0095193 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.as_millis() == 0 {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Refused by: `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`.

### R01

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..a50bd07 100644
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

Refused by: `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### S08

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..d7c1c30 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero() || self.write_timeout > Duration::from_hours(48) {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Refused by: `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`.

### S09

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..5fd9e8f 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,7 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero() || self.max_connection_duration > Duration::from_hours(2) {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

Refused by: `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`.

### S19

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..17d9d87 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,7 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero() || (self.write_timeout > self.max_connection_duration && self.write_timeout != Duration::from_hours(24)) {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Refused by: `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`.

### F07

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..ee81f75 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.strip_suffix(b"\r").unwrap_or(data));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`, `table_tests::given_each_event_then_its_frame_is_gos`.

### F09

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..21e69bd 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend(data.iter().copied().filter(|byte| *byte != 0x7f));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `table_tests::given_each_event_then_its_frame_is_gos`.

### R11

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..4e90597 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty() && *value != "\0") else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Refused by: `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### S10

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..75e4c24 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat > self.max_connection_duration * 100 {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `given_only_public_items_then_settings_are_built_defaulted_and_validated`, `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`, `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`, `settings::tests::given_valid_settings_then_they_are_accepted_with_or_without_defaults`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`. (This form refuses a heartbeat whenever the maximum duration is zero, so many tests catch it; the round-one form excused zero and was refused in round two.)

### S14

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..3355392 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || (self.write_timeout > Duration::from_secs(1) && self.heartbeat > self.write_timeout) {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Refused by: `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### F06

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..fc9083d 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(&data[..data.len().min(64)]);
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `table_tests::given_each_event_then_its_frame_is_gos`.

### F08

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..f1c662b 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", &schema_type[..schema_type.len().min(32)]).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Refused by: `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `table_tests::given_each_event_then_its_frame_is_gos`.

### R10

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..e758f8c 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<i64>().ok().filter(|_| last_event_id.len() <= 19).ok_or(()) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X01-i128-as-cast

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..3422f6a 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<i128>().map(|value| value as i64) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X02-u64-then-try-from

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..3d23777 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<u64>().ok().and_then(|value| i64::try_from(value).ok()).ok_or(()) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X03-clamp-negative-to-zero

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..9ecd36d 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) => Ok(resume_after(options, sequence.max(0))),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Refused by: `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`, `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`, `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X04-display-write-macro

```diff
diff --git a/crates/gotoes-server/src/observability.rs b/crates/gotoes-server/src/observability.rs
index 090b53e..47b5629 100644
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,7 +75,7 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        write!(formatter, "{}", self.as_str())
     }
 }
```

Refused by: `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`.

### X05-max-duration-text

```diff
diff --git a/crates/gotoes-server/src/observability.rs b/crates/gotoes-server/src/observability.rs
index 090b53e..6663555 100644
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -63,7 +63,7 @@ impl CloseReason {
     pub const fn as_str(self) -> &'static str {
         match self {
             Self::RequestCancelled => "request_cancelled",
-            Self::MaxDuration => "maximum_duration",
+            Self::MaxDuration => "max_duration",
             Self::WriteTimeout => "write_timeout",
             Self::WriteError => "write_error",
             Self::StreamEnded => "stream_ended",
```

Refused by: `given_each_variant_then_it_can_be_matched_and_its_text_is_gos`, `observability::tests::given_each_close_reason_then_its_text_is_gos_constant`, `table_tests::given_each_close_reason_then_its_text_is_gos`.

### X06-resume-clears-from-primary

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..8d57d23 100644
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

Refused by: `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`, `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`.

### X07-resume-clears-at-least

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..bd870a7 100644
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

Refused by: `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`, `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`.

### X08-utf8-or-empty

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..9dca2ad 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(std::str::from_utf8(data).unwrap_or_default().as_bytes());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`, `table_tests::given_each_event_then_its_frame_is_gos`.

### X09-crlf-normalised

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..e74dd22 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(&String::from_utf8_lossy(data).replace("\r\n", "\n").into_bytes());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`, `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`, `table_tests::given_each_event_then_its_frame_is_gos`.

### X10-schema-type-trimmed

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..83d54d6 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {}\ndata: ", schema_type.trim()).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Refused by: `table_tests::given_each_event_then_its_frame_is_gos`.

### X11-strip-plus-then-u64

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..5d88154 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.strip_prefix('+').unwrap_or(last_event_id).parse::<u64>().ok().and_then(|value| i64::try_from(value).ok()).ok_or(()) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X12-validate-live-options

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..7ef3a9d 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -91,7 +91,7 @@ impl StreamSettings {
         if self.heartbeat.is_zero() {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
-        self.query_options
+        crate::stream_options(&self.query_options, None).unwrap_or_default()
             .validate()
             .map_err(StreamSettingsError::QueryOptions)
     }
```

Refused by: `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X13-defaults-swapped

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..d533be8 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -72,7 +72,7 @@ impl StreamSettings {
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
         if self.max_connection_duration.is_zero() {
-            self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
+            self.max_connection_duration = DEFAULT_WRITE_TIMEOUT;
         }
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
```

Refused by: `given_only_public_items_then_settings_are_built_defaulted_and_validated`, `settings::tests::given_limits_of_zero_then_each_takes_its_default_and_nothing_else_changes`, `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`.

### X14-defaults-both-when-either

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..f5072b9 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,7 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero() || self.write_timeout.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

Refused by: `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`.

### X15-heartbeat-below-ms

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..6640277 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.as_millis() == 0 {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Refused by: `settings::tests::given_valid_settings_then_they_are_accepted_with_or_without_defaults`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X16-heartbeat-not-below-max

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..a4430cd 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat >= self.max_connection_duration {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `given_only_public_items_then_settings_are_built_defaulted_and_validated`, `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`, `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`, `settings::tests::given_valid_settings_then_they_are_accepted_with_or_without_defaults`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X17-error-debug

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..ae13a87 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -53,7 +53,7 @@ impl fmt::Display for StreamSettingsError {
             Self::HeartbeatNotPositive => {
                 formatter.write_str("SSE heartbeat must be greater than zero")
             }
-            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason}"),
+            Self::QueryOptions(reason) => write!(formatter, "SSE QueryOptions: {reason:?}"),
         }
     }
 }
```

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`, `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X18-source-none

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..182bffe 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -62,7 +62,7 @@ impl std::error::Error for StreamSettingsError {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
             Self::HeartbeatNotPositive => None,
-            Self::QueryOptions(reason) => Some(reason),
+            Self::QueryOptions(_) => None,
         }
     }
 }
```

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `settings::tests::given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source`.

### X19-stream-only-on-resume

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..0969a45 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -50,7 +50,6 @@ pub fn stream_options(
     last_event_id: Option<&str>,
 ) -> Result<QueryOptions, RequestRefusal> {
     let options = QueryOptions {
-        stream: true,
         ..configured.clone()
     };
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
```

Refused by: `given_only_public_items_then_stream_options_are_resolved_and_resumed`, `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`, `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`, `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_stream_is_set`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X20-refusal-status-in-display

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..1059e79 100644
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

Refused by: `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`, `resume::tests::given_a_refusal_then_it_is_an_error_whose_text_is_the_message`.

### X21-trim-ascii-whitespace-end-data

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..8f5ba8e 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.trim_ascii_end());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`, `table_tests::given_each_event_then_its_frame_is_gos`.

### X22-zero-header-refused

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..a7f5758 100644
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

Refused by: `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X23-header-with-since-kept-max

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..7745129 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => Ok(resume_after(options.clone(), options.since_sequence.map_or(sequence, |since| since.max(sequence)))),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Refused by: `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X24-resume-plus-one

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..f1e510b 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence.saturating_add(1))),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Refused by: `given_only_public_items_then_stream_options_are_resolved_and_resumed`, `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`, `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`, `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X25-obs-type-display-write-str

```diff
diff --git a/crates/gotoes-server/src/observability.rs b/crates/gotoes-server/src/observability.rs
index 090b53e..2387ae3 100644
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -34,7 +34,7 @@ impl ObservationType {
 
 impl fmt::Display for ObservationType {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        formatter.write_str(self.as_str())
     }
 }
```

Refused by: `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`.

### X26-sequence-unsigned

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..3203445 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {}\nevent: {schema_type}\ndata: ", sequence.unsigned_abs()).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Refused by: `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`, `table_tests::given_each_event_then_its_frame_is_gos`.

### X27-header-trim-start-only

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..0a1b9a1 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,7 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.map(str::trim_start).filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Refused by: `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X28-upper-bound-dropped-below-cursor

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..7b1084a 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,6 +71,7 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
+    if options.to_sequence.is_some_and(|to| to < sequence) { options.to_sequence = None; }
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

Refused by: `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`, `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`.

### X29-heartbeat-missing-trailing-blank

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..c9edd0e 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -6,7 +6,7 @@ mod tests;
 
 /// A comment line and the blank line that ends a frame. A comment carries
 /// no `id`, so it does not change the client's `Last-Event-ID`.
-const HEARTBEAT: &[u8] = b": heartbeat\n\n";
+const HEARTBEAT: &[u8] = b":heartbeat\n\n";
 
 /// The frame written each time the heartbeat interval passes on an open
 /// connection, whether or not events were sent in it: `: heartbeat\n\n`. It
```

Refused by: `frame::tests::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor`, `given_only_public_items_then_frames_are_built`, `table_tests::given_the_heartbeat_frame_then_it_is_gos`.

### X30-data-lines-prefixed

```diff
diff --git a/crates/gotoes-server/src/frame.rs b/crates/gotoes-server/src/frame.rs
index 331e3a7..c537042 100644
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(&data.split(|b| *b == b'\n').collect::<Vec<_>>().join(&b"\ndata: "[..]));
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Refused by: `frame::tests::given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`, `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`, `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`, `table_tests::given_each_event_then_its_frame_is_gos`.

### X34-resume-built-fresh

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..556b284 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -70,7 +70,7 @@ pub fn stream_options(
 /// selectors are kept.
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
-    options.since_sequence = Some(sequence);
+    options = QueryOptions { since_sequence: Some(sequence), to_sequence: options.to_sequence, stream: options.stream, ..QueryOptions::default() };
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

Refused by: `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`, `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`.

### X35-error-text-capitalised

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..299dbd2 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -60,7 +60,7 @@ pub fn stream_options(
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
-            message: "invalid Last-Event-ID".to_owned(),
+            message: "Invalid Last-Event-ID".to_owned(),
         }),
     }
 }
```

Refused by: `given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error`, `resume::tests::given_a_refusal_then_it_is_an_error_whose_text_is_the_message`, `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X36-heartbeat-check-after-options

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..951feaf 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,11 +88,12 @@ impl StreamSettings {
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

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `settings::tests::given_a_zero_heartbeat_and_refused_options_then_the_heartbeat_is_reported_first`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X37-hand-parser-wrapping

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..92034b6 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match parse_wrapping(last_event_id) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
@@ -78,3 +78,32 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.latest_n = None;
     options
 }
+
+fn parse_wrapping(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() { return Err(()); }
+    let mut value: i64 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value.wrapping_mul(10).wrapping_add(i64::from(byte - b'0'));
+    }
+    Ok(if negative { value.wrapping_neg() } else { value })
+}
+fn parse_plain(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() { return Err(()); }
+    let mut value: i64 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value * 10 + i64::from(byte - b'0');
+    }
+    Ok(if negative { -value } else { value })
+}
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X38-hand-parser-plain

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..78f4cfd 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match parse_plain(last_event_id) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
@@ -78,3 +78,32 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.latest_n = None;
     options
 }
+
+fn parse_wrapping(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() { return Err(()); }
+    let mut value: i64 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value.wrapping_mul(10).wrapping_add(i64::from(byte - b'0'));
+    }
+    Ok(if negative { value.wrapping_neg() } else { value })
+}
+fn parse_plain(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() { return Err(()); }
+    let mut value: i64 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value * 10 + i64::from(byte - b'0');
+    }
+    Ok(if negative { -value } else { value })
+}
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### R46

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..3d4c84c 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -58,6 +58,7 @@ pub fn stream_options(
     };
     match last_event_id.parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Err(_) if last_event_id.bytes().all(|byte| byte.is_ascii_digit()) && last_event_id.len() > 40 => Ok(resume_after(options, i64::MAX)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`.

### X39-u64-cast-signed

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..1995b6f 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<u64>().map(u64::cast_signed) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X40-validate-skips-options-when-from-now

```diff
diff --git a/crates/gotoes-server/src/settings.rs b/crates/gotoes-server/src/settings.rs
index e040f9b..5438ff9 100644
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -91,8 +91,8 @@ impl StreamSettings {
         if self.heartbeat.is_zero() {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
-        self.query_options
-            .validate()
+        Some(&self.query_options).filter(|o| !o.from_now).map_or(Ok(()), QueryOptions::validate)
+            
             .map_err(StreamSettingsError::QueryOptions)
     }
 }
```

Refused by: `given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched`, `settings::tests::given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`, `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`.

### X41-u128-wrapping

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..30ac2c6 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match parse_wide(last_event_id) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
@@ -78,3 +78,19 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.latest_n = None;
     options
 }
+
+fn parse_wide(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() { return Err(()); }
+    let mut value: u128 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value.wrapping_mul(10).wrapping_add(u128::from(byte - b'0'));
+    }
+    let value = i64::try_from(value).map_err(|_| ())?;
+    Ok(if negative { -value } else { value })
+}
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X42-i64-wrapping-digit-cap

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..5556635 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match parse_wrapping(last_event_id) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
@@ -78,3 +78,18 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.latest_n = None;
     options
 }
+
+fn parse_wrapping(text: &str) -> Result<i64, ()> {
+    let (negative, digits) = match text.as_bytes().first() {
+        Some(b'-') => (true, &text[1..]),
+        Some(b'+') => (false, &text[1..]),
+        _ => (false, text),
+    };
+    if digits.is_empty() || digits.trim_start_matches('0').len() > 40 { return Err(()); }
+    let mut value: i64 = 0;
+    for byte in digits.bytes() {
+        if !byte.is_ascii_digit() { return Err(()); }
+        value = value.wrapping_mul(10).wrapping_add(i64::from(byte - b'0'));
+    }
+    Ok(if negative { value.wrapping_neg() } else { value })
+}
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X43-f64-parse

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..d255b88 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.parse::<f64>().ok().filter(|v| v.fract() == 0.0 && *v <= 9.223_372_036_854_776e18 && !last_event_id.contains(['.', 'e', 'E', 'i', 'n', 'I', 'N'])).map(|v| v as i64).ok_or(()) {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X44-last-19-digits

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..1db34b7 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.get(last_event_id.len().saturating_sub(19)..).unwrap_or(last_event_id).parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### X45-first-19-chars

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
index 2ffe7e6..e762958 100644
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,7 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id.get(..19).unwrap_or(last_event_id).parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Refused by: `resume::tests::given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused`, `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.
