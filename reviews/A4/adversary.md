Commit: cef9c8172849ca3bfb6c92627f1172c59ac2101f
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (sixth round)

The previous review was of 441bd1328bb0350c99cc5871d997f572788f8028; cef9c81
adds tests and changes no library code. Each attempt was applied to a
detached worktree of cef9c81 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 77 tests, all passing.

18 attempts: 12 wrong implementations passed, 6 were caught.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The five that passed at 441bd13 | 5 | 0 | 5 |
| Further attempts on A2, A3, A4 | 13 | 12 | 1 |

The twelve are three findings:

1. **Nothing uses the crate from outside** (w01 to w05, class (a)). Every
   test is inside the crate and reaches items through `super::`, so a
   public item made crate-private, a missing re-export or a missing trait
   implementation passes. I also ran the gate's lint stage
   (`cargo clippy --workspace --all-targets -- -D warnings`) and docs stage
   (`cargo doc` with `-D warnings`) on each of the five: all passed both.
   `FACTORY.md` records this as a known limit ("a recorded snapshot of each
   crate's public API ... is the next addition to the factory").
2. **An interval in whole milliseconds** (u03, class (a), weaker).
3. **Six contrived edits** (r03, t06, s06, x11, z03, z05, class (c)).

## Classes

- **(a)** a mistake a careless author could plausibly make, that changes
  results for inputs applications will send;
- **(b)** changes results only for inputs outside any realistic use;
- **(c)** needs a deliberate, contrived edit.

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| w01 | (a) | four of `Filter`'s fields are `pub(crate)` | No application can build a filter on namespace, schema types, aggregate type or aggregate IDs. A missing `pub` is an easy slip. |
| w02 | (a) | `Filter::matches` is `pub(crate)` | The memory store, the authorised boundary and the server, which `MAPPING.md` says need it, cannot call it. |
| w03 | (a) | `QueryOptionsError` is not re-exported from the crate root | A caller cannot name the error `validate` returns, so cannot match on it. |
| w04 | (a) | `QueryOptionsError` does not implement `std::error::Error` | `?` into `Box<dyn Error>` and every error-handling crate refuse it. |
| w05 | (a) | `Event`'s `metadata` and `data` are `pub(crate)` | No application can read or build an event. |
| u03 | (a), weaker | the interval is taken in whole milliseconds (`as_millis`) | A `from_interval` with a part below a millisecond resolves up to a millisecond late. The mistake is likely; such intervals are uncommon and the error is small. |
| s06 | (c) | `null` for `owner` decodes to the empty owner | An event with `"owner":null` is accepted with no owner. `null` is tested for `id`, `created`, `origin`, `erasure`, `expires_at` and `agent`, not for `seq`, `owner`, `schema_type`, `aggregate_type`, `aggregate_id`, `namespace` or `actor`. |
| z05 | (c) | an event with an empty aggregate type matches any aggregate type filter | The empty-field test covers owner, namespace, aggregate ID and schema type, not aggregate type. |
| z03 | (c) | `latest_n` with a start selector is accepted on a live query | Go refuses it. `latest_n` with a selector is tested only without `stream`. |
| x11 | (c) | `Origin::default()` has the actor `"unknown"` | Go's zero value is the empty actor. No test reads `Origin::default()`'s fields. |
| r03 | (c) | a fraction of more than eleven digits is refused | Go accepts any length. Tested lengths: ten and eleven. |
| t06 | (c) | only the first three listed values are compared | Tested list lengths: up to three. |

r03 and t06 are the fourth-digit and fourth-value forms of b04 and g02. One
more example each would be answered by the next number. A test over a range
closes the family: a fraction of each length from 1 to 30 digits, and the
matching value at each position of a list of each length from 1 to 8.

## Tests that are needed

1. **An integration test that uses only the public API** (w01 to w05):
   a file under `crates/gotoes/tests/` that builds a `Filter`, an `Event`,
   an `EventMetadata`, an `Origin`, an `ErasureConfig` and a `QueryOptions`
   by naming every field; calls `Filter::matches`, `matches_filters`,
   `validate`, `resolve_time_start` and `at_least_target`; names
   `OWNER_WILDCARD`; matches on each `QueryOptionsError` variant; and passes
   the error to a function taking `&dyn std::error::Error`. It fails to
   compile when a row of `MAPPING.md` is not public. The API snapshot
   `FACTORY.md` plans would hold the same and more.
2. **An interval with nanoseconds keeps them** (u03):
   `Duration::new(2700, 123_456_789)` from `2026-07-19 12:00 +2` resolves
   to `2026-07-19 9:14:59.876543211 UTC`.
3. **`null` is refused for every metadata field** (s06): extend
   `given_null_for_a_metadata_field_when_decoded_then_it_is_refused` to
   `seq`, `owner`, `schema_type`, `aggregate_type`, `aggregate_id`,
   `namespace` and `origin.actor`, and to `metadata` itself.
4. **An event with an empty aggregate type does not match a named
   aggregate type** (z05): add the case to
   `given_an_event_with_an_empty_field_then_a_filter_naming_a_value_does_not_match`.
5. **`latest_n` with a start selector is refused on a live query** (z03):
   run the cases of
   `given_latest_n_when_validated_then_it_is_accepted_alone_and_refused_with_a_start_selector`
   with `stream` set as well.
6. **`Origin::default()`, `ErasureConfig::default()`, `Filter::default()`
   and `QueryOptions::default()` are Go's zero values** (x11): compare each
   with a literal that names every field.
7. **Ranges, not single lengths** (r03, t06), as described above.

## The five wrong implementations that passed at 441bd13

All five are now caught. The diffs are those of the report for 441bd13
(this file's previous version, commit d657591) and apply unchanged.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| m03 | the query start taken in whole seconds | `query_options::resolve_tests::given_a_query_start_with_nanoseconds_when_an_interval_is_resolved_then_they_are_kept` |
| m04 | `from_time` resolved in whole seconds | `query_options::resolve_tests::given_a_from_time_with_nanoseconds_when_resolved_then_they_are_kept` |
| n04 | `expires_at` decoded with the `time` crate's parser | `rfc3339::tests::given_each_reference_time_when_decoded_as_created_or_as_an_expiry_then_parse_decides` |
| o01 | `*` is the wildcard in every list | `filter::tests::given_the_wildcard_character_in_a_field_other_than_owners_then_it_is_an_ordinary_value` |
| q01 | a time string trimmed before parsing | `rfc3339::tests::given_each_reference_time_when_decoded_as_created_or_as_an_expiry_then_parse_decides` |

## What this round tried

Besides the thirteen attempts below, I looked for and did not find a wrong
implementation that passes in these places; each is held by a test named in
an earlier report or by the reference files:

- field names, order and omission in the event's JSON, the time format, raw
  payload bytes, absent and repeated fields, unknown fields, field names in
  another case (reference cases and `event::tests`);
- the strictness of time decoding for `created` and `expires_at`, the error
  text, non-ASCII input, encoding failure (`rfc3339::tests`);
- each filter field alone and combined, prefix, suffix, case, white space,
  empty values on either side, the wildcard's position and field, the
  number of filters (`filter::tests`);
- the order of the validation rules, zero-valued selectors, every pair of
  selectors, the error values and texts, `at_least_target`
  (`query_options::tests`);
- `resolve_time_start`: order of subtraction and clamping, direction of
  clamping, nanoseconds of the start and of `from_time`, intervals of
  centuries, untouched fields (`query_options::resolve_tests`).

## Wrong implementations that passed

### The public surface (class (a))

### w01: four `Filter` fields crate-private

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -15,13 +15,13 @@ pub struct Filter {
     /// every owner.
     pub owners: Vec<String>,
     /// The namespace. Empty matches every namespace.
-    pub namespace: String,
+    pub(crate) namespace: String,
     /// Schema types to include. Empty matches every schema type.
-    pub schema_types: Vec<String>,
+    pub(crate) schema_types: Vec<String>,
     /// The aggregate type. `None` matches every aggregate type.
-    pub aggregate_type: Option<String>,
+    pub(crate) aggregate_type: Option<String>,
     /// Aggregate IDs to include. Empty matches every aggregate ID.
-    pub aggregate_ids: Vec<String>,
+    pub(crate) aggregate_ids: Vec<String>,
 }
 
 impl Filter {
```

Result: Class (a). PASSED (77 of 77). No test caught it. The lint and docs stages of the gate pass too. With `owners` private as well the docs stage fails, only because `OWNER_WILDCARD`'s comment links to that field.

### w02: `Filter::matches` crate-private

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -27,7 +27,7 @@ pub struct Filter {
 impl Filter {
     /// Reports whether every field set in this filter matches `metadata`.
     #[must_use]
-    pub fn matches(&self, metadata: &EventMetadata) -> bool {
+    pub(crate) fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
             && (self.namespace.is_empty() || self.namespace == metadata.namespace)
             && self
```

Result: Class (a). PASSED (77 of 77). No test caught it. The lint and docs stages pass too.

### w03: `QueryOptionsError` not re-exported

```diff
--- a/crates/gotoes/src/lib.rs
+++ b/crates/gotoes/src/lib.rs
@@ -9,4 +9,4 @@ mod rfc3339;
 
 pub use event::{ErasureConfig, Event, EventMetadata, Origin};
 pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
-pub use query_options::{QueryOptions, QueryOptionsError};
+pub use query_options::QueryOptions;
```

Result: Class (a). PASSED (77 of 77). No test caught it. The lint and docs stages pass too.

### w04: `QueryOptionsError` without `std::error::Error`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -95,8 +95,6 @@ impl fmt::Display for QueryOptionsError {
     }
 }
 
-impl std::error::Error for QueryOptionsError {}
-
 impl QueryOptions {
     /// Refuses invalid combinations: conflicting start selectors,
     /// `from_primary` or `at_least_sequence` on a live query, and a negative
```

Result: Class (a). PASSED (77 of 77). No test caught it. The lint and docs stages pass too.

### w05: `Event` fields crate-private

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -17,10 +17,10 @@ mod tests;
 #[serde(bound(deserialize = "T: Deserialize<'de>"))]
 pub struct Event<T = Box<RawValue>> {
     /// The event's metadata.
-    pub metadata: EventMetadata,
+    pub(crate) metadata: EventMetadata,
     /// The payload.
     #[serde(deserialize_with = "present")]
-    pub data: T,
+    pub(crate) data: T,
 }
 
 /// Decodes a field that must be present. Without it, serde lets a field
```

Result: Class (a). PASSED (77 of 77). No test caught it. The lint and docs stages pass too.

### Query options

### u03: the interval taken in whole milliseconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -29,7 +29,7 @@ fn utc_at(nanoseconds: i128) -> OffsetDateTime {
 /// The length of `interval` in nanoseconds. A `Duration` holds at most
 /// about 1.8e28 of them, which an `i128` holds; the fallback is never used.
 fn nanoseconds(interval: Duration) -> i128 {
-    i128::try_from(interval.as_nanos()).unwrap_or(i128::MAX)
+    i128::try_from(interval.as_millis()).map_or(i128::MAX, |millis| millis * 1_000_000)
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: Class (a), weaker. PASSED (77 of 77). No test caught it. The intervals in the tests are whole milliseconds.

### z03: `latest_n` with a start selector accepted on a live query

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -107,7 +107,7 @@ impl QueryOptions {
     /// Returns the first rule the options break, in the order above.
     pub fn validate(&self) -> Result<(), QueryOptionsError> {
         let starts = self.start_selector_count();
-        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
+        if starts > 1 || (starts == 1 && self.latest_n.is_some() && !self.stream) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
         if self.from_primary && self.stream {
```

Result: Class (c). PASSED (77 of 77). No test caught it.

### Event model and times

### s06: `null` for `owner` decodes to the empty owner

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -48,6 +48,7 @@ pub struct EventMetadata {
     /// The event ID: supplied by the caller, or a ULID the store generated.
     pub id: String,
     /// The owner: the scope the event belongs to.
+    #[serde(deserialize_with = "or_empty")]
     pub owner: String,
     /// When the event was created.
     #[serde(with = "crate::rfc3339")]
@@ -93,3 +94,8 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+/// Decodes a string, taking `null` as the empty string.
+fn or_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
+    Option::<String>::deserialize(deserializer).map(Option::unwrap_or_default)
+}
```

Result: Class (c). PASSED (77 of 77). No test caught it.

### x11: `Origin::default()` with the actor `unknown`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -73,7 +73,7 @@ pub struct EventMetadata {
 
 /// The principal responsible for creating an event and, optionally, the
 /// software or device acting for it.
-#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
@@ -93,3 +93,12 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+impl Default for Origin {
+    fn default() -> Self {
+        Self {
+            actor: "unknown".to_owned(),
+            agent: String::new(),
+        }
+    }
+}
```

Result: Class (c). PASSED (77 of 77). No test caught it.

### r03: a fraction of more than eleven digits refused

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -56,7 +56,7 @@ fn split_fraction(rest: &str) -> Option<(&str, &str)> {
         return None;
     }
     let kept = digits.min(FRACTION_DIGITS);
-    Some((&rest[..=kept], &after_point[digits..]))
+    Some((&rest[..=kept], &after_point[digits.min(FRACTION_DIGITS + 2)..]))
 }
 
 /// True for `Z` and for `+dd:dd` or `-dd:dd`. The range of the hours and
```

Result: Class (c). PASSED (77 of 77). No test caught it.

### Filters

### z05: an event with an empty aggregate type matches any aggregate type

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -33,7 +33,9 @@ impl Filter {
             && self
                 .aggregate_type
                 .as_ref()
-                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
+                .is_none_or(|wanted| {
+                    metadata.aggregate_type.is_empty() || *wanted == metadata.aggregate_type
+                })
             && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
```

Result: Class (c). PASSED (77 of 77). No test caught it.

### t06: only the first three listed values compared

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().take(3).any(|listed| listed == value)
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (c). PASSED (77 of 77). No test caught it.

## Wrong implementation that was caught

### z02: `from_now` not counted as a start selector on a live query

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -126,7 +126,7 @@ impl QueryOptions {
             self.since_sequence.is_some(),
             self.from_time.is_some(),
             self.from_interval.is_some(),
-            self.from_now,
+            self.from_now && !self.stream,
             self.from_latest_schema_type.is_some(),
         ]
         .into_iter()
```

Result: caught by `query_options::tests::given_several_broken_rules_when_validated_then_the_first_in_gos_order_is_returned`.
