Commit: 5f16a450f8567184e72685ecc23bb114f67added
Verdict: pass

# Test adversary, slice T12, round 1

Scope: what the slice changed, from `git diff origin/main...5f16a45`:
`gotoes::StoreErrorKind::WaitTimeout` and its name;
`gotoes_protocol::ErrorKind::store_error_kind` pairing `wait_timeout`;
gotoes-server's `wire_kind` (`src/routes/error_body.rs`) and the wait route
(`src/routes/read.rs`, decision 55); the crate-private `resume_start`
(`src/resume.rs`) and `StreamRequestError` (`src/request_error.rs`); and
the client's refusal kind.

Method: worktree at 5f16a45. Baseline: `cargo nextest run --workspace`
ran 2179 tests and all passed. Each variant was applied on its own and
the packages it affects were run with `cargo nextest run -p ... --no-fail-fast`
under `timeout 590`, with `CARGO_BUILD_JOBS=4`. The worktree was reset
after each run.

## Attempts

Every attempt below was refused by at least one test. No variant
survived.

### 1. `StoreErrorKind::WaitTimeout` misspelt name

```diff
diff --git a/crates/gotoes/src/error/store_error.rs b/crates/gotoes/src/error/store_error.rs
--- a/crates/gotoes/src/error/store_error.rs
+++ b/crates/gotoes/src/error/store_error.rs
@@ -82,7 +82,7 @@ impl StoreErrorKind {
             Self::EventEvicted => "event_evicted",
             Self::ReservedKey => "reserved_key",
             Self::InvalidSeqRef => "invalid_seq_ref",
-            Self::WaitTimeout => "wait_timeout",
+            Self::WaitTimeout => "wait_time_out",
             Self::Other => "other",
         }
     }
```

Refused by:
- `gotoes` `error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`

### 2. `ErrorKind::WaitTimeout` left unpaired (`store_error_kind` gives `Other`, so the client's refusal kind stays `Other`)

```diff
diff --git a/crates/gotoes-protocol/src/error_body/kind.rs b/crates/gotoes-protocol/src/error_body/kind.rs
--- a/crates/gotoes-protocol/src/error_body/kind.rs
+++ b/crates/gotoes-protocol/src/error_body/kind.rs
@@ -163,7 +163,6 @@ impl ErrorKind {
             Self::StoreClosed => Kind::StoreClosed,
             Self::ReservedKey => Kind::ReservedKey,
             Self::InvalidSeqRef { .. } => Kind::InvalidSeqRef,
-            Self::WaitTimeout => Kind::WaitTimeout,
             _ => Kind::Other,
         }
     }
```

Refused by:
- `gotoes-client::client` `errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for`
- `gotoes-client::client` `read::given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error`
- `gotoes-protocol` `error_body::tests::given_each_kind_then_its_store_kind_is_the_go_error_section_10_names`

### 3. `wire_kind` lacks the `WaitTimeout` arm (store's deadline answered 500 `internal`)

```diff
diff --git a/crates/gotoes-server/src/routes/error_body.rs b/crates/gotoes-server/src/routes/error_body.rs
--- a/crates/gotoes-server/src/routes/error_body.rs
+++ b/crates/gotoes-server/src/routes/error_body.rs
@@ -61,7 +61,6 @@ fn wire_kind<E: StoreError>(error: &E, request: Request) -> Option<ErrorKind> {
         StoreErrorKind::PrimaryUnavailable => ErrorKind::PrimaryUnavailable,
         StoreErrorKind::StoreNotStarted => ErrorKind::StoreNotStarted,
         StoreErrorKind::StoreClosed => ErrorKind::StoreClosed,
-        StoreErrorKind::WaitTimeout => ErrorKind::WaitTimeout,
         _ => return None,
     })
 }
```

Refused by:
- `gotoes-server` `routes::error_body_tests::given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it`
- `gotoes-server` `routes::wait_tests::given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`

### 4. `wire_kind` maps `WaitTimeout` only off the batch route

```diff
diff --git a/crates/gotoes-server/src/routes/error_body.rs b/crates/gotoes-server/src/routes/error_body.rs
--- a/crates/gotoes-server/src/routes/error_body.rs
+++ b/crates/gotoes-server/src/routes/error_body.rs
@@ -61,7 +61,7 @@ fn wire_kind<E: StoreError>(error: &E, request: Request) -> Option<ErrorKind> {
         StoreErrorKind::PrimaryUnavailable => ErrorKind::PrimaryUnavailable,
         StoreErrorKind::StoreNotStarted => ErrorKind::StoreNotStarted,
         StoreErrorKind::StoreClosed => ErrorKind::StoreClosed,
-        StoreErrorKind::WaitTimeout => ErrorKind::WaitTimeout,
+        StoreErrorKind::WaitTimeout if !batch => ErrorKind::WaitTimeout,
         _ => return None,
     })
 }
```

Refused by:
- `gotoes-server` `routes::error_body_tests::given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it`

### 5. Wait route treats the store's `WaitTimeout` as its own limit (the route's text in place of the store's)

```diff
diff --git a/crates/gotoes-server/src/routes/read.rs b/crates/gotoes-server/src/routes/read.rs
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
@@ -92,7 +92,7 @@ pub(crate) async fn wait<S: EventStore>(
         let waited = tokio::time::timeout(limit, shared.store.wait_for_sequence(seq)).await;
         match waited {
             Ok(Ok(())) => Ok(()),
-            Ok(Err(error)) if started.elapsed() < limit => {
+            Ok(Err(error)) if started.elapsed() < limit && gotoes::StoreError::kind(&error) != gotoes::StoreErrorKind::WaitTimeout => {
                 Err(store_error_body(&error, Request::Single))
             }
             Ok(Err(_)) | Err(_) => Err(ErrorBody::new(
```

Refused by:
- `gotoes-server` `routes::wait_tests::given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`

### 6. Wait route compares the store's error time with `<=` in place of `<` (store error at exactly the limit keeps its own body)

```diff
diff --git a/crates/gotoes-server/src/routes/read.rs b/crates/gotoes-server/src/routes/read.rs
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
@@ -92,7 +92,7 @@ pub(crate) async fn wait<S: EventStore>(
         let waited = tokio::time::timeout(limit, shared.store.wait_for_sequence(seq)).await;
         match waited {
             Ok(Ok(())) => Ok(()),
-            Ok(Err(error)) if started.elapsed() < limit => {
+            Ok(Err(error)) if started.elapsed() <= limit => {
                 Err(store_error_body(&error, Request::Single))
             }
             Ok(Err(_)) | Err(_) => Err(ErrorBody::new(
```

Refused by:
- `gotoes-server` `routes::wait_tests::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`
- `gotoes-server` `routes::wait_tests::given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits`
- `gotoes-server` `routes::wait_tests::given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`

### 7. `resume_start` reads an empty `Last-Event-ID` as a value, not as no header

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -25,7 +25,7 @@ mod tests;
 pub(crate) fn resume_start(
     last_event_id: Option<&HeaderValue>,
 ) -> Result<Option<Start>, StreamRequestError> {
-    let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
+    let Some(value) = last_event_id else {
         return Ok(None);
     };
     let text = value
```

Refused by:
- `gotoes-server` `resume::tests::given_no_header_or_an_empty_one_then_there_is_no_resume`
- `gotoes-server` `routes::stream::request_tests::given_an_empty_or_zero_last_event_id_then_it_is_no_resume_or_a_resume_from_the_first_event`
- `gotoes-server` `table_tests::given_each_last_event_id_then_it_is_read_as_go_reads_it`

### 8. `resume_start` reads any value below 1, not only 0, as the beginning

```diff
diff --git a/crates/gotoes-server/src/resume.rs b/crates/gotoes-server/src/resume.rs
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -33,7 +33,7 @@ pub(crate) fn resume_start(
         .map_err(|_| StreamRequestError::LastEventIdNotText)?;
     match text.parse::<Seq>() {
         Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
-        Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
+        Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() <= 0 => {
             Ok(Some(Start::Beginning))
         }
         Err(reason) => Err(StreamRequestError::InvalidLastEventId(reason)),
```

Refused by:
- `gotoes-server` `resume::tests::given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text`
- `gotoes-server` `resume::tests::given_an_invalid_last_event_id_then_the_reason_is_seq_s_and_is_the_source`
- `gotoes-server` `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`
- `gotoes-server` `routes::stream::request_tests::given_an_invalid_last_event_id_then_it_is_refused_before_any_query`
- `gotoes-server` `table_tests::given_each_last_event_id_then_it_is_read_as_go_reads_it`

### 9. `StreamRequestError::InvalidLastEventId` drops its source

```diff
diff --git a/crates/gotoes-server/src/request_error.rs b/crates/gotoes-server/src/request_error.rs
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -33,7 +33,7 @@ impl fmt::Display for StreamRequestError {
 impl std::error::Error for StreamRequestError {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
-            Self::InvalidLastEventId(reason) => Some(reason),
+            Self::InvalidLastEventId(_) => None,
             Self::LastEventIdNotText => None,
         }
     }
```

Refused by:
- `gotoes-server` `request_error::tests::given_an_invalid_last_event_id_then_its_source_is_the_reason_it_carries`
- `gotoes-server` `request_error::tests::given_each_refusal_then_its_text_and_source_are_as_go_answers`
- `gotoes-server` `resume::tests::given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source`
- `gotoes-server` `resume::tests::given_an_invalid_last_event_id_then_the_reason_is_seq_s_and_is_the_source`

### 10. `StreamRequestError::LastEventIdNotText` given its own text, not Go's `invalid Last-Event-ID`

```diff
diff --git a/crates/gotoes-server/src/request_error.rs b/crates/gotoes-server/src/request_error.rs
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -26,7 +26,7 @@ pub(crate) enum StreamRequestError {
 impl fmt::Display for StreamRequestError {
     /// Go's text for both, `invalid Last-Event-ID` (`sse/query_options.go`).
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
-        formatter.write_str("invalid Last-Event-ID")
+        match self { Self::LastEventIdNotText => formatter.write_str("Last-Event-ID is not text"), Self::InvalidLastEventId(_) => formatter.write_str("invalid Last-Event-ID") }
     }
 }
 
```

Refused by:
- `gotoes-server` `request_error::tests::given_each_refusal_then_its_text_and_source_are_as_go_answers`
- `gotoes-server` `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`
- `gotoes-server` `routes::stream::request_tests::given_an_invalid_last_event_id_then_it_is_refused_before_any_query`
- `gotoes-server` `table_tests::given_each_last_event_id_then_it_is_read_as_go_reads_it`

The client's refusal kind (`Refusal::kind`, `src/refusal.rs`) is
`self.body.kind.store_error_kind()`, so attempt 2 also tests it: the
client tests failed. A hard-coded `Other` there fails
`errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for`
(`wait_timeout` maps to `StoreErrorKind::WaitTimeout`).

## Surviving variants

None of class (a) or (b).

## Class (c) variants that passed

None were written or found.
