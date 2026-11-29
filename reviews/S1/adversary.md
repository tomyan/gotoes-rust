Commit: 4ffe2066f9faca501d943dc087012dbe8c8d700b
Verdict: fail
# S1 adversary review

Base `dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4`, Go reference `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. This replaces the report on `90f0b05`.

87 wrong implementations of `crates/gotoes-server` were written, each as one edit to a scratch worktree of the commit, formatted, and run with `cargo nextest run --workspace --all-targets` (183 tests pass on the unedited commit). 47 were refused by a test or did not compile against the tests. 2 passed the tests and were refused by `scripts/check full` (the lints, or the public-surface check). 38 passed the tests and `scripts/check full` (exit 0 for each).

Of the 38 accepted: 31 count against the verdict, all of class (c); 7 are bounds beyond every size the tests use and do not count. No accepted variant is of class (a) or class (b).

All 14 variants the earlier report recorded as accepted and counted or as bounds (S01, S03, R01, S08, S09, S19, F07, F09, R11, S10, S14, F06, F08, R10) were run again and are now refused by a test. Its O02 is now the implementation (`formatter.pad`), and the reverse edit is refused (O10, O11).

The verdict is fail because the rule is that any wrong implementation that passes fails the slice, bounds excepted. What is left is this: every plausible careless mistake tried (a trimmed header, a limit compared in whole seconds or milliseconds, a field not cleared or not kept on resume, lossy text, a clamped sequence, a second validation, a limit capped by the other) is refused. Each of the 31 that passed is an edit made on purpose to treat differently a value, or a class of values, that no test holds; several were made by taking a caught mistake and excusing the tested values from it. Eleven tests or sets of table rows, named below, refuse all 31.

## Accepted by the tests: counted

### Frames: the data

#### F22: UTF-8 byte order mark stripped from data: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

A UTF-8 byte order mark at the start of the data is removed. No data in the tests starts with `ef bb bf`.

Test needed: In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the explicit data `\xef\xbb\xbf{}` and `{}\n\n\n`. Or the same rows in `golden/gen/sse_gen_test.go.txt`.

#### F23: one trailing tab stripped: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

One tab at the end of the data is removed. No data in the tests ends with a tab except the 256-byte row, where 0x09 is in the middle.

Test needed: In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the explicit data `\xef\xbb\xbf{}` and `{}\n\n\n`. Or the same rows in `golden/gen/sse_gen_test.go.txt`.

#### F27: one leading space of data stripped: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(
+        data.strip_prefix(b" ")
+            .filter(|rest| !rest.is_empty())
+            .unwrap_or(data),
+    );
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it; `scripts/check full` exits 0.

One leading space of the data is removed when more data follows it. The tests have data that is one space alone and none that starts with a space and continues.

Test needed: In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the explicit data `\xef\xbb\xbf{}` and `{}\n\n\n`. Or the same rows in `golden/gen/sse_gen_test.go.txt`.

#### F35: leading LF of longer data stripped: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(
+        data.strip_prefix(b"\n")
+            .filter(|rest| rest.len() > 1)
+            .unwrap_or(data),
+    );
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

No test caught it; `scripts/check full` exits 0.

A leading line feed is removed from data of three bytes or more. The tests have `\n` and `\n\n` as whole data and no longer data that starts with a line feed.

Test needed: In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the explicit data `\xef\xbb\xbf{}` and `{}\n\n\n`. Or the same rows in `golden/gen/sse_gen_test.go.txt`.

#### F33: no terminator when data ends in three LF: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -30,6 +30,10 @@ pub fn heartbeat_frame() -> &'static [u8] {
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
-    frame.extend_from_slice(b"\n\n");
+    frame.extend_from_slice(if data.ends_with(b"\n\n\n") {
+        b""
+    } else {
+        b"\n\n"
+    });
     frame
 }
```

No test caught it; `scripts/check full` exits 0.

The two line feeds that end the frame are not written when the data ends in three line feeds. The tests have data ending in one and in two.

Test needed: In `frame/tests.rs`, a test that, for every byte value `b`, passes the data `[b]`, `[b, b'x']`, `[b'x', b]` and `[b, b, b]` and asserts the frame is the prefix, those bytes and `\n\n`; and the explicit data `\xef\xbb\xbf{}` and `{}\n\n\n`. Or the same rows in `golden/gen/sse_gen_test.go.txt`.

### Frames: the schema type and the sequence

#### F24: tab in schema type written as space: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!(
+        "id: {sequence}\nevent: {}\ndata: ",
+        schema_type.replace('\t', " ")
+    )
+    .into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it; `scripts/check full` exits 0.

A tab in the schema type is written as a space. No schema type in the tests holds a tab.

Test needed: In `frame/tests.rs`, a test that, for every ASCII character `c` and for `\u{feff}`, passes the schema types `c`, `cq` and `qc` and asserts the `event:` line holds them unchanged. Or rows in `golden/gen/sse_gen_test.go.txt` with a schema type holding a tab, one ending in `\n`, and one starting with `\u{feff}`.

#### F25: trailing LF of schema type stripped: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!(
+        "id: {sequence}\nevent: {}\ndata: ",
+        schema_type.trim_end_matches('\n')
+    )
+    .into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it; `scripts/check full` exits 0.

Line feeds at the end of the schema type are removed. The schema types in the tests hold line feeds in the middle only.

Test needed: In `frame/tests.rs`, a test that, for every ASCII character `c` and for `\u{feff}`, passes the schema types `c`, `cq` and `qc` and asserts the `event:` line holds them unchanged. Or rows in `golden/gen/sse_gen_test.go.txt` with a schema type holding a tab, one ending in `\n`, and one starting with `\u{feff}`.

#### F26: BOM stripped from schema type: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!(
+        "id: {sequence}\nevent: {}\ndata: ",
+        schema_type.trim_start_matches('\u{feff}')
+    )
+    .into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it; `scripts/check full` exits 0.

A byte order mark at the start of the schema type is removed.

Test needed: In `frame/tests.rs`, a test that, for every ASCII character `c` and for `\u{feff}`, passes the schema types `c`, `cq` and `qc` and asserts the `event:` line holds them unchanged. Or rows in `golden/gen/sse_gen_test.go.txt` with a schema type holding a tab, one ending in `\n`, and one starting with `\u{feff}`.

#### F32: negative sequences other than -1 and MIN written as 0: class (c)

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,15 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!(
+        "id: {}\nevent: {schema_type}\ndata: ",
+        if sequence < -1 && sequence != i64::MIN {
+            0
+        } else {
+            sequence
+        }
+    )
+    .into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

No test caught it; `scripts/check full` exits 0.

Every negative sequence but -1 and the smallest `i64` is written as 0. The plain form (`sequence.max(0)`, F34) is caught; the two negative sequences in the tests are the two this edit leaves alone. A store gives no negative sequence.

Test needed: Frame rows in `golden/gen/sse_gen_test.go.txt` for the sequences -2, -10, -12346 and the smallest `i64` plus one; or in `frame/tests.rs`, `given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`, the same sequences with the frame written out.

### Resume: the header value

#### R30: trailing CR of header stripped: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,10 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id
+        .map(|value| value.trim_end_matches('\r'))
+        .filter(|value| !value.is_empty())
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

Carriage returns at the end of the header value are removed, so `7\r` resumes after 7. Go refuses it. The table has `7\n`, `7 `, ` 7` and `\t7` and no value with a carriage return. An HTTP server does not pass a carriage return in a header value.

Test needed: Add `"7\r"`, `"\r"`, `"\u{b}7"`, `"7\u{c}"`, `"\u{a0}7"`, `"null"`, `"undefined"` and `"NaN"` to the IDs in `golden/gen/sse_gen_test.go.txt` and regenerate `golden/sse_internal.json` (Go refuses each), and to the list in `resume/tests.rs`, `given_text_that_is_not_a_sequence_then_it_is_refused`.

#### R31: VT and FF around header stripped: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,10 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id
+        .map(|value| value.trim_matches(|c| c == '\u{b}' || c == '\u{c}'))
+        .filter(|value| !value.is_empty())
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

Vertical tabs and form feeds around the header value are removed.

Test needed: Add `"7\r"`, `"\r"`, `"\u{b}7"`, `"7\u{c}"`, `"\u{a0}7"`, `"null"`, `"undefined"` and `"NaN"` to the IDs in `golden/gen/sse_gen_test.go.txt` and regenerate `golden/sse_internal.json` (Go refuses each), and to the list in `resume/tests.rs`, `given_text_that_is_not_a_sequence_then_it_is_refused`.

#### R32: NBSP around header stripped: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,10 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id
+        .map(|value| value.trim_matches('\u{a0}'))
+        .filter(|value| !value.is_empty())
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

No-break spaces around the header value are removed.

Test needed: Add `"7\r"`, `"\r"`, `"\u{b}7"`, `"7\u{c}"`, `"\u{a0}7"`, `"null"`, `"undefined"` and `"NaN"` to the IDs in `golden/gen/sse_gen_test.go.txt` and regenerate `golden/sse_internal.json` (Go refuses each), and to the list in `resume/tests.rs`, `given_text_that_is_not_a_sequence_then_it_is_refused`.

#### R37: header null is no header: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,8 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty() && *value != "null")
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0.

The header value `null` is treated as no header; Go refuses it with 400. Any one string the tests do not hold can be given the same treatment; `null` and `undefined` are the ones a browser script is most likely to send by mistake.

Test needed: Add `"7\r"`, `"\r"`, `"\u{b}7"`, `"7\u{c}"`, `"\u{a0}7"`, `"null"`, `"undefined"` and `"NaN"` to the IDs in `golden/gen/sse_gen_test.go.txt` and regenerate `golden/sse_internal.json` (Go refuses each), and to the list in `resume/tests.rs`, `given_text_that_is_not_a_sequence_then_it_is_refused`.

### Resume: values of the configured options the tests do not use

#### R38: latest_n of 0 kept on resume: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

A configured `latest_n` of 0 is kept on a resume, with `since_sequence`; Go clears it. The store accepts `latest_n: Some(0)` alone, and refuses it with a start selector, so the resumed options would be refused.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R39: empty from_latest_schema_type kept on resume: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

A configured `from_latest_schema_type` that is the empty string is kept on a resume.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R40: zero from_interval kept on resume: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

A configured `from_interval` of zero is kept on a resume.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R50: from_time before 1970 kept on resume: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -72,7 +72,7 @@ pub fn stream_options(
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
-    options.from_time = None;
+    options.from_time = options.from_time.filter(|time| time.unix_timestamp() < 0);
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
```

No test caught it; `scripts/check full` exits 0.

A configured `from_time` before 1970 is kept on a resume.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R42: negative upper bound dropped on resume: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    options.to_sequence = options.to_sequence.filter(|upper| *upper >= 0);
     options
 }
```

No test caught it; `scripts/check full` exits 0.

A negative `to_sequence` is removed on a resume; Go keeps it.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R49: upper bound of 0 dropped: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -51,6 +51,7 @@ pub fn stream_options(
 ) -> Result<QueryOptions, RequestRefusal> {
     let options = QueryOptions {
         stream: true,
+        to_sequence: configured.to_sequence.filter(|upper| *upper != 0),
         ..configured.clone()
     };
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
```

No test caught it; `scripts/check full` exits 0.

A `to_sequence` of 0 is removed by `stream_options`, with or without a header; Go keeps it.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R44: negative at_least_sequence dropped: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -51,6 +51,9 @@ pub fn stream_options(
 ) -> Result<QueryOptions, RequestRefusal> {
     let options = QueryOptions {
         stream: true,
+        at_least_sequence: configured
+            .at_least_sequence
+            .filter(|at_least| *at_least >= 0),
         ..configured.clone()
     };
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
```

No test caught it; `scripts/check full` exits 0.

A negative `at_least_sequence` is removed by `stream_options`; Go keeps it.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values.

#### R41: upper bound dropped when equal to the cursor: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,5 +76,8 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
+    if options.to_sequence == Some(sequence) {
+        options.to_sequence = None;
+    }
     options
 }
```

No test caught it; `scripts/check full` exits 0.

The upper bound is removed when the cursor is equal to it. The form with `<=` (R08 of the earlier report) is caught; no test resumes after a sequence equal to the configured `to_sequence`.

Test needed: Add the ID `"9"` (the table's `to_sequence`) to the IDs, and the sequence 9 to the resume cases, in `golden/gen/sse_gen_test.go.txt`; or in `resume/tests.rs`, `given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`, resume after `"9"` as well as `"12"`.

#### R43: resume never below a configured since above 12346: class (c)

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -70,7 +70,10 @@ pub fn stream_options(
 /// selectors are kept.
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
-    options.since_sequence = Some(sequence);
+    let floor = options
+        .since_sequence
+        .filter(|since| *since > 12_346 && (0..i64::MAX).contains(&sequence));
+    options.since_sequence = Some(floor.map_or(sequence, |since| since.max(sequence)));
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

No test caught it; `scripts/check full` exits 0.

When the configured `since_sequence` is above 12346, a resume does not go below it. The plain form (R06 of the earlier report) is caught, because the table has a configured 3 with the ID `0`; the configured values in the tests are 0, 1 and 3 only.

Test needed: `table_tests.rs` builds every configuration with one value for each option (`options_for`: since 3, interval 1 minute, time 3600, schema type `quote_received`, latest 2, upper bound 9, at least 7). Add a second set of values to the generator and to `options_for` (since `i64::MAX`, interval zero, a time before 1970, an empty schema type, latest 0, upper bound 0 and a negative one, at least -1) and record `streamOptions` and `resumeAfter` for them. Or, in `resume/tests.rs`, extend `given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream` to run over those values. The value that refuses this one is a configured `since_sequence` far above the cursor.

### Settings

#### S33: heartbeat with whole and fractional seconds refused: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,9 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero()
+            || (self.heartbeat.subsec_nanos() != 0 && self.heartbeat.as_secs() != 0)
+        {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it; `scripts/check full` exits 0.

A heartbeat with both whole seconds and a fraction (1.5 s, 2.5 s) is refused. The heartbeats `validate` is tested with are 0, 1 ns, 1 s, 1 minute and 1 hour.

Test needed: In `settings/tests.rs`, a test that runs `validate` over the list of lengths `given_a_limit_of_any_length_above_zero_then_it_is_kept` uses, with 1.5 s, 15 s and 5 minutes added, as the heartbeat, and asserts each is accepted. Or the same heartbeats in the `config` cases of `golden/gen/main.go`.

#### S34: heartbeat between 1 ns and 1 s refused: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,9 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero()
+            || (self.heartbeat.as_nanos() > 1 && self.heartbeat < Duration::from_secs(1))
+        {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it; `scripts/check full` exits 0.

A heartbeat above 1 ns and below 1 s (500 ms, for example) is refused. The plain forms (`as_millis() == 0`, S50; `as_secs() == 0`, S05 of the earlier report) are caught by the 1 ns heartbeat; this edit leaves 1 ns alone.

Test needed: In `settings/tests.rs`, a test that runs `validate` over the list of lengths `given_a_limit_of_any_length_above_zero_then_it_is_kept` uses, with 1.5 s, 15 s and 5 minutes added, as the heartbeat, and asserts each is accepted. Or the same heartbeats in the `config` cases of `golden/gen/main.go`.

#### S52: heartbeat of 15 s refused: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,7 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero() || self.heartbeat == DEFAULT_WRITE_TIMEOUT {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

No test caught it; `scripts/check full` exits 0.

A heartbeat of exactly 15 s is refused.

Test needed: In `settings/tests.rs`, a test that runs `validate` over the list of lengths `given_a_limit_of_any_length_above_zero_then_it_is_kept` uses, with 1.5 s, 15 s and 5 minutes added, as the heartbeat, and asserts each is accepted. Or the same heartbeats in the `config` cases of `golden/gen/main.go`.

#### S35: max duration equal to the write default is defaulted: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,9 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero()
+            || self.max_connection_duration == DEFAULT_WRITE_TIMEOUT
+        {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

No test caught it; `scripts/check full` exits 0.

A maximum connection duration of exactly 15 s (the default write timeout) is replaced by five minutes.

Test needed: Add `Duration::from_secs(15)` and `Duration::from_mins(5)` (each limit's default and the other's) to `lengths` in `settings/tests.rs`, `given_a_limit_of_any_length_above_zero_then_it_is_kept`. The list has 14 s, 16 s, 4 minutes and 6 minutes and not the two defaults.

#### S36: write timeout equal to the max default is defaulted: class (c)

```diff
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

No test caught it; `scripts/check full` exits 0.

A write timeout of exactly five minutes (the default maximum connection duration) is replaced by 15 s.

Test needed: Add `Duration::from_secs(15)` and `Duration::from_mins(5)` (each limit's default and the other's) to `lengths` in `settings/tests.rs`, `given_a_limit_of_any_length_above_zero_then_it_is_kept`. The list has 14 s, 16 s, 4 minutes and 6 minutes and not the two defaults.

#### S38: heartbeat capped at 2 h by with_defaults: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,9 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        if self.heartbeat > Duration::from_hours(2) {
+            self.heartbeat = Duration::from_hours(2);
+        }
         self
     }
 
```

No test caught it; `scripts/check full` exits 0.

`with_defaults` cuts a heartbeat above two hours to two hours. `with_defaults` is tested with heartbeats of zero and 1 s; the table has 1 hour but reads only what `validate` returns. The form that cuts the heartbeat to the maximum connection duration (S37) is caught.

Test needed: In `table_tests.rs`, `given_each_configuration_when_validated_then_the_result_is_gos`: also assert that `with_defaults` returns the heartbeat and the query options it was given; and in `settings/tests.rs` run `with_defaults` over the list of lengths as the heartbeat, and over query options with `latest_n: Some(0)`.

#### S40: with_defaults drops latest_n of 0: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,9 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        if self.query_options.latest_n == Some(0) {
+            self.query_options.latest_n = None;
+        }
         self
     }
 
```

No test caught it; `scripts/check full` exits 0.

`with_defaults` removes a `latest_n` of 0 from the query options.

Test needed: In `table_tests.rs`, `given_each_configuration_when_validated_then_the_result_is_gos`: also assert that `with_defaults` returns the heartbeat and the query options it was given; and in `settings/tests.rs` run `with_defaults` over the list of lengths as the heartbeat, and over query options with `latest_n: Some(0)`.

#### S53: validate ignores a latest_n of 0: class (c)

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -91,8 +91,11 @@ impl StreamSettings {
         if self.heartbeat.is_zero() {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
-        self.query_options
-            .validate()
-            .map_err(StreamSettingsError::QueryOptions)
+        QueryOptions {
+            latest_n: self.query_options.latest_n.filter(|count| *count != 0),
+            ..self.query_options.clone()
+        }
+        .validate()
+        .map_err(StreamSettingsError::QueryOptions)
     }
 }
```

No test caught it; `scripts/check full` exits 0.

`validate` checks the query options with a `latest_n` of 0 removed, so `from_now` with `latest_n: Some(0)` is accepted; Go refuses it as a conflict of start selectors. The check itself is `QueryOptions::validate` in the crate `gotoes`; this is the settings passing it other options than the ones they hold.

Test needed: In `settings/tests.rs`, `given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned`: a case with `from_now: true, latest_n: Some(0)`.

### Observation values

#### O14: CloseReason padding by hand: fill character and centring ignored: class (c)

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,7 +75,17 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        let text = self.as_str();
+        let text = formatter
+            .precision()
+            .map_or(text, |length| &text[..length.min(text.len())]);
+        match formatter.width() {
+            Some(width) if formatter.align() == Some(fmt::Alignment::Right) => {
+                write!(formatter, "{text:>width$}")
+            }
+            Some(width) => write!(formatter, "{text:<width$}"),
+            None => formatter.write_str(text),
+        }
     }
 }
 
```

No test caught it; `scripts/check full` exits 0.

The `Display` of `CloseReason` pads by hand: a fill character is ignored and centring is treated as left alignment, so `format!("{:*^16}", reason)` differs from the `Display` of `str`, which `MAPPING.md` says it follows.

Test needed: In `observability/tests.rs`, `given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`: `format!("{:*^16}", CloseReason::StreamEnded) == "**stream_ended**"` and `format!("{:->12}", ObservationType::EventSent) == "--event_sent"`.

## Accepted by the tests: bounds beyond every size the tests use (not counted)

Each is a limit above the largest size any test uses, and the tests cover a range of sizes for the value concerned.

### F20: data capped at 1 MiB

```diff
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

No test caught it; `scripts/check full` exits 0. Data above 1 MiB is cut. The tests use data of 0 to 100,000 bytes at eight lengths and more.

### R33: more than 40 chars refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,10 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id
+        .filter(|value| !value.is_empty())
+        .map(|value| if value.len() > 40 { "x" } else { value })
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

No test caught it; `scripts/check full` exits 0. A `Last-Event-ID` longer than 40 characters is refused, where Go accepts any number of leading zeros. The tests accept IDs of 1 to 40 characters.

### R46: very long digit strings saturate

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -58,6 +58,12 @@ pub fn stream_options(
     };
     match last_event_id.parse::<i64>() {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Err(_)
+            if last_event_id.bytes().all(|byte| byte.is_ascii_digit())
+                && last_event_id.len() > 40 =>
+        {
+            Ok(resume_after(options, i64::MAX))
+        }
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

No test caught it; `scripts/check full` exits 0. A string of more than 40 digits that does not fit an `i64` resumes after the largest sequence; Go refuses it. The longest refused digit string in the tests has 38 characters, and refused ones of 19, 20 and 38 are covered.

### S31: heartbeat above 24 h refused

```diff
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

No test caught it; `scripts/check full` exits 0. A heartbeat above 24 hours is refused. The table validates heartbeats of 1 ns, 1 s, 1 minute and 1 hour.

### S32: heartbeat above 1 h refused

```diff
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

No test caught it; `scripts/check full` exits 0. A heartbeat above 1 hour is refused. One hour is the longest heartbeat any test validates.

### S41: reason cut at 200 chars

```diff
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

No test caught it; `scripts/check full` exits 0. The store's reason is cut at 200 characters in the text of the error. The four reasons in the tests have 39 to 139 characters.

### O15: CloseReason width above 64 ignored

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,6 +75,9 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
+        if formatter.width().is_some_and(|width| width > 64) {
+            return formatter.write_str(self.as_str());
+        }
         formatter.pad(self.as_str())
     }
 }
```

No test caught it; `scripts/check full` exits 0. A width above 64 is ignored by the `Display` of `CloseReason`. The tests use widths of 12 and 16 only, which is two examples and a small range; listed here because the fault is a bound, but a test at one large width (for example 200) would move it.

## Passed the tests, refused by `scripts/check full`

### O12: Observation equality ignores the sequence unless an event was sent

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -79,8 +79,16 @@ impl fmt::Display for CloseReason {
     }
 }
 
+impl PartialEq for Observation {
+    fn eq(&self, other: &Self) -> bool {
+        self.kind == other.kind
+            && self.close_reason == other.close_reason
+            && (self.kind != ObservationType::EventSent || self.sequence == other.sequence)
+    }
+}
+
 /// Describes one thing that happened on an accepted connection.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, Eq)]
 pub struct Observation {
     /// What happened.
     pub kind: ObservationType,
```

Refused by: `FAILED: structure (0s)` (`crates/gotoes-server/public-surface.txt does not match the crate's public declarations`)

### N05: resume_after without must_use

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -68,7 +68,6 @@ pub fn stream_options(
 /// Replaces every start selector, and `latest_n`, with `since_sequence` set
 /// to `sequence`. `to_sequence` and the options that are not start
 /// selectors are kept.
-#[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
```

Refused by: the lints stage (`this function could have a #[must_use] attribute`).

## Refused by the tests

Test names are in `gotoes-server`; a name with no module is in `tests/public_api.rs`. "Does not compile" means the tests in `tests/public_api.rs` or the crate did not build against the edit.

### S01: write timeout under a second defaulted

```diff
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

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### S03: write timeout under a millisecond defaulted

```diff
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

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### R01: blank header is no header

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

Caught by:

- `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### S08: write timeout above 48 h defaulted

```diff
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

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### S09: max duration above 2 h defaulted

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,9 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero()
+            || self.max_connection_duration > Duration::from_hours(2)
+        {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### S19: write timeout above max duration defaulted, except 24 h

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -74,7 +74,10 @@ impl StreamSettings {
         if self.max_connection_duration.is_zero() {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
-        if self.write_timeout.is_zero() {
+        if self.write_timeout.is_zero()
+            || (self.write_timeout > self.max_connection_duration
+                && self.write_timeout != Duration::from_hours(24))
+        {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### F07: one trailing CR stripped

```diff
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

Caught by:

- `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F09: byte 0x7f dropped

```diff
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

Caught by:

- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `table_tests::given_each_event_then_its_frame_is_gos`

### R11: NUL header is no header

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,8 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.trim_matches('\0').is_empty())
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### S10: heartbeat far above max duration refused

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,10 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero()
+            || (!self.max_connection_duration.is_zero()
+                && self.heartbeat > self.max_connection_duration.saturating_mul(4_000_000_000))
+        {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S14: heartbeat above a write timeout over 1 s refused

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -88,7 +88,11 @@ impl StreamSettings {
     ///
     /// Returns the first rule the settings break, in the order above.
     pub fn validate(&self) -> Result<(), StreamSettingsError> {
-        if self.heartbeat.is_zero() {
+        if self.heartbeat.is_zero()
+            || (!self.write_timeout.is_zero()
+                && self.heartbeat > self.write_timeout
+                && self.write_timeout > Duration::from_secs(1))
+        {
             return Err(StreamSettingsError::HeartbeatNotPositive);
         }
         self.query_options
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### F06: data capped at 64 bytes

```diff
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

Caught by:

- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `table_tests::given_each_event_then_its_frame_is_gos`

### F08: schema type capped at 32 chars

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {schema_type:.32}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `table_tests::given_each_event_then_its_frame_is_gos`

### R10: more than 19 chars refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,10 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id
+        .filter(|value| !value.is_empty())
+        .map(|value| if value.len() > 19 { "x" } else { value })
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### F21: schema type capped at 65535 chars

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {schema_type:.65535}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`

### F28: leading white space of data stripped

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(data.trim_ascii_start());
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Caught by:

- `table_tests::given_each_event_then_its_frame_is_gos`

### F29: LF removed from non-JSON ASCII data

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -29,7 +29,15 @@ pub fn heartbeat_frame() -> &'static [u8] {
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
     let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    if data.contains(&b'\n')
+        && !data.contains(&b'{')
+        && !data.iter().all(|byte| *byte == b'\n')
+        && data.is_ascii()
+    {
+        frame.extend(data.iter().copied().filter(|byte| *byte != b'\n'));
+    } else {
+        frame.extend_from_slice(data);
+    }
     frame.extend_from_slice(b"\n\n");
     frame
 }
```

Caught by:

- `table_tests::given_each_event_then_its_frame_is_gos`

### F30: the smallest sequence written as one more than it is

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,11 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!(
+        "id: {}\nevent: {schema_type}\ndata: ",
+        sequence.max(-9_223_372_036_854_775_807).max(i64::MIN)
+    )
+    .into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `table_tests::given_each_event_then_its_frame_is_gos`

### R35: header 0 is no header

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,8 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty() && *value != "0")
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R36: header + is no header

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,8 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty() && *value != "+")
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### S30: default write timeout capped at the max duration

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -75,6 +75,9 @@ impl StreamSettings {
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
+            self.write_timeout = DEFAULT_WRITE_TIMEOUT.min(self.max_connection_duration);
+        }
+        if false {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
         self
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

### S37: heartbeat capped at the max duration by with_defaults

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,9 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        if self.heartbeat > self.max_connection_duration {
+            self.heartbeat = self.max_connection_duration;
+        }
         self
     }
 
```

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`

### S39: with_defaults clears stream in the query options

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        self.query_options.stream = false;
         self
     }
 
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### O10: CloseReason Display ignores width

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -75,7 +75,7 @@ impl CloseReason {
 
 impl fmt::Display for CloseReason {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        formatter.write_str(self.as_str())
     }
 }
 
```

Caught by:

- `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`

### O11: ObservationType Display ignores width

```diff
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

Caught by:

- `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`

### F34: negative sequence written as 0

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {}\nevent: {schema_type}\ndata: ", sequence.max(0)).into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `table_tests::given_each_event_then_its_frame_is_gos`

### R48: resume after sequence + 1

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -70,7 +70,7 @@ pub fn stream_options(
 /// selectors are kept.
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
-    options.since_sequence = Some(sequence);
+    options.since_sequence = Some(sequence.saturating_add(1));
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`
- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`
- `given_only_public_items_then_stream_options_are_resolved_and_resumed`

### S50: heartbeat under a millisecond refused

```diff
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

Caught by:

- `settings::tests::given_valid_settings_then_they_are_accepted_with_or_without_defaults`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### S51: with_defaults sets stream

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -77,6 +77,7 @@ impl StreamSettings {
         if self.write_timeout.is_zero() {
             self.write_timeout = DEFAULT_WRITE_TIMEOUT;
         }
+        self.query_options.stream = true;
         self
     }
 
```

Caught by:

- `settings::tests::given_a_limit_of_any_length_above_zero_then_it_is_kept`
- `settings::tests::given_limits_of_zero_then_each_takes_its_default_and_nothing_else_changes`
- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`
- `given_only_public_items_then_settings_are_built_defaulted_and_validated`

### N01: StreamSettings non_exhaustive

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -20,6 +20,7 @@ pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(15);
 /// The settings of a stream handler that do not depend on a store or a
 /// resolver.
 #[derive(Debug, Clone, PartialEq, Eq)]
+#[non_exhaustive]
 pub struct StreamSettings {
     /// The interval between heartbeat frames. One is written each time the
     /// interval passes, whether or not events were sent in it. Must be
```

Does not compile: `error[E0639]: cannot create non-exhaustive struct using struct expression`

### N02: ObservationType::as_str not const

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -22,7 +22,7 @@ pub enum ObservationType {
 impl ObservationType {
     /// The value Go's `ObservationType` constant holds, for metrics and logs.
     #[must_use]
-    pub const fn as_str(self) -> &'static str {
+    pub fn as_str(self) -> &'static str {
         match self {
             Self::ConnectionOpened => "connection_opened",
             Self::ConnectionClosed => "connection_closed",
```

Does not compile: `error[E0015]: cannot call non-const method `ObservationType::as_str` in constants`

### N03: RequestRefusal not an Error

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -27,8 +27,6 @@ impl fmt::Display for RequestRefusal {
     }
 }
 
-impl std::error::Error for RequestRefusal {}
-
 /// The query options for one connection: `configured` with `stream` set,
 /// and with a resume in place of every start selector when the request
 /// carries a `Last-Event-ID` header.
```

Does not compile: `error[E0277]: the trait bound `RequestRefusal: std::error::Error` is not satisfied`

### N04: RequestRefusal not Eq

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -13,7 +13,7 @@ const BAD_REQUEST: u16 = 400;
 
 /// An HTTP status and message to answer a request with, written before any
 /// stream headers.
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, PartialEq)]
 pub struct RequestRefusal {
     /// The HTTP status code.
     pub status: u16,
```

Does not compile: `error[E0277]: the trait bound `RequestRefusal: Eq` is not satisfied`

### R62: digits only: a sign is refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -56,7 +56,12 @@ pub fn stream_options(
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
-    match last_event_id.parse::<i64>() {
+    match last_event_id
+        .parse::<i64>()
+        .ok()
+        .filter(|_| last_event_id.bytes().all(|byte| byte.is_ascii_digit()))
+        .ok_or(())
+    {
         Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
```

Caught by:

- `resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R65: resume keeps from_now

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -71,7 +71,6 @@ pub fn stream_options(
 #[must_use]
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
-    options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
     options.from_latest_schema_type = None;
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`
- `given_only_public_items_then_stream_options_are_resolved_and_resumed`

### R66: resume keeps from_time

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -72,7 +72,6 @@ pub fn stream_options(
 pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
-    options.from_time = None;
     options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
```

Caught by:

- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R67: resume keeps from_interval

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -73,7 +73,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.since_sequence = Some(sequence);
     options.from_now = false;
     options.from_time = None;
-    options.from_interval = None;
     options.from_latest_schema_type = None;
     options.latest_n = None;
     options
```

Caught by:

- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R69: resume keeps from_latest_schema_type

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -74,7 +74,6 @@ pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
     options.from_now = false;
     options.from_time = None;
     options.from_interval = None;
-    options.from_latest_schema_type = None;
     options.latest_n = None;
     options
 }
```

Caught by:

- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `resume::tests::given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `table_tests::given_each_configuration_and_sequence_then_the_resumed_options_are_gos`

### R68: options validated again and refused

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,6 +53,12 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
+    if options.validate().is_err() {
+        return Err(RequestRefusal {
+            status: BAD_REQUEST,
+            message: "invalid Last-Event-ID".to_owned(),
+        });
+    }
     let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(options);
     };
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### R70: resume built from the configured options, stream not set

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -57,7 +57,7 @@ pub fn stream_options(
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
-        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+        Ok(sequence) if sequence >= 0 => Ok(resume_after(configured.clone(), sequence)),
         _ => Err(RequestRefusal {
             status: BAD_REQUEST,
             message: "invalid Last-Event-ID".to_owned(),
```

Caught by:

- `resume::tests::given_a_resume_then_the_options_that_are_not_start_selectors_are_kept`
- `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`
- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`
- `given_only_public_items_then_stream_options_are_resolved_and_resumed`

### R71: header ignored when since_sequence is configured

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,9 @@ pub fn stream_options(
         stream: true,
         ..configured.clone()
     };
-    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(last_event_id) =
+        last_event_id.filter(|value| !value.is_empty() && configured.since_sequence.is_none())
+    else {
         return Ok(options);
     };
     match last_event_id.parse::<i64>() {
```

Caught by:

- `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`
- `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`
- `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`

### S60: defaults only when both limits are zero

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -71,7 +71,8 @@ impl StreamSettings {
     /// The settings with each limit that is zero replaced by its default.
     #[must_use]
     pub fn with_defaults(mut self) -> Self {
-        if self.max_connection_duration.is_zero() {
+        if self.max_connection_duration.is_zero() && self.write_timeout.is_zero() {
+            self.write_timeout = DEFAULT_WRITE_TIMEOUT;
             self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
         }
         if self.write_timeout.is_zero() {
```

Caught by:

- `settings::tests::given_limits_that_are_set_then_each_is_kept_whatever_the_other_is`

### S61: options with stream set are not checked

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
@@ -94,5 +94,12 @@ impl StreamSettings {
         self.query_options
             .validate()
             .map_err(StreamSettingsError::QueryOptions)
+            .or_else(|error| {
+                if self.query_options.stream {
+                    Ok(())
+                } else {
+                    Err(error)
+                }
+            })
     }
 }
```

Caught by:

- `table_tests::given_each_configuration_when_validated_then_the_result_is_gos`

### F60: no space after data:

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata:").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`
- `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`
- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`
- `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`
- `frame::tests::given_empty_data_or_an_empty_schema_type_then_the_field_is_written_with_nothing_after_the_space`
- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `frame::tests::given_two_frames_then_neither_depends_on_the_other`
- `table_tests::given_each_event_then_its_frame_is_gos`
- `given_only_public_items_then_frames_are_built`

### F61: no space after any field name

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("id:{sequence}\nevent:{schema_type}\ndata:").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`
- `frame::tests::given_an_event_then_the_frame_holds_its_sequence_line_and_its_data`
- `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`
- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`
- `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`
- `frame::tests::given_empty_data_or_an_empty_schema_type_then_the_field_is_written_with_nothing_after_the_space`
- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `frame::tests::given_two_frames_then_neither_depends_on_the_other`
- `table_tests::given_each_event_then_its_frame_is_gos`
- `given_only_public_items_then_frames_are_built`

### F62: event line before id line

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -28,7 +28,7 @@ pub fn heartbeat_frame() -> &'static [u8] {
 /// JSON.
 #[must_use]
 pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
-    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
+    let mut frame = format!("event: {schema_type}\nid: {sequence}\ndata: ").into_bytes();
     frame.extend_from_slice(data);
     frame.extend_from_slice(b"\n\n");
     frame
```

Caught by:

- `frame::tests::given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is`
- `frame::tests::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`
- `frame::tests::given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written`
- `frame::tests::given_data_that_ends_with_a_carriage_return_then_it_is_kept`
- `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`
- `frame::tests::given_empty_data_or_an_empty_schema_type_then_the_field_is_written_with_nothing_after_the_space`
- `frame::tests::given_the_largest_and_a_negative_sequence_then_each_is_written_in_decimal`
- `frame::tests::given_two_frames_then_neither_depends_on_the_other`
- `table_tests::given_each_event_then_its_frame_is_gos`
- `given_only_public_items_then_frames_are_built`

### O20: two close reasons share a text

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -64,7 +64,7 @@ impl CloseReason {
         match self {
             Self::RequestCancelled => "request_cancelled",
             Self::MaxDuration => "maximum_duration",
-            Self::WriteTimeout => "write_timeout",
+            Self::WriteTimeout => "write_error",
             Self::WriteError => "write_error",
             Self::StreamEnded => "stream_ended",
             Self::StreamError => "stream_error",
```

Caught by:

- `observability::tests::given_each_close_reason_then_its_text_is_gos_constant`
- `table_tests::given_each_close_reason_then_its_text_is_gos`
- `given_each_variant_then_it_can_be_matched_and_its_text_is_gos`

## Not wrong implementations (not counted)

Five edits written as controls give the same result as the commit for every input and are not in the counts: the sequence written through `i128` (F31), the header parsed as `i128` and narrowed (R34; the lints refuse its form), a leading `+` removed by hand before parsing (R45), `-00` accepted by a second arm that is never reached (R47), and `source()` returning the reason's own source, which it does not have (S42).

`RequestRefusal` and `StreamSettingsError` write their `Display` text with `write_str` and `write!`, so a width is ignored for them, where `ObservationType` and `CloseReason` honour one. `MAPPING.md` states the rule for the two observation types only; no test fixes either behaviour for the two errors. Recorded so that the choice is made on purpose.
