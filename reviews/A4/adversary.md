Commit: ba800c7630e611792bf48451eac65849db6757ff
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (second round)

Base commit b9690d5651bb93369c0a19cb133e331034eb542d. Each attempt was applied
to a detached worktree of the commit and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 41 tests, all passing.

39 attempts: 22 wrong implementations passed, 16 were caught, and 1 passed
but could not be shown to behave differently (b19).

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| A2, the ten from round one | 10 | 0 | 10 |
| A2, `rfc3339.rs` and `present` | 10 | 5 (b03, b04, b13, b16, b18) | 4, and b19 not shown to differ |
| A3, `filter.rs` | 10 | 9 (c02 to c10) | 1 |
| A4, `query_options.rs` | 9 | 8 (d02, d03, d05, d06, d07, d13, d14, d15) | 1 |

Weight: the filter survivors c07, c08 and c10 (a field ignored when another
is set; c10 drops the owner check) and c04 to c06 (a comparison looser than
equality) are the ones I would fix first. b16 (error text) and d06 (a
combination `validate` refuses) are the weakest findings.

## Tests that are needed

### A2: times (`crates/gotoes/src/rfc3339/tests.rs`, `golden/times.json`)

1. **A 60th second on a last day of a month other than December is refused**
   (b03): `2026-06-30T23:59:60Z`. The `time` crate accepts a 60th second
   only at 23:59 on the last day of a month, so of the two reference cases
   only `2026-12-31T23:59:60Z` reaches the check, and a check tied to
   31 December passes.
2. **A fraction of eleven or more digits is accepted and cut to nine** (b04):
   for example `2026-11-29T10:15:30.12345678912Z`. Both present cases have
   exactly ten digits.
3. **An offset with hours from 15 to 23 is accepted** (b13):
   `2026-11-29T10:15:30+23:59` and `-23:59`. The largest offset hour in an
   accepted case is 7.
4. **A time given as a JSON number is refused** (b18), for `created` and for
   `expires_at`. Only `null` is tested.
5. **The decode error names the string and says it is not an RFC 3339 time**
   (b16). The present tests check only that decoding fails.

### A3: filters (`crates/gotoes/src/filter/tests.rs`)

6. **In a filter with every field set, each field mismatching alone makes
   the filter not match** (c07, c08, c10). The present combined test changes
   only `schema_types`. One case per field is needed: owner, namespace,
   aggregate type, aggregate ID, schema type. The reference table never sets
   owners with aggregate IDs, aggregate type with aggregate IDs, or namespace
   with schema types.
7. **Comparison is exact equality** (c04, c05, c06), for each field: a
   filter value that is a prefix of the event's value does not match
   (`namespace: "deliver"`, `aggregate_ids: ["quote-12"]`,
   `schema_types: ["quote_received"]`, `owners: ["team"]`), nor one that
   differs only in case (`"Delivery"`, `"QUOTE"`).
8. **Only an owner that is exactly `*` is the wildcard** (c02):
   `owners: ["team:*"]` does not match `team:demo`.
9. **`aggregate_type: Some("")` matches only an event whose aggregate type
   is empty** (c03). In Go a non-nil pointer to `""` must equal the event's.
10. **A third filter is considered** (c09): three filters of which only the
    last matches. No test has more than two.

### A4: query options (`crates/gotoes/src/query_options/tests.rs`)

11. **A selector set to its zero value still counts** (d02, d03):
    `latest_n: Some(0)` with a start selector is refused; `since_sequence:
    Some(0)`, `from_interval: Some(Duration::ZERO)` and
    `from_latest_schema_type: Some("")` each conflict with another selector
    and with `latest_n`. Go counts a non-nil pointer whatever it points at.
12. **The negative `at_least_sequence` error carries and prints the value
    given** (d05, d14), for a value other than -1, for example `-42` and
    `i64::MIN`.
13. **`latest_n` on a live query is accepted** (d13).
14. **`from_primary` on a live query is refused whatever else is set**
    (d15), for example with `to_sequence`.
15. **`resolve_time_start` keeps the interval's sub-second part** (d07): an
    interval such as 1500 ms.
16. **`resolve_time_start` with both `from_interval` and `from_time` set
    uses the interval** (d06), as Go's `ResolveTimeStart` does.

## A2: the ten wrong implementations from round one

All ten are now caught. The diffs are in `reviews/A2/adversary.md`; they
were rewritten for the new module names and re-run.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| a09a | `seq`, `id`, `schema_type`, `aggregate_type`, `aggregate_id`, `namespace`, `origin.actor` optional with a default | `given_json_with_a_required_field_absent_when_decoded_then_the_error_names_the_field` |
| a09b | `origin` optional with a default | the same test |
| a09c | `created` optional, defaulting to the Unix epoch | the same test |
| a10 | `seq` as `u64` | the tests do not compile: `given_a_sequence_when_decoded_then_it_is_a_64_bit_signed_integer` compares `seq` with `i64::MAX` and `i64::MIN` |
| a11 | `seq` as `i32` | the same, do not compile |
| a13 | agent omitted when it is white space only | `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` (case "agent of one space") |
| a14 | `expires_at` encoded after conversion to UTC | the same test (case "erasure expiry with an offset and nanoseconds") |
| a15 | `expires_at` encoded truncated to milliseconds | the same test, same case |
| a16 | an `expires_at` that does not parse decodes as absent | `given_an_expiry_that_is_not_rfc_3339_when_decoded_then_it_is_refused` |
| a17 | `deny_unknown_fields` | `given_json_with_a_field_this_type_does_not_have_when_decoded_then_it_is_ignored` |

For a10 and a11 the catch is a type error in the test, not a failing
assertion. With `seq` as `i32` or `u64` and the test's types adjusted to
match, the assertions on `i64::MAX`, `i64::MIN` and the reference cases
"largest sequence" and "negative sequence" would fail, so I count both as
caught.

## Wrong implementations that passed

### A2: `rfc3339.rs`

### b03: a 60th second refused only on 31 December

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -22,7 +22,7 @@ const FRACTION_DIGITS: usize = 9;
 /// Parses an RFC 3339 time. `None` when `text` is not one.
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
-    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
+    if !has_shape(date_time, DATE_TIME_SHAPE) || (date_time.ends_with("60") && date_time[5..10] == *"12-31") {
         return None;
     }
     let (fraction, zone) = split_fraction(rest)?;
```

Result: PASSED (41 of 41). No test caught it. `2026-06-30T23:59:60Z` is accepted and decodes to 23:59:59.999999999; the unmodified code and Go refuse it. Checked by running both on that input.

### b04: a fraction longer than ten digits refused

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -56,7 +56,7 @@ fn split_fraction(rest: &str) -> Option<(&str, &str)> {
         return None;
     }
     let kept = digits.min(FRACTION_DIGITS);
-    Some((&rest[..=kept], &after_point[digits..]))
+    Some((&rest[..=kept], &after_point[digits.min(FRACTION_DIGITS + 1)..]))
 }
 
 /// True for `Z` and for `+dd:dd` or `-dd:dd`. The range of the hours and
```

Result: PASSED (41 of 41). No test caught it. Only the tenth digit is dropped, so `2026-11-29T10:15:30.12345678912Z` is refused; the unmodified code and Go accept it. Checked by running both.

### b13: offset hours above 14 refused

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -65,7 +65,7 @@ fn is_zone(zone: &str) -> bool {
     zone == "Z"
         || zone
             .strip_prefix(['+', '-'])
-            .is_some_and(|offset| has_shape(offset, OFFSET_SHAPE))
+            .is_some_and(|offset| has_shape(offset, OFFSET_SHAPE) && &offset[..2] <= "14")
 }
 
 /// Encodes a time as Go does: RFC 3339 with the fraction's trailing zeros
```

Result: PASSED (41 of 41). No test caught it. `+15:00` and `+23:59` are refused; the unmodified code accepts them, and Go accepts offset hours below 24.

### b16: the decode error has no text

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -83,7 +83,7 @@ pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
     deserializer: D,
 ) -> Result<OffsetDateTime, D::Error> {
     let text = String::deserialize(deserializer)?;
-    parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
+    parse(&text).ok_or_else(|| D::Error::custom(""))
 }
 
 /// The same for an optional time. The field must be absent, not `null`,
```

Result: PASSED (41 of 41). No test caught it. No test reads the error a refused time gives.

### b18: a JSON number accepted as a Unix time

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -82,7 +82,16 @@ pub(crate) fn serialize<S: Serializer>(
 pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
     deserializer: D,
 ) -> Result<OffsetDateTime, D::Error> {
-    let text = String::deserialize(deserializer)?;
+    let text = match serde_json::Value::deserialize(deserializer)? {
+        serde_json::Value::String(text) => text,
+        serde_json::Value::Number(seconds) => {
+            return seconds
+                .as_i64()
+                .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
+                .ok_or_else(|| D::Error::custom("not a time"));
+        }
+        _ => return Err(D::Error::custom("not a time")),
+    };
     parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
 }
 
```

Result: PASSED (41 of 41). No test caught it. `"created":1700000000` decodes; the unmodified code refuses anything but a string.

### A3: `filter.rs`

### c02: any owner containing `*` is the wildcard

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -39,7 +39,7 @@ impl Filter {
     }
 
     fn matches_owner(&self, owner: &str) -> bool {
-        self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
+        self.owners.iter().any(|listed| listed.contains(OWNER_WILDCARD))
             || matches_any(owner, &self.owners)
     }
 }
```

Result: PASSED (41 of 41). No test caught it. `owners: ["team:*"]` matches every owner. Go matches only the exact string `*`.

### c03: `aggregate_type: Some("")` matches every aggregate type

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -33,7 +33,7 @@ impl Filter {
             && self
                 .aggregate_type
                 .as_ref()
-                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
+                .is_none_or(|wanted| wanted.is_empty() || *wanted == metadata.aggregate_type)
             && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
```

Result: PASSED (41 of 41). No test caught it.

### c04: namespace matched as a prefix

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -29,7 +29,7 @@ impl Filter {
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
-            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
+            && (self.namespace.is_empty() || metadata.namespace.starts_with(&self.namespace))
             && self
                 .aggregate_type
                 .as_ref()
```

Result: PASSED (41 of 41). No test caught it. A filter for `deliver` matches the namespace `delivery`.

### c05: listed owners, aggregate IDs and schema types matched as prefixes

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().any(|listed| value.starts_with(listed.as_str()))
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: PASSED (41 of 41). No test caught it. `aggregate_ids: ["quote-1"]` matches `quote-123`; `owners: ["team"]` matches `team:demo`.

### c06: every comparison ignores case

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -29,11 +29,11 @@ impl Filter {
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
-            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
+            && (self.namespace.is_empty() || self.namespace.eq_ignore_ascii_case(&metadata.namespace))
             && self
                 .aggregate_type
                 .as_ref()
-                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
+                .is_none_or(|wanted| wanted.eq_ignore_ascii_case(&metadata.aggregate_type))
             && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().any(|listed| listed.eq_ignore_ascii_case(value))
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: PASSED (41 of 41). No test caught it.

### c07: aggregate IDs ignored when an aggregate type is set

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -34,7 +34,8 @@ impl Filter {
                 .aggregate_type
                 .as_ref()
                 .is_none_or(|wanted| *wanted == metadata.aggregate_type)
-            && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
+            && (self.aggregate_type.is_some()
+                || matches_any(&metadata.aggregate_id, &self.aggregate_ids))
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
 
```

Result: PASSED (41 of 41). No test caught it.

### c08: namespace ignored when schema types are set

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -29,7 +29,9 @@ impl Filter {
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
-            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
+            && (self.namespace.is_empty()
+                || !self.schema_types.is_empty()
+                || self.namespace == metadata.namespace)
             && self
                 .aggregate_type
                 .as_ref()
```

Result: PASSED (41 of 41). No test caught it.

### c09: only the first two filters are considered

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -53,5 +53,5 @@ fn matches_any(value: &str, values: &[String]) -> bool {
 /// any one of them, or by every event when there are none.
 #[must_use]
 pub fn matches_filters(metadata: &EventMetadata, filters: &[Filter]) -> bool {
-    filters.is_empty() || filters.iter().any(|filter| filter.matches(metadata))
+    filters.is_empty() || filters.iter().take(2).any(|filter| filter.matches(metadata))
 }
```

Result: PASSED (41 of 41). No test caught it.

### c10: owner not checked when aggregate IDs are set

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -28,7 +28,7 @@ impl Filter {
     /// Reports whether every field set in this filter matches `metadata`.
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
-        self.matches_owner(&metadata.owner)
+        (self.matches_owner(&metadata.owner) || !self.aggregate_ids.is_empty())
             && (self.namespace.is_empty() || self.namespace == metadata.namespace)
             && self
                 .aggregate_type
```

Result: PASSED (41 of 41). No test caught it. A filter with `owners: ["allowed"]` and `aggregate_ids: ["p-2"]` selects another owner's event.

### A4: `query_options.rs`

### d02: `latest_n: Some(0)` not counted against a start selector

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -83,7 +83,7 @@ impl QueryOptions {
     /// Returns the first rule the options break, in the order above.
     pub fn validate(&self) -> Result<(), QueryOptionsError> {
         let starts = self.start_selector_count();
-        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
+        if starts > 1 || (starts == 1 && self.latest_n.is_some_and(|n| n > 0)) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
         if self.from_primary && self.stream {
```

Result: PASSED (41 of 41). No test caught it.

### d03: `since_sequence: Some(0)`, a zero `from_interval` and an empty `from_latest_schema_type` not counted as start selectors

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -99,11 +99,14 @@ impl QueryOptions {
     /// How many of the five start selectors are set.
     fn start_selector_count(&self) -> usize {
         [
-            self.since_sequence.is_some(),
+            self.since_sequence.is_some_and(|sequence| sequence != 0),
             self.from_time.is_some(),
-            self.from_interval.is_some(),
+            self.from_interval.is_some_and(|interval| !interval.is_zero()),
             self.from_now,
-            self.from_latest_schema_type.is_some(),
+            self
+                .from_latest_schema_type
+                .as_ref()
+                .is_some_and(|name| !name.is_empty()),
         ]
         .into_iter()
         .filter(|&set| set)
```

Result: PASSED (41 of 41). No test caught it.

### d05: the negative `at_least_sequence` error always carries -1

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -91,7 +91,7 @@ impl QueryOptions {
         }
         match self.at_least_sequence {
             Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
-            Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
+            Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(-1)),
             _ => Ok(()),
         }
     }
```

Result: PASSED (41 of 41). No test caught it. The only negative value tested is -1.

### d14: the negative `at_least_sequence` text prints only the last digit

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -65,7 +65,8 @@ impl fmt::Display for QueryOptionsError {
             ),
             Self::NegativeAtLeastSequence(value) => write!(
                 formatter,
-                "QueryOptions.AtLeastSequence must not be negative; it is {value}"
+                "QueryOptions.AtLeastSequence must not be negative; it is -{}",
+                value.unsigned_abs() % 10
             ),
         }
     }
```

Result: PASSED (41 of 41). No test caught it. `-42` prints as `-2`.

### d06: `from_time` wins over `from_interval` in `resolve_time_start`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -115,10 +115,11 @@ impl QueryOptions {
     /// `from_interval` cannot slide during a stream.
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
-        if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(query_started_at.to_offset(UtcOffset::UTC) - interval);
-        } else if let Some(from_time) = self.from_time {
+        if let Some(from_time) = self.from_time {
             self.from_time = Some(from_time.to_offset(UtcOffset::UTC));
+            self.from_interval = None;
+        } else if let Some(interval) = self.from_interval.take() {
+            self.from_time = Some(query_started_at.to_offset(UtcOffset::UTC) - interval);
         }
         self
     }
```

Result: PASSED (41 of 41). No test caught it. Go uses the interval when both are set. `validate` refuses the combination, so this is reached only by a caller that does not validate.

### d07: the interval cut to whole seconds in `resolve_time_start`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -116,7 +116,7 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(query_started_at.to_offset(UtcOffset::UTC) - interval);
+            self.from_time = Some(query_started_at.to_offset(UtcOffset::UTC) - Duration::from_secs(interval.as_secs()));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(from_time.to_offset(UtcOffset::UTC));
         }
```

Result: PASSED (41 of 41). No test caught it. The only interval tested is 45 minutes.

### d13: `latest_n` on a live query refused as a start selector conflict

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -83,7 +83,7 @@ impl QueryOptions {
     /// Returns the first rule the options break, in the order above.
     pub fn validate(&self) -> Result<(), QueryOptionsError> {
         let starts = self.start_selector_count();
-        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
+        if starts > 1 || (self.latest_n.is_some() && (starts == 1 || self.stream)) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
         if self.from_primary && self.stream {
```

Result: PASSED (41 of 41). No test caught it. Go accepts it; no test validates `latest_n` with `stream`.

### d15: `from_primary` on a live query accepted when `to_sequence` is set

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -86,7 +86,7 @@ impl QueryOptions {
         if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
-        if self.from_primary && self.stream {
+        if self.from_primary && self.stream && self.to_sequence.is_none() {
             return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
         }
         match self.at_least_sequence {
```

Result: PASSED (41 of 41). No test caught it.

## Passed, but not shown to be wrong

### b19: the shape check skips the two seconds digits

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -38,6 +38,7 @@ fn has_shape(text: &str, shape: &str) -> bool {
         && text
             .bytes()
             .zip(shape.bytes())
+            .take(17)
             .all(|(byte, wanted)| match wanted {
                 b'd' => byte.is_ascii_digit(),
                 _ => byte == wanted,
```

Result: passed (41 of 41). I found no input on which it differs from the unmodified code: `3x`, `+3` and ` 3` for the seconds are all refused by the `time` parse that follows. Not counted. It suggests the digit check in `has_shape` adds nothing for the seconds beyond what the parse does.

## Wrong implementations that were caught

### b01: `present` removed from `data`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -1,6 +1,6 @@
 //! The event model: an event's metadata and payload, and their JSON form.
 
-use serde::{Deserialize, Deserializer, Serialize};
+use serde::{Deserialize, Serialize};
 use serde_json::value::RawValue;
 use time::OffsetDateTime;
 
@@ -18,16 +18,9 @@ pub struct Event<T = Box<RawValue>> {
     /// The event's metadata.
     pub metadata: EventMetadata,
     /// The payload.
-    #[serde(deserialize_with = "present")]
     pub data: T,
 }
 
-/// Decodes a field that must be present. Without it, serde lets a field
-/// whose type is an `Option` be absent.
-fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<T, D::Error> {
-    T::deserialize(deserializer)
-}
-
 /// The metadata of an event.
 ///
 /// Decoding refuses JSON in which a field other than `erasure` or
```

Result: caught by `given_an_optional_payload_type_when_data_is_absent_then_it_is_refused`.

### b02: the shape check ignores the separators

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -40,7 +40,7 @@ fn has_shape(text: &str, shape: &str) -> bool {
             .zip(shape.bytes())
             .all(|(byte, wanted)| match wanted {
                 b'd' => byte.is_ascii_digit(),
-                _ => byte == wanted,
+                _ => true,
             })
 }
 
```

Result: caught by `given_each_time_go_was_given_when_parsed_then_it_is_accepted_or_refused_as_go_does` and `given_each_time_go_accepts_when_parsed_and_encoded_then_the_text_is_what_go_encodes`.

### b05: a long fraction rounded, not cut

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -29,7 +29,12 @@ pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
     if !is_zone(zone) {
         return None;
     }
-    OffsetDateTime::parse(&format!("{date_time}{fraction}{zone}"), &Rfc3339).ok()
+    let time = OffsetDateTime::parse(&format!("{date_time}{fraction}{zone}"), &Rfc3339).ok()?;
+    let tenth = rest.as_bytes().get(FRACTION_DIGITS + 1).copied();
+    if fraction.len() > FRACTION_DIGITS && tenth.is_some_and(|digit| (b'5'..=b'9').contains(&digit)) {
+        return Some(time + time::Duration::nanoseconds(1));
+    }
+    Some(time)
 }
 
 /// True when `text` is `shape` with a digit wherever `shape` has `d`.
```

Result: caught by `given_a_fraction_of_more_than_nine_digits_when_parsed_then_the_rest_is_dropped`.

### b08: the zone check removed

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -14,8 +14,6 @@ mod tests;
 
 /// The date and time of day: digits where the pattern has `d`.
 const DATE_TIME_SHAPE: &str = "dddd-dd-ddTdd:dd:dd";
-/// A numeric offset; the sign is checked separately.
-const OFFSET_SHAPE: &str = "dd:dd";
 /// The fraction digits a time holds: nanoseconds.
 const FRACTION_DIGITS: usize = 9;
 
@@ -26,9 +24,6 @@ pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
         return None;
     }
     let (fraction, zone) = split_fraction(rest)?;
-    if !is_zone(zone) {
-        return None;
-    }
     OffsetDateTime::parse(&format!("{date_time}{fraction}{zone}"), &Rfc3339).ok()
 }
 
@@ -59,15 +54,6 @@ fn split_fraction(rest: &str) -> Option<(&str, &str)> {
     Some((&rest[..=kept], &after_point[digits..]))
 }
 
-/// True for `Z` and for `+dd:dd` or `-dd:dd`. The range of the hours and
-/// minutes is checked by the parse that follows.
-fn is_zone(zone: &str) -> bool {
-    zone == "Z"
-        || zone
-            .strip_prefix(['+', '-'])
-            .is_some_and(|offset| has_shape(offset, OFFSET_SHAPE))
-}
-
 /// Encodes a time as Go does: RFC 3339 with the fraction's trailing zeros
 /// removed.
 pub(crate) fn serialize<S: Serializer>(
```

Result: caught by the same two reference tests as b02.

### c01: the wildcard honoured only when it is the only owner

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -39,7 +39,7 @@ impl Filter {
     }
 
     fn matches_owner(&self, owner: &str) -> bool {
-        self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
+        self.owners == [OWNER_WILDCARD]
             || matches_any(owner, &self.owners)
     }
 }
```

Result: caught by `given_owners_when_matched_then_the_wildcard_or_a_listed_owner_matches` and `given_the_filter_contract_when_each_fixture_is_tested_then_it_selects_the_contracts_events`.

### d01: the negative check before the live-query check

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -90,8 +90,8 @@ impl QueryOptions {
             return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
         }
         match self.at_least_sequence {
-            Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
             Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
+            Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
             _ => Ok(()),
         }
     }
```

Result: caught by `given_several_broken_rules_when_validated_then_the_first_in_gos_order_is_returned`.
