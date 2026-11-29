Commit: f5de904d89b48b79e4bc919b3fc3d08c4ab064df
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (seventh round)

The previous review was of cef9c8172849ca3bfb6c92627f1172c59ac2101f; f5de904
adds tests and changes no library code beyond declaring a test module. Each
attempt was applied to a detached worktree of f5de904 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 88 tests, all passing.

23 attempts: 10 wrong implementations passed, 13 were caught.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The twelve that passed at cef9c81 | 12 | 0 | 12 |
| Further attempts: public surface | 8 | 7 (p01, p02, p03, p04, p06, p08, p09) | 1 |
| Further attempts: behaviour | 3 | 3 (t07, r04, y01) | 0 |

Separately, a defect in the code at this commit, which no test holds: a
JSON array is accepted where an object is expected (see "A defect in the
code" below).

## Classes

- **(a)** a mistake a careless author could plausibly make, that changes
  results for inputs applications will send, or breaks an application that
  uses the crate;
- **(b)** changes results only for inputs outside any realistic use;
- **(c)** needs a deliberate, contrived edit.

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| p02 | (a) | `Event`, `EventMetadata`, `Origin` and `ErasureConfig` do not derive `Clone` | `MAPPING.md` has the row "`EventMetadata.Clone` → `#[derive(Clone)]`". A store that keeps an event and hands out a copy does not compile. No test clones one. |
| p01 | (a) | `Event` alone does not derive `Clone` | The same, for the event. |
| p04 | (a) | `since_sequence` is `Option<i32>` | A caller cannot resume after a sequence above 2 147 483 647, and one holding an `i64` does not compile. Every test writes the value as an untyped literal. |
| p03 | (a), weaker | `latest_n` is `Option<u64>` | `MAPPING.md` says `Option<u32>`. A caller holding a `u32` does not compile. Tests write untyped literals. |
| p08 | (a), weaker | `QueryOptionsError` does not derive `Clone` | A caller that keeps or forwards the error by value in two places does not compile. |
| p09 | (a), weaker | `QueryOptions` and `QueryOptionsError` derive `PartialEq` without `Eq` | A caller with an `Eq` bound does not compile. |
| p06 | (a), weaker | `rfc3339` is a public module and `parse` a public function | Breaks no application. It adds an item no row of `MAPPING.md` approves. The gate's lint stage fails on it only because the function lacks `#[must_use]`; with the attribute it passes. |
| t07 | (c) | only the first eight listed values are compared | The range test stops at eight. |
| r04 | (c) | a fraction of more than thirty digits is refused | The range test stops at thirty. |
| y01 | (c) | `latest_n: Some(0)` alone is refused as a start selector conflict | Go accepts it. `latest_n` alone is tested with 2 only. |

For p01, p02, p03, p04, p08 and p09 I also ran the gate's lint stage
(`cargo clippy --workspace --all-targets -- -D warnings`) and docs stage:
all passed both.

### On t07 and r04

Last round I wrote that a test over a range closes this family. That was
wrong: a range has an end, and the same edit one past the end passes. No
set of examples holds "any length". Two things would: a property test that
draws the length at random (a new dependency, so a decision for the
founder), or a decision that a wrong implementation whose only fault is a
hard-coded bound beyond every tested size does not count against the
verdict. Under the rule as it stands the verdict cannot reach pass on this
family, and I report it so that the decision is made on purpose.

## Tests that are needed

1. **Each public type has the traits its row promises** (p01, p02, p08,
   p09), in `crates/gotoes/tests/public_api.rs`: a function
   `fn has<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}`
   called for `EventMetadata`, `Origin`, `ErasureConfig`, `Filter`,
   `QueryOptions` and `QueryOptionsError`; `Clone + Debug + Send + Sync` for
   `Event<f64>` and `Event`; `Default` where derived; and one `.clone()` of
   an event compared field by field.
2. **Each field has the type its row gives** (p03, p04), in the same file:
   build `QueryOptions` from typed bindings (`let latest: u32 = 2;`,
   `let sequence: i64 = i64::MAX;` for `since_sequence`, `to_sequence` and
   `at_least_sequence`, a `Duration`, an `OffsetDateTime`, a `String`), and
   `EventMetadata`, `Filter` and `Origin` likewise, so that a changed field
   type does not compile.
3. **No public item beyond the approved rows** (p06): only a snapshot of the
   public API, compared in the gate, holds an addition. `FACTORY.md` has it
   as the next addition to the factory.
4. **`latest_n: Some(0)` alone is accepted** (y01), on a historical and on a
   live query.
5. For t07 and r04, see the decision above.

## A defect in the code, outside the verdict rule

The types derive `Deserialize`, and a derived struct accepts a JSON array
of its fields in order as well as an object. Run on the unmodified code:

- `{"metadata":[7,"e","o","2026-11-29T10:15:30Z","s","a","i","n",{},{"actor":"u"}],"data":1}`
  decodes, with `seq` 7 and an erasure without expiry;
- `"origin":["u"]` decodes to the actor `u`;
- `[{...metadata...},1]` decodes as an event.

Go's decoder refuses an array for a struct, and `MAPPING.md` says "input of
an unrecognised shape is refused". It is of class (b) as a risk: no
application sends it, though any client can. It needs either a change to the
code (refuse a sequence for these four types) with a test that an array in
place of each object is refused, or a row in `MAPPING.md` recording the
difference. This is for the cold and fidelity reviewers; I found it while
looking for a looser shape check.

## The twelve wrong implementations that passed at cef9c81

All twelve are now caught. The diffs are those of the report for cef9c81
(this file's previous version, commit b20d051) and apply unchanged.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| w01 | four `Filter` fields crate-private | `tests/public_api.rs` does not compile (fields are private) |
| w02 | `Filter::matches` crate-private | `tests/public_api.rs` does not compile |
| w03 | `QueryOptionsError` not re-exported | `tests/public_api.rs` does not compile |
| w04 | `QueryOptionsError` without `std::error::Error` | `tests/public_api.rs` does not compile |
| w05 | `Event` fields crate-private | `tests/public_api.rs` does not compile |
| u03 | the interval in whole milliseconds | `query_options::resolve_tests::given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly` |
| s06 | `null` for `owner` decodes to the empty owner | `event::tests::given_null_for_each_metadata_field_when_decoded_then_it_is_refused` |
| z05 | an empty event aggregate type matches any | `filter::list_tests::given_an_event_with_each_field_empty_then_a_filter_naming_a_value_does_not_match` |
| z03 | `latest_n` with a start selector accepted on a live query | `query_options::tests::given_latest_n_with_a_start_selector_on_a_live_query_then_it_is_refused` |
| x11 | `Origin::default()` with the actor `unknown` | `public_api::given_each_default_then_it_equals_the_value_with_every_field_empty` |
| r03 | a fraction of more than eleven digits refused | `rfc3339::tests::given_a_fraction_of_one_to_thirty_digits_then_it_is_accepted_and_cut_to_nine` |
| t06 | only the first three listed values compared | `filter::list_tests::given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches` |

## What this round tried and found held

Public surface, each by reading `tests/public_api.rs` against the change,
and p05 by running it:

- visibility of every field of the six public structs, of the five public
  functions and methods, of the constant and of each re-export: the file
  names every one, so a private item does not compile;
- `#[non_exhaustive]` on a struct or on the error (p05): a struct literal
  or a match without a wildcard from outside does not compile;
- signatures: `validate` or `at_least_target` taking `self` (the options are
  used afterwards), `matches_filters` taking `&Vec<Filter>` (a slice and an
  array are passed), `matches` taking the metadata by value;
- field types pinned by a test: `seq` (compared with `i64::MAX`),
  `to_sequence` and `at_least_sequence` (the error carries an `i64`, the
  target is their minimum), the `String` and `Vec<String>` fields (built
  with `to_owned` and `vec!`), `from_interval`, `from_time`, the default
  payload type (`raw.data.get()`);
- `Default`, `PartialEq` and `Debug` on each type, `Serialize` and
  `Deserialize` on the event types, `Display` and `Error` on the error.

Behaviour: I re-read each function against its tests for an ignored
argument, a branch reached by one test only, an untested boundary and a
looser or stricter shape check, and found nothing new beyond y01, the two
bound variants and the array shape above.

## Wrong implementations that passed

### Public surface

### p02: no `Clone` on the four event types

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -13,7 +13,7 @@ mod tests;
 /// stored JSON, kept byte for byte and not decoded; the stores and the
 /// server use it. For a compact payload the JSON form is the one Go's
 /// `event.Event` encodes to; `MAPPING.md` lists where the two differ.
-#[derive(Debug, Clone, Serialize, Deserialize)]
+#[derive(Debug, Serialize, Deserialize)]
 #[serde(bound(deserialize = "T: Deserialize<'de>"))]
 pub struct Event<T = Box<RawValue>> {
     /// The event's metadata.
@@ -41,7 +41,7 @@ fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
 ///
 /// Decoding refuses JSON in which a field other than `erasure` or
 /// `origin.agent` is absent, naming the field.
-#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
     pub seq: i64,
@@ -73,7 +73,7 @@ pub struct EventMetadata {
 
 /// The principal responsible for creating an event and, optionally, the
 /// software or device acting for it.
-#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
 pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
@@ -83,7 +83,7 @@ pub struct Origin {
 }
 
 /// When an event is automatically deleted.
-#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
 pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
```

Result: Class (a). PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p01: no `Clone` on `Event`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -13,7 +13,7 @@ mod tests;
 /// stored JSON, kept byte for byte and not decoded; the stores and the
 /// server use it. For a compact payload the JSON form is the one Go's
 /// `event.Event` encodes to; `MAPPING.md` lists where the two differ.
-#[derive(Debug, Clone, Serialize, Deserialize)]
+#[derive(Debug, Serialize, Deserialize)]
 #[serde(bound(deserialize = "T: Deserialize<'de>"))]
 pub struct Event<T = Box<RawValue>> {
     /// The event's metadata.
```

Result: Class (a). PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p04: `since_sequence` as `Option<i32>`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -38,7 +38,7 @@ fn nanoseconds(interval: Duration) -> i128 {
 #[derive(Debug, Clone, Default, PartialEq, Eq)]
 pub struct QueryOptions {
     /// Start after this sequence (exclusive).
-    pub since_sequence: Option<i64>,
+    pub since_sequence: Option<i32>,
     /// Start from this long before the query begins.
     pub from_interval: Option<Duration>,
     /// Start from this time (inclusive).
```

Result: Class (a). PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p03: `latest_n` as `Option<u64>`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -52,7 +52,7 @@ pub struct QueryOptions {
     /// Continue with new events as they are appended: a live query.
     pub stream: bool,
     /// Start with the N most recent matching events.
-    pub latest_n: Option<u32>,
+    pub latest_n: Option<u64>,
     /// The upper bound of the read, historical or live: events up to and
     /// including this sequence.
     pub to_sequence: Option<i64>,
```

Result: Class (a), weaker. PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p08: no `Clone` on `QueryOptionsError`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -65,7 +65,7 @@ pub struct QueryOptions {
 }
 
 /// Why [`QueryOptions::validate`] refused a set of options.
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, PartialEq, Eq)]
 pub enum QueryOptionsError {
     /// More than one start selector is set, or one is set with `latest_n`.
     StartSelectorConflict,
```

Result: Class (a), weaker. PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p09: no `Eq` on `QueryOptions` and `QueryOptionsError`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -35,7 +35,7 @@ fn nanoseconds(interval: Duration) -> i128 {
 /// Configures a query. At most one start selector may be set:
 /// `since_sequence`, `from_time`, `from_interval`, `from_now` or
 /// `from_latest_schema_type`; and none of them with `latest_n`.
-#[derive(Debug, Clone, Default, PartialEq, Eq)]
+#[derive(Debug, Clone, Default, PartialEq)]
 pub struct QueryOptions {
     /// Start after this sequence (exclusive).
     pub since_sequence: Option<i64>,
@@ -65,7 +65,7 @@ pub struct QueryOptions {
 }
 
 /// Why [`QueryOptions::validate`] refused a set of options.
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, PartialEq)]
 pub enum QueryOptionsError {
     /// More than one start selector is set, or one is set with `latest_n`.
     StartSelectorConflict,
```

Result: Class (a), weaker. PASSED (88 of 88). No test caught it. The lint and docs stages pass too.

### p06: `rfc3339::parse` public

```diff
--- a/crates/gotoes/src/lib.rs
+++ b/crates/gotoes/src/lib.rs
@@ -5,7 +5,7 @@
 mod event;
 mod filter;
 mod query_options;
-mod rfc3339;
+pub mod rfc3339;
 
 pub use event::{ErasureConfig, Event, EventMetadata, Origin};
 pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -20,7 +20,7 @@ const OFFSET_SHAPE: &str = "dd:dd";
 const FRACTION_DIGITS: usize = 9;
 
 /// Parses an RFC 3339 time. `None` when `text` is not one.
-pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
+pub fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
     if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
         return None;
```

Result: Class (a), weaker. PASSED (88 of 88). No test caught it. The lint stage fails (`must_use_candidate`); the docs stage passes.

### Behaviour

### y01: `latest_n: Some(0)` alone refused

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -107,7 +107,7 @@ impl QueryOptions {
     /// Returns the first rule the options break, in the order above.
     pub fn validate(&self) -> Result<(), QueryOptionsError> {
         let starts = self.start_selector_count();
-        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
+        if starts > 1 || (starts == 1 && self.latest_n.is_some()) || self.latest_n == Some(0) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
         if self.from_primary && self.stream {
```

Result: Class (c). PASSED (88 of 88). No test caught it.

### t07: only the first eight listed values compared

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -48,7 +48,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().take(8).any(|listed| listed == value)
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (c). PASSED (88 of 88). No test caught it.

### r04: a fraction of more than thirty digits refused

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -56,7 +56,7 @@ fn split_fraction(rest: &str) -> Option<(&str, &str)> {
         return None;
     }
     let kept = digits.min(FRACTION_DIGITS);
-    Some((&rest[..=kept], &after_point[digits..]))
+    Some((&rest[..=kept], &after_point[digits.min(30)..]))
 }
 
 /// True for `Z` and for `+dd:dd` or `-dd:dd`. The range of the hours and
```

Result: Class (c). PASSED (88 of 88). No test caught it.

## Wrong implementation that was caught

### p05: `#[non_exhaustive]` on `QueryOptionsError`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -66,6 +66,7 @@ pub struct QueryOptions {
 
 /// Why [`QueryOptions::validate`] refused a set of options.
 #[derive(Debug, Clone, PartialEq, Eq)]
+#[non_exhaustive]
 pub enum QueryOptionsError {
     /// More than one start selector is set, or one is set with `latest_n`.
     StartSelectorConflict,
```

Result: caught: `tests/public_api.rs` does not compile (the match in `describe` has no wildcard).
