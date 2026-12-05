Commit: 5100690fcbbbc4517a30c0eb5e041c57cc595d05
Verdict: pass

# Adversary review, slice I3, round 1

Base a2189b5. Each attempt was applied in a scratch worktree, and `cargo nextest run --workspace --no-fail-fast` was run with CARGO_BUILD_JOBS=4. On the unchanged commit, 1032 tests ran and all passed. Of 21 wrong implementations, 20 were caught and 1 passed. The one that passed is class (c). No wrong implementation of class (a) or (b) passed.

Not attempted, because no wrong form exists: a constant `StoreErrorKind::Other` for `StreamRequestError` and `Error` (MAPPING sets every kind to `Other`); a constant `Hash` for `ObservationKind`, `CloseReason` and `NonZeroDuration` (still consistent with `Eq`); and `Observation` (derives only).

## Attempts

### m01_order_swapped

Read the configured historical read before the `Last-Event-ID` header.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -53,7 +53,6 @@ pub fn stream_options(
     configured: &QueryOptions,
     last_event_id: Option<&HeaderValue>,
 ) -> Result<QueryOptions, StreamRequestError> {
-    let start = resume_start(last_event_id)?;
     if let Delivery::Historical(read) = &configured.delivery {
         if read.from_primary {
             return Err(StreamRequestError::FromPrimaryOnLiveQuery);
@@ -62,6 +61,7 @@ pub fn stream_options(
             return Err(StreamRequestError::AtLeastSequenceOnLiveQuery);
         }
     }
+    let start = resume_start(last_event_id)?;
     let options = configured.clone().with_delivery(Delivery::Live);
     Ok(match start {
         Some(start) => options.with_start(start),
```

Caught: `resume::tests::given_a_historical_read_and_an_invalid_last_event_id_then_the_header_is_refused_first`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### m02_checks_swapped

Check `at_least` before `from_primary`, so a read with both gets the wrong refusal.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -55,12 +55,12 @@ pub fn stream_options(
 ) -> Result<QueryOptions, StreamRequestError> {
     let start = resume_start(last_event_id)?;
     if let Delivery::Historical(read) = &configured.delivery {
-        if read.from_primary {
-            return Err(StreamRequestError::FromPrimaryOnLiveQuery);
-        }
         if read.at_least.is_some() {
             return Err(StreamRequestError::AtLeastSequenceOnLiveQuery);
         }
+        if read.from_primary {
+            return Err(StreamRequestError::FromPrimaryOnLiveQuery);
+        }
     }
     let options = configured.clone().with_delivery(Delivery::Live);
     Ok(match start {
```

Caught: `resume::tests::given_a_configured_historical_read_then_the_request_is_refused_with_go_s_store_text`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`.

### m03_no_empty_filter

Do not treat an empty header value as no header.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -72,7 +72,7 @@ pub fn stream_options(
 /// The start a `Last-Event-ID` value names, or `None` when there is no
 /// value.
 fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, StreamRequestError> {
-    let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(value) = last_event_id else {
         return Ok(None);
     };
     let text = value
```

Caught: `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_the_delivery_is_live`, `resume::tests::given_a_configured_historical_read_then_the_request_is_refused_with_go_s_store_text`, the table test.

### m04_zero_le

Read every value below 1 (not only 0) as a resume from the beginning.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -80,7 +80,7 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
         .map_err(|_| StreamRequestError::LastEventIdNotText)?;
     match text.parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
-        Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
+        Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() <= 0 => {
             Ok(Some(Start::Beginning))
         }
         Err(reason) => Err(StreamRequestError::InvalidLastEventId(reason)),
```

Caught: `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400` and five others, including `public_api::given_each_refusal_then_it_can_be_matched_and_is_a_standard_and_store_error`.

### m05_lossy

Check UTF-8 in place of visible ASCII, so a non-ASCII digit reaches `Seq::from_str` and gets `InvalidLastEventId`.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -75,8 +75,7 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
     let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(None);
     };
-    let text = value
-        .to_str()
+    let text = std::str::from_utf8(value.as_bytes())
         .map_err(|_| StreamRequestError::LastEventIdNotText)?;
     match text.parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
```

Caught: `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`.

### m06_trim

Trim whitespace before parsing.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -78,7 +78,7 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
     let text = value
         .to_str()
         .map_err(|_| StreamRequestError::LastEventIdNotText)?;
-    match text.parse::<Seq>() {
+    match text.trim().parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
         Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
             Ok(Some(Start::Beginning))
```

Caught: `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, the table test.

### m07_zero_after

Read `0` as no header, which keeps the configured start, in place of `Start::Beginning`.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -81,7 +81,7 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
     match text.parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
         Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
-            Ok(Some(Start::Beginning))
+            Ok(None)
         }
         Err(reason) => Err(StreamRequestError::InvalidLastEventId(reason)),
     }
```

Caught: `resume::tests::given_a_resume_then_it_sets_the_start_it_is_given_and_keeps_the_rest`, the table test.

### m08_wait_default_uncapped

Do not lower the default wait to a cap below it.

```diff
--- a/crates/gotoes-protocol/src/limits.rs
+++ b/crates/gotoes-protocol/src/limits.rs
@@ -38,5 +38,5 @@ pub const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
 /// 
 #[must_use]
 pub fn wait_timeout(requested: Option<Duration>, cap: Duration) -> Duration {
-    requested.unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap)
+    requested.map_or(DEFAULT_WAIT_TIMEOUT, |r| r.min(cap))
 }
```

Caught: `gotoes-protocol limits::tests::given_a_cap_below_the_default_then_the_default_is_lowered_to_it`.

### m09_wait_zero_default

Read a requested wait of zero as the default.

```diff
--- a/crates/gotoes-protocol/src/limits.rs
+++ b/crates/gotoes-protocol/src/limits.rs
@@ -38,5 +38,5 @@ pub const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
 /// 
 #[must_use]
 pub fn wait_timeout(requested: Option<Duration>, cap: Duration) -> Duration {
-    requested.unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap)
+    requested.filter(|r| !r.is_zero()).unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap)
 }
```

Caught: `gotoes-protocol limits::tests::given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped` and `..._cap_below_the_default_...`.

### m10_wait_millis

Truncate the wait to whole milliseconds.

```diff
--- a/crates/gotoes-protocol/src/limits.rs
+++ b/crates/gotoes-protocol/src/limits.rs
@@ -38,5 +38,5 @@ pub const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
 /// 
 #[must_use]
 pub fn wait_timeout(requested: Option<Duration>, cap: Duration) -> Duration {
-    requested.unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap)
+    Duration::from_millis(requested.unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap).as_millis() as u64)
 }
```

Caught: the same two `gotoes-protocol` limits tests.

### m11_status_nottext_500

Answer `LastEventIdNotText` with 500.

```diff
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -60,8 +60,8 @@ impl StreamRequestError {
     #[must_use]
     pub const fn status(&self) -> StatusCode {
         match self {
-            Self::InvalidLastEventId(_) | Self::LastEventIdNotText => StatusCode::BAD_REQUEST,
-            Self::FromPrimaryOnLiveQuery | Self::AtLeastSequenceOnLiveQuery => {
+            Self::InvalidLastEventId(_) => StatusCode::BAD_REQUEST,
+            Self::LastEventIdNotText | Self::FromPrimaryOnLiveQuery | Self::AtLeastSequenceOnLiveQuery => {
                 StatusCode::INTERNAL_SERVER_ERROR
             }
         }
```

Caught: `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`, `public_api::given_each_refusal_then_it_can_be_matched_and_is_a_standard_and_store_error`.

### m12_display_pad

`StreamRequestError`'s Display pads to a width.

```diff
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -70,7 +70,7 @@ impl StreamRequestError {
 
 impl fmt::Display for StreamRequestError {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.write_str(match self {
+        formatter.pad(match self {
             Self::InvalidLastEventId(_) | Self::LastEventIdNotText => "invalid Last-Event-ID",
             Self::FromPrimaryOnLiveQuery => FROM_PRIMARY_ON_LIVE_QUERY,
             Self::AtLeastSequenceOnLiveQuery => AT_LEAST_SEQUENCE_ON_LIVE_QUERY,
```

Caught: `request_error::tests::given_a_width_then_the_text_is_written_as_it_is`.

### m13_kind_ndef

`Error`'s StoreError kind is a fixed wrong kind for `StreamRequest`, not the variant's kind.

```diff
--- a/crates/gotoes-server/src/error.rs
+++ b/crates/gotoes-server/src/error.rs
@@ -62,7 +62,7 @@ impl std::error::Error for Error {
 impl StoreError for Error {
     fn kind(&self) -> StoreErrorKind {
         match self {
-            Self::StreamRequest(refusal) => refusal.kind(),
+            Self::StreamRequest(_) => StoreErrorKind::StreamClosed,
             Self::ZeroDuration(_) => StoreErrorKind::Other,
         }
     }
```

Caught: `error::tests::given_each_variant_then_its_text_says_what_failed_and_its_source_says_why`.

### m14_obs_display_writestr

`ObservationKind`'s Display ignores width and precision.

```diff
--- a/crates/gotoes-server/src/observability.rs
+++ b/crates/gotoes-server/src/observability.rs
@@ -37,7 +37,7 @@ impl ObservationKind {
 
 impl fmt::Display for ObservationKind {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.pad(self.as_str())
+        formatter.write_str(self.as_str())
     }
 }
```

Caught: `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it`.

### m15_nottext_source

`LastEventIdNotText` reports a source; MAPPING says `None`.

```diff
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -82,8 +82,8 @@ impl std::error::Error for StreamRequestError {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
             Self::InvalidLastEventId(reason) => Some(reason),
-            Self::LastEventIdNotText
-            | Self::FromPrimaryOnLiveQuery
+            Self::LastEventIdNotText => Some(&crate::ZeroDurationError),
+            Self::FromPrimaryOnLiveQuery
             | Self::AtLeastSequenceOnLiveQuery => None,
         }
     }
```

**Passed.** Class (c), see below.

### m16_nzd_ord_rev

Drop `PartialOrd, Ord` from `NonZeroDuration`.

```diff
--- a/crates/gotoes-server/src/non_zero_duration.rs
+++ b/crates/gotoes-server/src/non_zero_duration.rs
@@ -32,7 +32,7 @@ mod tests;
 /// assert_eq!(chosen.get(), Duration::from_secs(15));
 /// # Ok::<(), gotoes_server::ZeroDurationError>(())
 /// 
-#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
 pub struct NonZeroDuration(Duration);
 
 impl NonZeroDuration {
```

Caught at compile time by `non_zero_duration::tests::given_two_lengths_then_they_compare_and_hash_as_the_durations_do`.

### m17_millis_zero

`NonZeroDuration::new` refuses any length under 1 ms (a zero check on milliseconds).

```diff
--- a/crates/gotoes-server/src/non_zero_duration.rs
+++ b/crates/gotoes-server/src/non_zero_duration.rs
@@ -39,7 +39,7 @@ impl NonZeroDuration {
     /// `duration`, or `None` when it is zero.
     #[must_use]
     pub const fn new(duration: Duration) -> Option<Self> {
-        if duration.is_zero() {
+        if duration.as_millis() == 0 {
             None
         } else {
             Some(Self(duration))
```

Caught: `non_zero_duration::tests::given_any_length_above_zero_then_it_is_held_unchanged`, `..._compare_and_hash_...`, the settings and limits setter tests, `table_tests::given_each_configuration_then_go_accepts_exactly_those_that_can_be_built`.

### m18_nottext_as_absent

Treat a header that is not text as no header.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -75,9 +75,9 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
     let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(None);
     };
-    let text = value
-        .to_str()
-        .map_err(|_| StreamRequestError::LastEventIdNotText)?;
+    let Ok(text) = value.to_str() else {
+        return Ok(None);
+    };
     match text.parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
         Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
```

Caught: `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`, `public_api::given_each_refusal_then_it_can_be_matched_and_is_a_standard_and_store_error`.

### m19_error_source_inner

`Error::source` returns the variant's source, skipping a level of the chain.

```diff
--- a/crates/gotoes-server/src/error.rs
+++ b/crates/gotoes-server/src/error.rs
@@ -53,7 +53,7 @@ impl fmt::Display for Error {
 impl std::error::Error for Error {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
-            Self::StreamRequest(refusal) => Some(refusal),
+            Self::StreamRequest(refusal) => std::error::Error::source(refusal),
             Self::ZeroDuration(refusal) => Some(refusal),
         }
     }
```

Caught: `error::tests::given_each_variant_then_its_text_says_what_failed_and_its_source_says_why`.

### m20_live_only_on_resume

Make the query live only when the header names a start; with no header, return the configured options unchanged.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -65,7 +65,7 @@ pub fn stream_options(
     let options = configured.clone().with_delivery(Delivery::Live);
     Ok(match start {
         Some(start) => options.with_start(start),
-        None => options,
+        None => configured.clone(),
     })
 }
```

Caught: `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_the_delivery_is_live`, `resume::tests::given_an_initial_rewind_...`, the table test, `public_api::given_only_public_items_then_stream_options_are_resolved_and_resumed`.

### m21_frame_lossy

`event_frame` writes the data as lossy UTF-8.

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
@@ -44,7 +44,7 @@ pub const HEARTBEAT_FRAME: &[u8] = b": heartbeat\n\n";
 #[must_use]
 pub fn event_frame(seq: Seq, schema_type: &str, data: &[u8]) -> Bytes {
     let mut frame = format!("id: {seq}\nevent: {schema_type}\ndata: ").into_bytes();
-    frame.extend_from_slice(data);
+    frame.extend_from_slice(String::from_utf8_lossy(data).as_bytes());
     frame.extend_from_slice(b"\n\n");
     Bytes::from(frame)
 }
```

Caught: `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged`, `frame::tests::given_data_of_every_byte_value_...`, `table_tests::given_each_event_then_its_frame_is_gos`.

## Class (c) variants that passed

- **m15_nottext_source**, `crates/gotoes-server/src/request_error.rs`: `source()` returns a value for `StreamRequestError::LastEventIdNotText`. MAPPING (Area S, the `StreamRequestError` row) says `source()` is `None` for every variant except `InvalidLastEventId`. The variant has no field, so a source has to be invented (here a `ZeroDurationError` static). That takes intent, so it is class (c). The tests check `source()` for `InvalidLastEventId`, `FromPrimaryOnLiveQuery` and `AtLeastSequenceOnLiveQuery`, but not for `LastEventIdNotText`. The test that would refuse it: add a `LastEventIdNotText` row (400, `invalid Last-Event-ID`, no source) to the cases of `request_error::tests::given_each_refusal_then_its_status_text_and_source_are_as_go_answers`, or assert `refusal.source().is_none()` in `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`.
