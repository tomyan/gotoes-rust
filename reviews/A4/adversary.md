Commit: 42dfd39ef1ca60bd3d82f6de40050c55a8879148
Verdict: pass

# Test-adversary report, slices A2, A3 and A4

This restates the thirteenth-round review under the pass rule in
`.claude/agents/test-adversary.md` at this commit (founder decision,
2026-11-29): pass when no wrong implementation of class (a) or (b) passed;
class (c) variants are listed and do not fail the slice.

No new attempts were run for this commit. The attempts below were run on
f599af3dae74907e4470c46695df016bf6da28a6, and
`git diff --stat f599af3 42dfd39 -- crates golden` is empty: the code and
the reference files are identical. The commits differ only in
`.claude/agents/test-adversary.md`, `FACTORY.md` and the review reports.

Each attempt was applied to a detached worktree of f599af3, formatted with
`cargo fmt`, and run twice: with
`cargo nextest run --workspace --all-targets --no-tests=pass`, and with
`scripts/check full`. An attempt counts as caught when either refuses it.
The unmodified commit ran 105 tests, all passing.

19 attempts:

| Part | Attempts | Wrong and passed | Caught | Passed, same behaviour |
|---|---|---|---|---|
| The three that passed at e7ad7e3 | 3 | 0 | 3 | 0 |
| Careless mistakes, classes (a) and (b) | 14 | 0 | 12 | 2 |
| Deliberate edits, class (c) | 2 | 2 (f1, f2) | 0 | 0 |

**The verdict is pass: no wrong implementation of class (a) or (b)
passed.** Two class (c) variants passed and are listed below, with two
bound variants from earlier rounds, so that the founder can read what the
rule let through.

## Wrong implementations of class (a) or (b) that passed

None.

## Class (c) variants that passed

Each is a deliberate edit that singles out one input: it makes a decoder
accept one more specific input, which no test gives it. Writing either
takes intent, so both are class (c) under the rule's definition. They do
not fail the slice.

| Attempt | Class | Wrong implementation | Harm | The test that would refuse it |
|---|---|---|---|---|
| f1 | (c) | `expires_at` is also accepted under the name `expiresAt` | An erasure written `{"expiresAt": "..."}` gets that expiry; the unmodified code, like Go, ignores the unknown name and decodes an erasure without expiry. | In `event/shape_tests.rs`: for the three optional fields (`erasure`, `expires_at`, `agent`), the capitalised and camel-case spellings leave the field unset. The present other-spelling test covers the twelve required fields. |
| f2 | (c) | `seq` is also accepted as a hexadecimal string (`"seq":"0x7"`) | Go refuses a string. | One more string, `"0x7"`, in the type table of `event/shape_tests.rs`. The table gives `seq` the strings `"text"` and `"1795947330"`, which this variant still refuses. |

I ran each on its input: the unmodified code gives an erasure without
expiry for the first and refuses the second; each variant accepts its own.

These are two examples of a family, not a list of it. Either test above
would refuse its example, and another deliberate edit of the same kind
would then pass: for a decoder whose job is to refuse, an edit that accepts
one specific input outside the tests always exists.

### Bound variants

Each one's only fault is a bound beyond every size a test uses, and a test
covers a range of sizes. They passed in earlier rounds and were not run
again; the range tests have not changed.

| Attempt | Wrong implementation | The range test |
|---|---|---|
| t07 | only the first eight listed values are compared | `filter::list_tests::given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches` (lengths 1 to 8) |
| r04 | a fraction of more than thirty digits is refused | `rfc3339::tests::given_a_fraction_of_one_to_thirty_digits_then_it_is_accepted_and_cut_to_nine` (lengths 1 to 30) |

## Careless mistakes tried, classes (a) and (b)

I went through every source file for a mistake an author could make
without meaning to, taking ones no earlier round ran. Twelve are caught;
two pass and behave the same as the code, so they are not wrong.

| Attempt | File | Mistake | Result |
|---|---|---|---|
| g01 | `rfc3339.rs` | the zone `Z` compared without regard to case | caught: `rfc3339::tests::given_each_time_go_was_given_when_parsed_then_it_is_accepted_or_refused_as_go_does` |
| g02 | `rfc3339.rs` | a time decoded as a borrowed `&str`, which fails for a string with an escape or from a `Value` | caught: `event::shape_tests::given_a_value_of_a_json_type_a_field_does_not_take_when_decoded_then_it_is_refused` and others |
| g09 | `rfc3339.rs` | six fraction digits kept, not nine | caught: `event::tests::given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` |
| g14 | `rfc3339.rs` | the 60th second tested as `ends_with(":60")` | passed; same behaviour (the shape check has already required the colon) |
| g03 | `query_options.rs` | the interval taken in microseconds | caught: `query_options::resolve_tests::given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly` |
| g04 | `query_options.rs` | `from_time` converted with `to_offset`, which panics out of range | caught: `query_options::tests::given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held` |
| g05 | `query_options.rs` | `latest_n` refused even with no start selector | caught: `query_options::table_tests::given_every_combination_of_options_when_validated_then_the_result_is_gos` and others |
| g10 | `query_options.rs` | an apostrophe missing from one error text | caught: the same table test, and `query_options::tests::given_the_other_refusals_when_displayed_then_the_text_is_gos` |
| g11 | `query_options.rs` | the query start built from whole seconds plus the nanosecond part | passed; same behaviour (that sum is the instant in nanoseconds, before 1970 too) |
| g06 | `filter.rs` | the aggregate type compared as `Option == Some(..)`, so no aggregate type matches nothing | caught: `filter::list_tests::given_an_event_with_a_field_empty_then_filters_that_do_not_name_that_field_still_match` and others |
| g13 | `filter.rs` | the wildcard honoured only as the first owner | caught: `filter::list_tests::given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches` and others |
| g07 | `event.rs` | `default` on the whole `Origin`, so `actor` may be absent | caught: `event::tests::given_json_with_a_required_field_absent_when_decoded_then_the_error_names_the_field` and others |
| g12 | `event.rs` | `some` dropped from `erasure`, so `null` is accepted | caught: `event::tests::given_null_for_a_metadata_field_when_decoded_then_it_is_refused`; the lint stage also fails (`some` unused) |
| g08 | `object_only.rs` | the wrapper passes a struct on as a struct | caught: `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`; the lint stage also fails |

Beyond the fourteen run, for each of these I named the test that fails and
did not run it, because an earlier round ran the same mistake or a
single-operator form the mutation gate makes:

- `event.rs`: each `default`, `skip_serializing_if`, `with` and
  `deserialize_with` dropped or changed; a field renamed, reordered or
  retyped; a type not decoded through `ObjectOnly`; a decode through a
  `Value`; either bound of the generic event; a derive added or removed.
- `rfc3339.rs`: each piece of `parse`; either decode function not going
  through `parse`; the encoder's format; a non-ASCII string; a time that
  cannot be written.
- `filter.rs`: a field ignored, alone or when another is set; prefix,
  suffix, case and white-space comparison; empty values on either side;
  the number of values and of filters.
- `query_options.rs`: any rule of `validate` or its order; zero and
  negative values; `at_least_target`; each branch of
  `resolve_time_start`, its arithmetic, its clamping in both directions
  and its other fields.
- `lib.rs` and the surface: an item made private or public, a re-export
  added or removed, a field type or a signature changed.

For class (b) I looked at the ends of each range: sequences at `i64::MIN`
and `i64::MAX`, the years 0000, 9999 and -9999, offsets of 23:59 either
way, intervals of zero, one nanosecond, centuries and `Duration::MAX`,
`latest_n` at `u32::MAX`, empty strings in every text field. Each is in a
test.

## The three that passed at e7ad7e3

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| e5 | `seq` also accepted as a string of digits | `event::shape_tests::given_a_value_of_a_json_type_a_field_does_not_take_when_decoded_then_it_is_refused` |
| e6 | a time also accepted as a string of digits | the same test (the string `"1795947330"` for `created` and `expires_at`); the times table now has it too |
| e8 | three fields also accepted under camel-case names | `event::shape_tests::given_any_field_name_in_another_spelling_when_decoded_then_the_field_is_absent_and_refused` |

The diffs are in the report for e7ad7e3 (an earlier version of this file)
and apply unchanged.

## Diffs: the two class (c) variants that passed

### f1: `expires_at` also accepted as `expiresAt`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -96,6 +96,7 @@ pub struct ErasureConfig {
     #[serde(
         default,
         with = "crate::rfc3339::option",
+        alias = "expiresAt",
         skip_serializing_if = "Option::is_none"
     )]
     pub expires_at: Option<OffsetDateTime>,
```

Result: Class (c). PASSED: 105 of 105 tests, and `scripts/check full` passes.

### f2: `seq` also accepted as a hexadecimal string

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -49,6 +49,7 @@ fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
 #[serde(remote = "Self")]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
+    #[serde(deserialize_with = "sequence")]
     pub seq: i64,
     /// The event ID: supplied by the caller, or a ULID the store generated.
     pub id: String,
@@ -134,3 +135,14 @@ impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
         Self::deserialize(ObjectOnly(deserializer))
     }
 }
+
+/// Decodes a sequence written as a number or as a hexadecimal string.
+fn sequence<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
+    match serde_json::Value::deserialize(deserializer)? {
+        serde_json::Value::String(text) => text
+            .strip_prefix("0x")
+            .and_then(|digits| i64::from_str_radix(digits, 16).ok())
+            .ok_or_else(|| serde::de::Error::custom("a sequence is a number")),
+        other => i64::deserialize(other).map_err(serde::de::Error::custom),
+    }
+}
```

Result: Class (c). PASSED: 105 of 105 tests, and `scripts/check full` passes.

## Diffs: the careless mistakes

### g01: see the table above

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -62,7 +62,7 @@ fn split_fraction(rest: &str) -> Option<(&str, &str)> {
 /// True for `Z` and for `+dd:dd` or `-dd:dd`. The range of the hours and
 /// minutes is checked by the parse that follows.
 fn is_zone(zone: &str) -> bool {
-    zone == "Z"
+    zone.eq_ignore_ascii_case("Z")
         || zone
             .strip_prefix(['+', '-'])
             .is_some_and(|offset| has_shape(offset, OFFSET_SHAPE))
```

Result: caught; see the table above.

### g02: see the table above

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -82,8 +82,8 @@ pub(crate) fn serialize<S: Serializer>(
 pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
     deserializer: D,
 ) -> Result<OffsetDateTime, D::Error> {
-    let text = String::deserialize(deserializer)?;
-    parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
+    let text = <&str>::deserialize(deserializer)?;
+    parse(text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
 }
 
 /// The same for an optional time. The field must be absent, not `null`,
```

Result: caught; see the table above.

### g09: see the table above

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -17,7 +17,7 @@ const DATE_TIME_SHAPE: &str = "dddd-dd-ddTdd:dd:dd";
 /// A numeric offset; the sign is checked separately.
 const OFFSET_SHAPE: &str = "dd:dd";
 /// The fraction digits a time holds: nanoseconds.
-const FRACTION_DIGITS: usize = 9;
+const FRACTION_DIGITS: usize = 6;
 
 /// Parses an RFC 3339 time. `None` when `text` is not one.
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
```

Result: caught; see the table above.

### g14: see the table above

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -22,7 +22,7 @@ const FRACTION_DIGITS: usize = 9;
 /// Parses an RFC 3339 time. `None` when `text` is not one.
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
-    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
+    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with(":60") {
         return None;
     }
     let (fraction, zone) = split_fraction(rest)?;
```

Result: passed; same behaviour as the code, not a wrong implementation.

### g03: see the table above

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -31,7 +31,7 @@ fn utc_at(nanoseconds: i128) -> OffsetDateTime {
 /// The length of `interval` in nanoseconds. A `Duration` holds at most
 /// about 1.8e28 of them, which an `i128` holds; the fallback is never used.
 fn nanoseconds(interval: Duration) -> i128 {
-    i128::try_from(interval.as_nanos()).unwrap_or(i128::MAX)
+    i128::try_from(interval.as_micros()).map_or(i128::MAX, |micros| micros * 1000)
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: caught; see the table above.

### g04: see the table above

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -146,7 +146,7 @@ impl QueryOptions {
             let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
-            self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
+            self.from_time = Some(from_time.to_offset(time::UtcOffset::UTC));
         }
         self
     }
```

Result: caught; see the table above.

### g05: see the table above

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -109,7 +109,7 @@ impl QueryOptions {
     /// Returns the first rule the options break, in the order above.
     pub fn validate(&self) -> Result<(), QueryOptionsError> {
         let starts = self.start_selector_count();
-        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
+        if starts > 1 || self.latest_n.is_some() {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
         if self.from_primary && self.stream {
```

Result: caught; see the table above.

### g10: see the table above

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -84,7 +84,7 @@ impl fmt::Display for QueryOptionsError {
         match self {
             Self::StartSelectorConflict => formatter.write_str("start selectors cannot be combined"),
             Self::FromPrimaryOnLiveQuery => formatter.write_str(
-                "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
+                "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the stores shared reader",
             ),
             Self::AtLeastSequenceOnLiveQuery => formatter.write_str(
                 "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
```

Result: caught; see the table above.

### g11: see the table above

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -143,7 +143,9 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
+            let start = i128::from(query_started_at.unix_timestamp()) * 1_000_000_000
+                + i128::from(query_started_at.nanosecond())
+                - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
```

Result: passed; same behaviour as the code, not a wrong implementation.

### g06: see the table above

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -32,10 +32,7 @@ impl Filter {
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
             && (self.namespace.is_empty() || self.namespace == metadata.namespace)
-            && self
-                .aggregate_type
-                .as_ref()
-                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
+            && self.aggregate_type.as_deref() == Some(metadata.aggregate_type.as_str())
             && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
```

Result: caught; see the table above.

### g13: see the table above

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -41,7 +41,9 @@ impl Filter {
     }
 
     fn matches_owner(&self, owner: &str) -> bool {
-        self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
+        self.owners
+            .first()
+            .is_some_and(|listed| listed == OWNER_WILDCARD)
             || matches_any(owner, &self.owners)
     }
 }
```

Result: caught; see the table above.

### g07: see the table above

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -79,7 +79,7 @@ pub struct EventMetadata {
 /// The principal responsible for creating an event and, optionally, the
 /// software or device acting for it.
 #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
-#[serde(remote = "Self")]
+#[serde(remote = "Self", default)]
 pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
```

Result: caught; see the table above.

### g12: see the table above

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -66,11 +66,7 @@ pub struct EventMetadata {
     /// The namespace.
     pub namespace: String,
     /// When the event may be erased; `None` for an event kept for ever.
-    #[serde(
-        default,
-        deserialize_with = "some",
-        skip_serializing_if = "Option::is_none"
-    )]
+    #[serde(default, skip_serializing_if = "Option::is_none")]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
     pub origin: Origin,
```

Result: caught; see the table above.

### g08: see the table above

```diff
--- a/crates/gotoes/src/object_only.rs
+++ b/crates/gotoes/src/object_only.rs
@@ -22,7 +22,7 @@ impl<'de, D: Deserializer<'de>> Deserializer<'de> for ObjectOnly<D> {
         _fields: &'static [&'static str],
         visitor: V,
     ) -> Result<V::Value, D::Error> {
-        self.0.deserialize_map(visitor)
+        self.0.deserialize_struct(_name, _fields, visitor)
     }
 
     serde::forward_to_deserialize_any! {
```

Result: caught; see the table above.
