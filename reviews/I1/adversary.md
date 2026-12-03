Commit: 52b805e827af5e7c508e834d889f6c1a26346d73
Verdict: fail

# Test adversary, slice I1, round 1

Base 6fbc6a026766dc5a8c6a51bdcf4f0d18c2e95f9c. Each attempt was applied to
a clean worktree of the commit and judged by `cargo nextest run --workspace
--no-fail-fast` (886 tests, PostgreSQL included). 68 wrong implementations
were tried. 66 were caught. Two passed. One of those makes no observable
difference. The other is a class (a) survivor.

## Survivors

### ser_as_u64: class (a)

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        serializer.serialize_i64(self.0)
+        serializer.serialize_u64(self.0.cast_unsigned())
```

No test failed. Every test of Seq's serde form goes through `serde_json`.
JSON writes a positive `i64` and a `u64` the same way, so those tests
cannot tell the two methods apart. Formats that are not self-describing do
tell them apart. postcard, and bincode 2 with its standard configuration,
write a signed integer as a zigzag varint and an unsigned one as a plain
varint. With this variant, a Seq of 42 encodes as the varint 42, and
`Seq::deserialize`, which reads an `i64`, decodes it as 21. An application
that stores or sends sequences in such a format gets the wrong sequence back
and cannot read what Go's `int64` fields hold. An author can write this
without meaning to: Seq is never negative, and "encode it as unsigned" looks
natural. It changes results for every sequence an application holds.
Class (a).

Test needed: one that pins Seq to the serde data model's `i64`, and not only
to its JSON text. For example, `serde_test::assert_tokens(&seq(7),
&[Token::I64(7)])` (this needs `serde_test` as a dev-dependency). Without a
new dependency, a small test `Serializer` that records which method was
called would do. The test belongs beside
`seq::tests::given_a_sequence_when_encoded_then_it_is_a_json_integer`.

### parsehealth_source_self: no observable difference (not a fault)

The `ParseHealthError` impl was replaced with one that writes `source`
returning `None` explicitly, plus the deprecated `description`. This is the
same behaviour as the default methods. It is listed only to complete the
record. No test is needed.

## Class (c) variants that passed

None.

## Every attempt

Two attempts did not compile and are left out: a `const fn` that used a
closure, and a struct update on the `#[non_exhaustive]` `QueryOptions` from
another crate. Each was rewritten as a compiling attempt
(`health_new_drop_reasons` and `resume_reset_to_seq`).

### 1. seq_accepts_zero

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-if value < 1 {
+if value < 0 {
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 2. seq_refuses_one

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-if value < 1 {
+if value <= 1 {
```

Result: caught by `gotoes event::tests::given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64`.

### 3. seq_err_value_wrong

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-return Err(SeqOutOfRange { value });
+return Err(SeqOutOfRange { value: 0 });
```

Result: caught by `gotoes seq::tests::given_an_integer_below_one_then_it_is_refused_carrying_it`.

### 4. fromstr_trims

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-let value = text.parse::<i64>()
+let value = text.trim().parse::<i64>()
```

Result: caught by `gotoes seq::tests::given_text_that_is_not_a_decimal_integer_of_64_bits_then_it_is_refused_as_such`.

### 5. fromstr_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-let value = text.parse::<i64>().map_err(ParseSeqError::NotAnInteger)?;
+let value = i64::try_from(text.parse::<u64>().map_err(ParseSeqError::NotAnInteger)?).unwrap_or(0);
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 6. fromstr_all_notint

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::try_from(value).map_err(ParseSeqError::OutOfRange)
+Self::try_from(value).map_err(|_| ParseSeqError::NotAnInteger("x".parse::<i64>().unwrap_err()))
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 7. display_no_pad

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-fmt::Display::fmt(&self.0, formatter)
-    }
-}
-
-impl Serialize
+write!(formatter, "{}", self.0)
+    }
+}
+
+impl Serialize
```

Result: caught by `gotoes seq::tests::given_a_sequence_when_displayed_then_it_is_written_as_its_integer_is`.

### 8. deser_no_check

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::try_from(value).map_err(de::Error::custom)
+Ok(Self(value))
```

Result: caught by `gotoes event::tests::given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64`.

### 9. ser_as_string

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_str(&self.0.to_string())
```

Result: caught by `gotoes event::tests::given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept`.

### 10. ser_as_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_u64(self.0.cast_unsigned())
```

Result: **passed** (no test failed).

### 11. parseseq_no_source

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::NotAnInteger(cause) => Some(cause),
+Self::NotAnInteger(_) => None,
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 12. parseseq_outofrange_source

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::OutOfRange(_) => None,
+Self::OutOfRange(refused) => Some(refused),
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 13. seqoor_display

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-"sequence {} is below 1"
+"sequence {} is below 0"
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 14. seq_kind_other_to_invalid

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-impl StoreError for SeqOutOfRange {
-    fn kind(&self) -> StoreErrorKind {
-        StoreErrorKind::Other
+impl StoreError for SeqOutOfRange {
+    fn kind(&self) -> StoreErrorKind {
+        StoreErrorKind::InvalidSeqRef
```

Result: caught by `gotoes error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own`.

### 15. parseseq_kind

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-impl StoreError for ParseSeqError {
-    fn kind(&self) -> StoreErrorKind {
-        StoreErrorKind::Other
+impl StoreError for ParseSeqError {
+    fn kind(&self) -> StoreErrorKind {
+        StoreErrorKind::InvalidSeqRef
```

Result: caught by `gotoes error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own`.

### 16. alt_ignore_to

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(at_least)
```

Result: caught by `gotoes query_options::tests::given_at_least_when_the_target_is_asked_then_it_is_the_lower_of_it_and_to_seq`.

### 17. alt_max

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(self.to_seq.map_or(at_least, |to| to.max(at_least)))
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 18. alt_to_prefers

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(self.to_seq.unwrap_or(at_least))
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 19. resolve_time_no_utc

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Start::Time(time) => time.unix_timestamp_nanos(),
+Start::Time(_) => return self,
```

Result: caught by `gotoes query_options::resolve_tests::given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_then_it_is_converted`.

### 20. resolve_interval_add

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
+query_started_at.unix_timestamp_nanos() + nanoseconds(interval)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_live_query_when_an_interval_is_resolved_then_it_stays_live`.

### 21. resolve_interval_secs

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
+query_started_at.unix_timestamp_nanos() - i128::from(interval.as_secs()) * 1_000_000_000
```

Result: caught by `gotoes query_options::resolve_tests::given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly`.

### 22. utc_at_always_latest

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(out_of_range)
+OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(LATEST)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest`.

### 23. utc_at_epoch

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(out_of_range)
+OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(OffsetDateTime::UNIX_EPOCH)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest`.

### 24. resolve_interval_keep_offset

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        self.start = Start::Time(utc_at(instant));
+        self.start = Start::Time(utc_at(instant).to_offset(query_started_at.offset()));
```

Result: caught by `gotoes query_options::resolve_tests::given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact`.

### 25. delivery_default_live

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        Self::Historical(HistoricalRead::default())
-
+        Self::Live
+
```

Result: caught by `gotoes query_options::go_form_tests::given_no_go_option_then_the_rust_form_is_the_default`.

### 26. with_from_primary_true

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-self.from_primary = from_primary;
+self.from_primary = true;
```

Result: caught by `gotoes query_options::tests::given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other`.

### 27. start_default_now

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-    #[default]
-    Beginning,
-    /// After this sequence (exclusive).
-    AfterSeq(Seq),
+    Beginning,
+    /// After this sequence (exclusive).
+    AfterSeq(Seq),
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-    /// After the store's contiguous reader position when the query begins.
-    Now,
+    #[default]
+    Now,
```

Result: caught by `gotoes query_options::go_form_tests::given_no_go_option_then_the_rust_form_is_the_default`.

### 28. as_str_swap

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-Self::ReplicaBehind => "replica_behind",
+Self::ReplicaBehind => "sequence_not_committed",
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 29. as_str_seqref

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-Self::InvalidSeqRef => "invalid_seq_ref",
+Self::InvalidSeqRef => "invalid_sequence_ref",
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 30. kind_display_nopad

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-formatter.pad(self.as_str())
+formatter.write_str(self.as_str())
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 31. is_wrong_is_stream_closed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_stream_closed(&self) -> bool {
-        self.kind() == StoreErrorKind::StreamClosed
+fn is_stream_closed(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 32. is_wrong_is_store_not_started

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_not_started(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreNotStarted
+fn is_store_not_started(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 33. is_wrong_is_store_closed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_closed(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreClosed
+fn is_store_closed(&self) -> bool {
+        self.kind() == StoreErrorKind::StreamClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 34. is_wrong_is_store_read_only

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_read_only(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreReadOnly
+fn is_store_read_only(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 35. is_wrong_is_primary_unavailable

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_primary_unavailable(&self) -> bool {
-        self.kind() == StoreErrorKind::PrimaryUnavailable
+fn is_primary_unavailable(&self) -> bool {
+        self.kind() == StoreErrorKind::ReplicaBehind
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 36. is_wrong_is_replica_behind

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_replica_behind(&self) -> bool {
-        self.kind() == StoreErrorKind::ReplicaBehind
+fn is_replica_behind(&self) -> bool {
+        self.kind() == StoreErrorKind::SequenceNotCommitted
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 37. is_wrong_is_sequence_not_committed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_sequence_not_committed(&self) -> bool {
-        self.kind() == StoreErrorKind::SequenceNotCommitted
+fn is_sequence_not_committed(&self) -> bool {
+        self.kind() == StoreErrorKind::ReplicaBehind
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 38. is_wrong_is_event_already_exists

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_event_already_exists(&self) -> bool {
-        self.kind() == StoreErrorKind::EventAlreadyExists
+fn is_event_already_exists(&self) -> bool {
+        self.kind() == StoreErrorKind::IdempotencyConflict
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 39. is_wrong_is_idempotency_conflict

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_idempotency_conflict(&self) -> bool {
-        self.kind() == StoreErrorKind::IdempotencyConflict
+fn is_idempotency_conflict(&self) -> bool {
+        self.kind() == StoreErrorKind::EventAlreadyExists
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 40. error_source_held

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-self.held().0.source()
+Some(self.held().0)
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 41. error_kind_other

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-        self.held().1
-
+        StoreErrorKind::Other
+
```

Result: caught by `gotoes error::tests::given_a_reserved_key_then_its_error_is_of_kind_reserved_key`.

### 42. error_display_debug

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fmt::Display::fmt(self.held().0, formatter)
+write!(formatter, "{:?}", self.held().0)
```

Result: caught by `gotoes error::tests::given_a_reserved_key_then_its_error_is_of_kind_reserved_key`.

### 43. seqref_all_invalid

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-        if self.batch_index().is_some() {
+        if true {
```

Result: caught by `gotoes error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other`.

### 44. seqref_all_other

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-            StoreErrorKind::InvalidSeqRef
-        } else
+            StoreErrorKind::Other
+        } else
```

Result: caught by `gotoes error::tests::given_a_refused_reference_then_its_kind_is_invalid_seq_ref`.

### 45. reserved_kind_other

```diff
--- a/crates/gotoes/src/reserved_key.rs
+++ b/crates/gotoes/src/reserved_key.rs
-        StoreErrorKind::ReservedKey
-
+        StoreErrorKind::Other
+
```

Result: caught by `gotoes error::tests::given_a_reserved_key_then_its_error_is_of_kind_reserved_key`.

### 46. health_state_err_condition

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-known.ok_or_else(|| ParseHealthError::UnknownState(name.to_owned()))
+known.ok_or_else(|| ParseHealthError::UnknownCondition(name.to_owned()))
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 47. health_cond_display

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-write!(formatter, "unknown health condition {name:?}")
+write!(formatter, "unknown health state {name:?}")
```

Result: caught by `gotoes generated_tests::given_any_character_of_the_eighth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`.

### 48. health_kind

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-impl StoreError for ParseHealthError {
-    fn kind(&self) -> StoreErrorKind {
-        StoreErrorKind::Other
+impl StoreError for ParseHealthError {
+    fn kind(&self) -> StoreErrorKind {
+        StoreErrorKind::NotSupported
```

Result: caught by `gotoes error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own`.

### 49. resume_below1_now

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-map_or(Start::Beginning, Start::AfterSeq)
+map_or(Start::Now, Start::AfterSeq)
```

Result: caught by `gotoes-server resume::tests::given_resume_after_then_it_sets_the_start_it_is_given_and_keeps_the_rest`.

### 50. resume_reset_to_seq

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-    options.with_start(start)
-
+    QueryOptions { to_seq: None, ..options.with_start(start) }
+
```

Result: caught by `gotoes-server resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`.

### 51. resume_reset_delivery

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-    options.with_start(start)
-
+    options.with_start(start).with_delivery(gotoes::Delivery::default())
+
```

Result: caught by `gotoes-server resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`.

### 52. stream_no_live

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-configured.clone().with_delivery(Delivery::Live);
+configured.clone();
```

Result: caught by `gotoes-server resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`.

### 53. validate_ok

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
-        if self.heartbeat.is_zero() {
-            return Err(StreamSettingsError::HeartbeatNotPositive);
-        }
-
+
```

Result: caught by `gotoes-server settings::tests::given_a_heartbeat_of_zero_when_validated_then_it_is_refused`.

### 54. health_new_drop_reasons

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-            state,
-            reasons,
-            since,
-        }
+            state,
+            reasons: { drop(reasons); Vec::new() },
+            since,
+        }
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-    pub const fn new(
-        state: HealthState,
+    pub fn new(
+        state: HealthState,
```

Result: caught by `gotoes health::tests::given_the_constructors_then_they_hold_the_values_given`.

### 55. reason_new_drop_detail

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-            condition,
-            since,
-            detail,
-        }
+            condition,
+            since,
+            detail: { drop(detail); String::new() },
+        }
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-pub const fn new(condition: HealthCondition
+pub fn new(condition: HealthCondition
```

Result: caught by `gotoes health::tests::given_the_constructors_then_they_hold_the_values_given`.

### 56. resume_reset_to_seq

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-    options.with_start(start)
-
+    let mut o = options.with_start(start);
+    o.to_seq = None;
+    o
+
```

Result: caught by `gotoes-server resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`.

### 57. stream_resume_uses_configured

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+Ok(sequence) if sequence >= 0 => Ok(resume_after(configured.clone(), sequence)),
```

Result: caught by `gotoes-server resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`.

### 58. alt_live_returns_to

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        else {
-            return None;
-        };
+        else {
+            return match self.delivery { Delivery::Live => self.to_seq, _ => None };
+        };
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 59. alt_no_at_least_returns_to

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        else {
-            return None;
-        };
+        else {
+            return match self.delivery { Delivery::Historical(_) => self.to_seq, _ => None };
+        };
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 60. with_at_least_noop

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-self.at_least = Some(at_least);
+let _ = at_least;
```

Result: caught by `gotoes query_options::tests::given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other`.

### 61. seqref_only_draw_other

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-        if self.batch_index().is_some() {
+        if !matches!(self, Self::Draw(_)) {
```

Result: caught by `gotoes error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other`.

### 62. deser_via_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        let value = i64::deserialize(deserializer)?;
-        Self::try_from(value).map_err(de::Error::custom)
+        let value = u64::deserialize(deserializer)?;
+        i64::try_from(value).map_err(de::Error::custom).and_then(|v| Self::try_from(v).map_err(de::Error::custom))
```

Result: caught by `gotoes event::tests::given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64`.

### 63. resolve_time_no_clamp

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            Start::Time(time) => time.unix_timestamp_nanos(),
+            Start::Time(time) => { self.start = Start::Time(time.to_offset(time::UtcOffset::UTC)); return self; }
```

Result: caught by `gotoes query_options::resolve_tests::given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held`.

### 64. resolve_interval_checked_sub

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            Start::Interval(interval) => {
-                query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
-            }
+            Start::Interval(interval) => {
+                self.start = Start::Time(query_started_at.checked_sub(time::Duration::try_from(interval).unwrap_or(time::Duration::MAX)).unwrap_or(EARLIEST).to_offset(time::UtcOffset::UTC));
+                return self;
+            }
```

Result: caught by `gotoes query_options::resolve_tests::given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact`.

### 65. resolve_interval_local_clamp

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            Start::Interval(interval) => {
-                query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
-            }
+            Start::Interval(interval) => {
+                query_started_at.checked_sub(time::Duration::try_from(interval).unwrap_or(time::Duration::MAX)).map_or(EARLIEST.unix_timestamp_nanos(), |t| t.unix_timestamp_nanos())
+            }
```

Result: caught by `gotoes query_options::resolve_tests::given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact`.

### 66. resolve_also_now

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            _ => return self,
+            Start::Now => query_started_at.unix_timestamp_nanos(),
+            _ => return self,
```

Result: caught by `gotoes query_options::tests::given_a_start_that_is_not_by_time_when_resolved_then_the_options_are_unchanged`.

### 67. historical_default_primary

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
-#[non_exhaustive]
-pub struct HistoricalRead
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[non_exhaustive]
+pub struct HistoricalRead
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-impl HistoricalRead {
+impl Default for HistoricalRead { fn default() -> Self { Self { from_primary: true, at_least: None } } }
+impl HistoricalRead {
```

Result: caught by `gotoes query_options::go_form_tests::given_no_go_option_then_the_rust_form_is_the_default`.

### 68. resume_sign_check_gt

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-Ok(sequence) if sequence >= 0 =>
+Ok(sequence) if sequence > 0 =>
```

Result: caught by `gotoes-server resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`.

### 69. parsehealth_source_self

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-impl std::error::Error for ParseHealthError {}
+impl std::error::Error for ParseHealthError { fn source(&self) -> Option<&(dyn std::error::Error + 'static)> { None } fn description(&self) -> &str { "x" } }
```

Result: **passed** (no test failed).

