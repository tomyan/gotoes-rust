Commit: 34f288f5e59cd0ae4de9cc7ad719d2d3324f2ef9
Verdict: capped

This restates round 2 on 647199ca367dad0082311678c8fa5e8d410510ff. Outside reviews/, that commit changes only TIDY.md: it adds item 8 of "2026-12-03, slice I1", which records survivors S1 to S3 below. Code and tests are the same as at 8a9e75f59dde84033df98a88e8c606e7b50e2dce, which round 2 tested (`git diff 8a9e75f 647199c -- . ':!reviews'`), so no attempt was run again.

Restated again on 34f288f5e59cd0ae4de9cc7ad719d2d3324f2ef9. I checked that outside reviews/ that commit adds only handover/I1.md (`git diff 647199c 34f288f -- . ':!reviews'`), so code and tests are still those of 8a9e75f. I also checked that the note's adversary entry is correct: round 1 failed on one class (a) survivor, the encoding through `serialize_u64`, which the test serializer now refuses; round 2 is capped with three class (a) survivors in `Seq`'s decoding (`deserialize_u64`, `deserialize_any`, `i128::deserialize`), recorded in TIDY.md "2026-12-03, slice I1" item 8 with the `deserialize_i64`-only test `Deserializer` that would refuse them. No attempt was run again.

# Test adversary, slice I1, round 2 of 2

Base 6fbc6a026766dc5a8c6a51bdcf4f0d18c2e95f9c. Round 2 reviews
8a9e75f59dde84033df98a88e8c606e7b50e2dce. Each attempt was applied to a
clean worktree of that commit and judged by `cargo nextest run --workspace
--no-fail-fast` (PostgreSQL included). 72 wrong implementations were tried
and 69 were caught. Three passed. All three are class (a) and are on the
decoding side of `Seq`'s serde form. They mirror, on the decoding side, the
round-1 survivor that round 2 now catches.

## Round 1, summarised

Round 1 reviewed 52b805e827af5e7c508e834d889f6c1a26346d73 and found
`Verdict: fail`. It tried 68 wrong implementations and 66 were caught. The
one class (a) survivor encoded `Seq` with `serialize_u64` in place of
`serialize_i64`. JSON cannot tell the two apart; postcard and bincode 2
(zigzag for signed integers) can. The second attempt that passed was an
explicit `ParseHealthError::source` returning `None`, which changes nothing
that can be observed.

Since round 1, `crates/gotoes/src/seq/data_model_tests.rs` adds a test
serializer that accepts only `serialize_i64`. Round 2 checked it. It catches
the round-1 survivor (attempt 1 below), and also `serialize_newtype_struct`
and `serialize_i128`. Every other round-1 attempt was run again against
8a9e75f and is still caught. The other changes in `git diff 52b805e
8a9e75f` are documentation, the move of one Go-reference comment, and the
event golden replay. That replay now compares the two refused cases with
`seq` written as 1; it does not change library code.

## Survivors

The new test pins only the encoding to the data model's `i64`. Nothing pins
the decoding. `Deserialize for Seq` calls `i64::deserialize`, which gives
the deserializer the `i64` hint. `serde_json` treats every integer hint the
same way and passes the number to the visitor's `visit_i64` or `visit_u64`.
A decoder that gives a different hint therefore passes every JSON test.
Formats that are not self-describing decode by the hint: postcard, and
bincode 1 and 2.

### S1. deser_visitor_deserialize_u64: class (a)

This is attempt 4 below: a `Visitor` with `visit_i64` and `visit_u64`,
driven by `deserializer.deserialize_u64(SeqVisitor)`. JSON still refuses 0
and -1 with "is below 1", because `serde_json` sends a negative number to
`visit_i64`. postcard reads a plain varint where `Seq::serialize` wrote a
zigzag one, so a Seq of 42 round-trips as 84. An author can choose the
`u64` hint without meaning to, since a sequence is never negative; this is
the same reasoning as the round-1 survivor. It changes every value an
application decodes in those formats.

### S2. deser_visitor_deserialize_any: class (a)

This is attempt 5: the same visitor, driven by
`deserializer.deserialize_any`. This is the usual pattern for a visitor.
postcard and bincode do not support `deserialize_any` and refuse every
`Seq`, so an application that decodes events or sequences in those formats
cannot decode one.

### S3. deser_i128: class (a)

This is attempt 6: `i128::deserialize`, then `i64::try_from`, then
`Seq::try_from`. Bincode 1's default fixed-width encoding wrote 8 bytes and
this variant reads 16, which gives a wrong value or an end-of-input error.
Formats without `i128` refuse it. An author can write this when trying to
give one range error for both ends, and it changes every value in those
formats.

### Test that refuses all three

A decoding counterpart to the round-2 serializer test, in
`crates/gotoes/src/seq/data_model_tests.rs`: a test `Deserializer` that
answers only `deserialize_i64`, by calling `visit_i64`. Every other hint,
`deserialize_any` included, is refused through
`serde::forward_to_deserialize_any!` into a refusing `deserialize_any`. The
test asserts that `Seq::deserialize` of 1, 42 and `i64::MAX` gives those
sequences, and could also assert that 0 is refused with "is below 1". I
wrote this probe in the scratch worktree. It passes on 8a9e75f and fails on
each of S1, S2 and S3. The probe:

```rust
struct I64Source(i64);
impl<'de> serde::Deserializer<'de> for I64Source {
    type Error = OnlyI64Hint; // a serde::de::Error like NotAnI64
    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, OnlyI64Hint> {
        Err(OnlyI64Hint("not the i64 hint".to_owned()))
    }
    fn deserialize_i64<V: serde::de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, OnlyI64Hint> {
        visitor.visit_i64(self.0)
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}
```

## Class (c) variants that passed

None.

## Every attempt, round 2

Attempts 1 to 6 are new or check the round-2 test. Attempts 7 to 72 repeat
round 1's compiling attempts against 8a9e75f. The round-1 attempt that
changed nothing observable is not repeated.

### 1. ser_as_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_u64(self.0.cast_unsigned())
```

Result: caught by `gotoes seq::data_model_tests::given_a_sequence_when_encoded_then_it_is_an_i64_of_the_data_model`.

### 2. ser_newtype

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_newtype_struct("Seq", &self.0)
```

Result: caught by `gotoes seq::data_model_tests::given_a_sequence_when_encoded_then_it_is_an_i64_of_the_data_model`.

### 3. ser_i128

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_i128(i128::from(self.0))
```

Result: caught by `gotoes seq::data_model_tests::given_a_sequence_when_encoded_then_it_is_an_i64_of_the_data_model`.

### 4. deser_visitor_deserialize_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        let value = i64::deserialize(deserializer)?;
-        Self::try_from(value).map_err(de::Error::custom)
+        deserializer.deserialize_u64(SeqVisitor)
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-/// An integer that is not a sequence: it is below 1.
+struct SeqVisitor;
+impl de::Visitor<'_> for SeqVisitor {
+    type Value = Seq;
+    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("a sequence") }
+    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Seq, E> { Seq::try_from(v).map_err(E::custom) }
+    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Seq, E> { i64::try_from(v).map_err(E::custom).and_then(|v| self.visit_i64(v)) }
+}
+/// An integer that is not a sequence: it is below 1.
```

Result: **passed** (no test failed). See "Survivors".

### 5. deser_visitor_deserialize_any

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        let value = i64::deserialize(deserializer)?;
-        Self::try_from(value).map_err(de::Error::custom)
+        deserializer.deserialize_any(SeqVisitor)
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-/// An integer that is not a sequence: it is below 1.
+struct SeqVisitor;
+impl de::Visitor<'_> for SeqVisitor {
+    type Value = Seq;
+    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("a sequence") }
+    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Seq, E> { Seq::try_from(v).map_err(E::custom) }
+    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Seq, E> { i64::try_from(v).map_err(E::custom).and_then(|v| self.visit_i64(v)) }
+}
+/// An integer that is not a sequence: it is below 1.
```

Result: **passed** (no test failed). See "Survivors".

### 6. deser_i128

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        let value = i64::deserialize(deserializer)?;
-        Self::try_from(value).map_err(de::Error::custom)
+        let value = i128::deserialize(deserializer)?;
+        i64::try_from(value).map_err(de::Error::custom).and_then(|v| Self::try_from(v).map_err(de::Error::custom))
```

Result: **passed** (no test failed). See "Survivors".

### 7. seq_accepts_zero

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-if value < 1 {
+if value < 0 {
```

Result: caught by `gotoes error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own`.

### 8. seq_refuses_one

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-if value < 1 {
+if value <= 1 {
```

Result: caught by `gotoes event::tests::given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept`.

### 9. seq_err_value_wrong

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-return Err(SeqOutOfRange { value });
+return Err(SeqOutOfRange { value: 0 });
```

Result: caught by `gotoes seq::tests::given_an_integer_below_one_then_it_is_refused_carrying_it`.

### 10. fromstr_trims

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-let value = text.parse::<i64>()
+let value = text.trim().parse::<i64>()
```

Result: caught by `gotoes seq::tests::given_text_that_is_not_a_decimal_integer_of_64_bits_then_it_is_refused_as_such`.

### 11. fromstr_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-let value = text.parse::<i64>().map_err(ParseSeqError::NotAnInteger)?;
+let value = i64::try_from(text.parse::<u64>().map_err(ParseSeqError::NotAnInteger)?).unwrap_or(0);
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 12. fromstr_all_notint

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::try_from(value).map_err(ParseSeqError::OutOfRange)
+Self::try_from(value).map_err(|_| ParseSeqError::NotAnInteger("x".parse::<i64>().unwrap_err()))
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 13. display_no_pad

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

### 14. deser_no_check

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::try_from(value).map_err(de::Error::custom)
+Ok(Self(value))
```

Result: caught by `gotoes event::tests::given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64`.

### 15. ser_as_string

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-serializer.serialize_i64(self.0)
+serializer.serialize_str(&self.0.to_string())
```

Result: caught by `gotoes event::tests::given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept`.

### 16. parseseq_no_source

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::NotAnInteger(cause) => Some(cause),
+Self::NotAnInteger(_) => None,
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 17. parseseq_outofrange_source

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-Self::OutOfRange(_) => None,
+Self::OutOfRange(refused) => Some(refused),
```

Result: caught by `gotoes seq::tests::given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range`.

### 18. seqoor_display

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-"sequence {} is below 1"
+"sequence {} is below 0"
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 19. seq_kind_other_to_invalid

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

Result: caught by `gotoes error::tests::given_errors_of_this_crate_then_each_is_a_store_error_behind_a_reference`.

### 20. parseseq_kind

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

### 21. alt_ignore_to

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(at_least)
```

Result: caught by `gotoes query_options::tests::given_at_least_when_the_target_is_asked_then_it_is_the_lower_of_it_and_to_seq`.

### 22. alt_max

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(self.to_seq.map_or(at_least, |to| to.max(at_least)))
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 23. alt_to_prefers

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
+Some(self.to_seq.unwrap_or(at_least))
```

Result: caught by `gotoes query_options::table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`.

### 24. resolve_time_no_utc

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-Start::Time(time) => time.unix_timestamp_nanos(),
+Start::Time(_) => return self,
```

Result: caught by `gotoes query_options::resolve_tests::given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_then_it_is_converted`.

### 25. resolve_interval_add

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
+query_started_at.unix_timestamp_nanos() + nanoseconds(interval)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_live_query_when_an_interval_is_resolved_then_it_stays_live`.

### 26. resolve_interval_secs

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
+query_started_at.unix_timestamp_nanos() - i128::from(interval.as_secs()) * 1_000_000_000
```

Result: caught by `gotoes query_options::resolve_tests::given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly`.

### 27. utc_at_always_latest

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(out_of_range)
+OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(LATEST)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest`.

### 28. utc_at_epoch

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(out_of_range)
+OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(OffsetDateTime::UNIX_EPOCH)
```

Result: caught by `gotoes query_options::resolve_tests::given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest`.

### 29. resolve_interval_keep_offset

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        self.start = Start::Time(utc_at(instant));
+        self.start = Start::Time(utc_at(instant).to_offset(query_started_at.offset()));
```

Result: caught by `gotoes query_options::resolve_tests::given_a_time_at_the_unix_epoch_when_resolved_then_it_is_converted_to_utc`.

### 30. delivery_default_live

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-        Self::Historical(HistoricalRead::default())
-
+        Self::Live
+
```

Result: caught by `gotoes query_options::go_form_tests::given_no_go_option_then_the_rust_form_is_the_default`.

### 31. with_from_primary_true

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-self.from_primary = from_primary;
+self.from_primary = true;
```

Result: caught by `gotoes query_options::tests::given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other`.

### 32. start_default_now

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

### 33. as_str_swap

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-Self::ReplicaBehind => "replica_behind",
+Self::ReplicaBehind => "sequence_not_committed",
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 34. as_str_seqref

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-Self::InvalidSeqRef => "invalid_seq_ref",
+Self::InvalidSeqRef => "invalid_sequence_ref",
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 35. kind_display_nopad

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-formatter.pad(self.as_str())
+formatter.write_str(self.as_str())
```

Result: caught by `gotoes error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.

### 36. is_wrong_is_stream_closed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_stream_closed(&self) -> bool {
-        self.kind() == StoreErrorKind::StreamClosed
+fn is_stream_closed(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 37. is_wrong_is_store_not_started

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_not_started(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreNotStarted
+fn is_store_not_started(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 38. is_wrong_is_store_closed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_closed(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreClosed
+fn is_store_closed(&self) -> bool {
+        self.kind() == StoreErrorKind::StreamClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 39. is_wrong_is_store_read_only

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_store_read_only(&self) -> bool {
-        self.kind() == StoreErrorKind::StoreReadOnly
+fn is_store_read_only(&self) -> bool {
+        self.kind() == StoreErrorKind::StoreClosed
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 40. is_wrong_is_primary_unavailable

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_primary_unavailable(&self) -> bool {
-        self.kind() == StoreErrorKind::PrimaryUnavailable
+fn is_primary_unavailable(&self) -> bool {
+        self.kind() == StoreErrorKind::ReplicaBehind
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 41. is_wrong_is_replica_behind

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_replica_behind(&self) -> bool {
-        self.kind() == StoreErrorKind::ReplicaBehind
+fn is_replica_behind(&self) -> bool {
+        self.kind() == StoreErrorKind::SequenceNotCommitted
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 42. is_wrong_is_sequence_not_committed

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_sequence_not_committed(&self) -> bool {
-        self.kind() == StoreErrorKind::SequenceNotCommitted
+fn is_sequence_not_committed(&self) -> bool {
+        self.kind() == StoreErrorKind::ReplicaBehind
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 43. is_wrong_is_event_already_exists

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_event_already_exists(&self) -> bool {
-        self.kind() == StoreErrorKind::EventAlreadyExists
+fn is_event_already_exists(&self) -> bool {
+        self.kind() == StoreErrorKind::IdempotencyConflict
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 44. is_wrong_is_idempotency_conflict

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fn is_idempotency_conflict(&self) -> bool {
-        self.kind() == StoreErrorKind::IdempotencyConflict
+fn is_idempotency_conflict(&self) -> bool {
+        self.kind() == StoreErrorKind::EventAlreadyExists
```

Result: caught by `gotoes error::tests::given_each_kind_then_exactly_its_own_is_method_answers_true`.

### 45. error_source_held

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-self.held().0.source()
+Some(self.held().0)
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 46. error_kind_other

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-        self.held().1
-
+        StoreErrorKind::Other
+
```

Result: caught by `gotoes error::tests::given_a_reserved_key_then_its_error_is_of_kind_reserved_key`.

### 47. error_display_debug

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-fmt::Display::fmt(self.held().0, formatter)
+write!(formatter, "{:?}", self.held().0)
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 48. seqref_all_invalid

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-        if self.batch_index().is_some() {
+        if true {
```

Result: caught by `gotoes error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other`.

### 49. seqref_all_other

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-            StoreErrorKind::InvalidSeqRef
-        } else
+            StoreErrorKind::Other
+        } else
```

Result: caught by `gotoes error::tests::given_a_refused_reference_then_its_kind_is_invalid_seq_ref`.

### 50. reserved_kind_other

```diff
--- a/crates/gotoes/src/reserved_key.rs
+++ b/crates/gotoes/src/reserved_key.rs
-        StoreErrorKind::ReservedKey
-
+        StoreErrorKind::Other
+
```

Result: caught by `gotoes error::tests::given_a_reserved_key_then_its_error_is_of_kind_reserved_key`.

### 51. health_state_err_condition

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-known.ok_or_else(|| ParseHealthError::UnknownState(name.to_owned()))
+known.ok_or_else(|| ParseHealthError::UnknownCondition(name.to_owned()))
```

Result: caught by `gotoes error::tests::given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors`.

### 52. health_cond_display

```diff
--- a/crates/gotoes/src/health.rs
+++ b/crates/gotoes/src/health.rs
-write!(formatter, "unknown health condition {name:?}")
+write!(formatter, "unknown health state {name:?}")
```

Result: caught by `gotoes generated_tests::given_any_character_of_the_eighth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`.

### 53. health_kind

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

### 54. resume_below1_now

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-map_or(Start::Beginning, Start::AfterSeq)
+map_or(Start::Now, Start::AfterSeq)
```

Result: caught by `gotoes-server resume::tests::given_resume_after_then_it_sets_the_start_it_is_given_and_keeps_the_rest`.

### 55. resume_reset_delivery

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-    options.with_start(start)
-
+    options.with_start(start).with_delivery(gotoes::Delivery::default())
+
```

Result: caught by `gotoes-server resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`.

### 56. stream_no_live

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-configured.clone().with_delivery(Delivery::Live);
+configured.clone();
```

Result: caught by `gotoes-server resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`.

### 57. validate_ok

```diff
--- a/crates/gotoes-server/src/settings.rs
+++ b/crates/gotoes-server/src/settings.rs
-        if self.heartbeat.is_zero() {
-            return Err(StreamSettingsError::HeartbeatNotPositive);
-        }
-
+
```

Result: caught by `gotoes-server settings::tests::given_a_zero_heartbeat_then_it_is_refused_whatever_the_query_options`.

### 58. health_new_drop_reasons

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

### 59. reason_new_drop_detail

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

### 60. resume_reset_to_seq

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

### 61. stream_resume_uses_configured

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
+Ok(sequence) if sequence >= 0 => Ok(resume_after(configured.clone(), sequence)),
```

Result: caught by `gotoes-server resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`.

### 62. alt_live_returns_to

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

### 63. alt_no_at_least_returns_to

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

### 64. with_at_least_noop

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-self.at_least = Some(at_least);
+let _ = at_least;
```

Result: caught by `gotoes query_options::tests::given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other`.

### 65. seqref_only_draw_other

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
-        if self.batch_index().is_some() {
+        if !matches!(self, Self::Draw(_)) {
```

Result: caught by `gotoes error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other`.

### 66. deser_via_u64

```diff
--- a/crates/gotoes/src/seq.rs
+++ b/crates/gotoes/src/seq.rs
-        let value = i64::deserialize(deserializer)?;
-        Self::try_from(value).map_err(de::Error::custom)
+        let value = u64::deserialize(deserializer)?;
+        i64::try_from(value).map_err(de::Error::custom).and_then(|v| Self::try_from(v).map_err(de::Error::custom))
```

Result: caught by `gotoes event::tests::given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64`.

### 67. resolve_time_no_clamp

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            Start::Time(time) => time.unix_timestamp_nanos(),
+            Start::Time(time) => { self.start = Start::Time(time.to_offset(time::UtcOffset::UTC)); return self; }
```

Result: caught by `gotoes query_options::resolve_tests::given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held`.

### 68. resolve_interval_checked_sub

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

### 69. resolve_interval_local_clamp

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

### 70. resolve_also_now

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
-            _ => return self,
+            Start::Now => query_started_at.unix_timestamp_nanos(),
+            _ => return self,
```

Result: caught by `gotoes query_options::tests::given_a_start_that_is_not_by_time_when_resolved_then_the_options_are_unchanged`.

### 71. historical_default_primary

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

### 72. resume_sign_check_gt

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
-Ok(sequence) if sequence >= 0 =>
+Ok(sequence) if sequence > 0 =>
```

Result: caught by `gotoes-server resume::tests::given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted`.

## Entries for TIDY.md

- `reviews/I1/adversary.md`, survivor S1 (`deser_visitor_deserialize_u64`),
  class (a). A `Deserialize for Seq` that gives the `u64` hint passes every
  JSON test and misreads postcard and bincode. Test that would refuse it: a
  test `Deserializer` in `crates/gotoes/src/seq/data_model_tests.rs` that
  answers only `deserialize_i64` and refuses every other hint, asserting
  that `Seq::deserialize` gives the sequence back.
- `reviews/I1/adversary.md`, survivor S2 (`deser_visitor_deserialize_any`),
  class (a). A `Deserialize for Seq` through `deserialize_any` passes every
  JSON test and cannot decode a `Seq` in postcard or bincode. Test that
  would refuse it: the same `deserialize_i64`-only test `Deserializer`.
- `reviews/I1/adversary.md`, survivor S3 (`deser_i128`), class (a). A
  `Deserialize for Seq` through `i128::deserialize` passes every JSON test
  and misreads bincode's fixed-width form. Test that would refuse it: the
  same `deserialize_i64`-only test `Deserializer`.
