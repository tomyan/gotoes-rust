Commit: 60503354799e588a2e83256907327ae29b97a2a8
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (eighth round)

The previous review was of f5de904d89b48b79e4bc919b3fc3d08c4ab064df. Each
attempt was applied to a detached worktree of 6050335 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 92 tests, all passing. The pass rule is the one in
`.claude/agents/test-adversary.md` at this commit.

19 attempts: 4 wrong implementations passed and count against the verdict,
2 passed and fall under the bound exception, 13 were caught.

| Part | Attempts | Wrong and passed | Under the exception | Caught |
|---|---|---|---|---|
| Those that passed at f5de904 | 10 | 0 | 2 (t07, r04) | 8 |
| The change in 841bd25 (`ObjectOnly`) | 6 | 1 (h06) | 0 | 5 |
| Further attempts | 3 | 3 (k1, k2, p06b) | 0 | 0 |

## Wrong implementations that passed, with their class

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| k1 | (a) | an event whose value is empty never matches a list, an empty list included | A query with no filter, or with the wildcard owner, leaves out every event whose owner, aggregate ID or schema type is empty. It is the shortest way to satisfy the test "an event with an empty field does not match a named value": one `!value.is_empty()` in front. Every event a test expects to match has all fields set. |
| h06 | (a), weaker | `Event<T>` decodes only for `T: DeserializeOwned` | `Event<&RawValue>` and `Event<&str>` no longer compile, so a store or server cannot decode an event with the payload borrowed from the input. `DeserializeOwned` is a bound authors reach for. No test decodes a borrowed payload. |
| p06b | (a), weaker | `rfc3339::parse` is made `pub` and re-exported by name from `lib.rs` | Breaks no application. It adds a public item no row of `MAPPING.md` approves. nextest, `scripts/structure-check`, the lint stage and the docs stage all pass. |
| k2 | (c) | the wildcard owner does not match an event with an empty owner | A query for every owner leaves out unowned events. Go's wildcard matches every owner. |

## Tests that are needed

1. **An event with empty fields is matched where Go matches it** (k1, k2),
   in `crates/gotoes/src/filter/list_tests.rs`: for an event with every
   string field empty, and for the quote event with each field emptied in
   turn,
   - `Filter::default()` matches;
   - `owners: ["*"]` matches;
   - a filter naming the other fields' values (not the emptied one)
     matches;
   - `matches_filters(&event, &[])` is true.
2. **An event decodes with a payload borrowed from the input** (h06), in
   `crates/gotoes/tests/public_api.rs`:
   `let event: Event<&serde_json::value::RawValue> = serde_json::from_str(text)`
   and the same with `Event<&str>` for a string payload without escapes. I
   ran the first on the unmodified code: it compiles and gives the payload
   as written; with h06 it does not compile.
3. **No public item beyond the approved ones** (p06b). The new rule in
   `scripts/structure-check` refuses a public module and a glob re-export;
   a re-export by name passes it. A check that the names `lib.rs`
   re-exports are exactly a recorded list (or the public API snapshot
   `FACTORY.md` plans) would refuse this; a test cannot, since a test can
   only use items, not find extra ones.

## Variants under the bound exception

Each one's only fault is a bound beyond every size a test uses, and a test
covers a range of sizes. They do not count against the verdict.

| Attempt | Wrong implementation | The range test |
|---|---|---|
| t07 | only the first eight listed values are compared | `filter::list_tests::given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches` (lengths 1 to 8) |
| r04 | a fraction of more than thirty digits is refused | `rfc3339::tests::given_a_fraction_of_one_to_thirty_digits_then_it_is_accepted_and_cut_to_nine` (lengths 1 to 30) |

Both passed, 92 of 92. The diffs are in the report for f5de904 (this
file's version at commit 96949ba) and apply unchanged.

## Those that passed at f5de904

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| p01 | no `Clone` on `Event` | `tests/public_api.rs` does not compile (`assert_event_type::<Event>()` and `event.clone()`) |
| p02 | no `Clone` on the four event types | `tests/public_api.rs` does not compile (`assert_value_type`, `assert_event_type`) |
| p03 | `latest_n` as `Option<u64>` | `tests/public_api.rs` does not compile (`latest_n: Some(latest)` with a `u32`) |
| p04 | `since_sequence` as `Option<i32>` | `tests/public_api.rs` does not compile (an `i64` is given) |
| p08 | no `Clone` on `QueryOptionsError` | `tests/public_api.rs` does not compile (`assert_value_type::<QueryOptionsError>()`) |
| p09 | no `Eq` on `QueryOptions` and `QueryOptionsError` | `tests/public_api.rs` does not compile |
| y01 | `latest_n: Some(0)` alone refused | `query_options::resolve_tests::given_latest_n_of_zero_alone_then_it_is_accepted_historical_and_live` |
| p06 | `rfc3339` a public module, `parse` public | not by a test: nextest passes, 92 of 92. `scripts/structure-check` refuses it ("a public module is refused"), and the lint stage fails on the missing `#[must_use]`. The named re-export, p06b above, passes both. |

p01 and p02 were rewritten for the new derive lines; the others apply
unchanged.

## What this round tried and found held

On `ObjectOnly` and the hand-written impls:

- one type not wrapped, for each of the four types (h01a to h01d): caught;
- the wrapper forwarding a struct to `deserialize_any` (h02): caught;
- an array accepted at one level: the test gives an array for the event,
  the metadata, the origin and the erasure, from text and from a value, so
  each level is held;
- encoding changed or an attribute lost: the impls forward to the derived
  functions, so every attribute is still the derive's, and the reference
  byte-comparison test, the absent-field, `null`, repeated-field and
  unknown-field tests all run through the new impls. I found no variant of
  the forwarding impls that changes the JSON and passes;
- the generic event's bounds: `Serialize` for `Event<T>` is used with a raw,
  an `f64`, a `String` and a struct payload; `Deserialize` is used with
  owned payloads only, which is h06.

Elsewhere: I re-read the validation rules, `resolve_time_start`,
`at_least_target`, the time parser and encoder, and the public surface
against their tests for an ignored argument, a branch one test reaches, an
untested boundary and a looser or stricter shape, and found nothing beyond
the four above.

## Wrong implementations that passed

### The change in 841bd25

### h06: `Event<T>` decodes only for owned payload types

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -127,7 +127,7 @@ impl<T: Serialize> Serialize for Event<T> {
     }
 }
 
-impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
+impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Event<T> {
     fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
         Self::deserialize(ObjectOnly(deserializer))
     }
```

Result: Class (a), weaker. PASSED (92 of 92). No test caught it. The lint stage passes too.

### Further attempts

### k1: an event whose value is empty never matches a list

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -48,7 +48,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    !value.is_empty() && (values.is_empty() || values.iter().any(|listed| listed == value))
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (a). PASSED (92 of 92). No test caught it. The lint stage passes too.

### k2: the wildcard owner does not match an event with an empty owner

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -41,6 +41,9 @@ impl Filter {
     }
 
     fn matches_owner(&self, owner: &str) -> bool {
+        if owner.is_empty() {
+            return self.owners.is_empty();
+        }
         self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
             || matches_any(owner, &self.owners)
     }
```

Result: Class (c). PASSED (92 of 92). No test caught it.

### p06b: `rfc3339::parse` public and re-exported by name

```diff
--- a/crates/gotoes/src/lib.rs
+++ b/crates/gotoes/src/lib.rs
@@ -11,3 +11,4 @@ mod rfc3339;
 pub use event::{ErasureConfig, Event, EventMetadata, Origin};
 pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
 pub use query_options::{QueryOptions, QueryOptionsError};
+pub use rfc3339::parse;
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -20,7 +20,8 @@ const OFFSET_SHAPE: &str = "dd:dd";
 const FRACTION_DIGITS: usize = 9;
 
 /// Parses an RFC 3339 time. `None` when `text` is not one.
-pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
+#[must_use]
+pub fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
     if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
         return None;
```

Result: Class (a), weaker. PASSED (92 of 92). No test caught it. `scripts/structure-check`, the lint stage and the docs stage pass too.

## Wrong implementations that were caught

### h01a: `Origin` decoded without `ObjectOnly`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -118,7 +118,18 @@ macro_rules! object_only_serde {
 }
 
 object_only_serde!(EventMetadata);
-object_only_serde!(Origin);
+impl Serialize for Origin {
+    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
+        Self::serialize(self, serializer)
+    }
+}
+
+impl<'de> Deserialize<'de> for Origin {
+    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
+        Self::deserialize(deserializer)
+    }
+}
+
 object_only_serde!(ErasureConfig);
 
 impl<T: Serialize> Serialize for Event<T> {
```

Result: caught by `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`.

### h01b: `ErasureConfig` decoded without `ObjectOnly`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -119,7 +119,17 @@ macro_rules! object_only_serde {
 
 object_only_serde!(EventMetadata);
 object_only_serde!(Origin);
-object_only_serde!(ErasureConfig);
+impl Serialize for ErasureConfig {
+    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
+        Self::serialize(self, serializer)
+    }
+}
+
+impl<'de> Deserialize<'de> for ErasureConfig {
+    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
+        Self::deserialize(deserializer)
+    }
+}
 
 impl<T: Serialize> Serialize for Event<T> {
     fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
```

Result: caught by `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`.

### h01c: `Event` decoded without `ObjectOnly`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -129,6 +129,6 @@ impl<T: Serialize> Serialize for Event<T> {
 
 impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
     fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
-        Self::deserialize(ObjectOnly(deserializer))
+        Self::deserialize(deserializer)
     }
 }
```

Result: caught by `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`.

### h01d: `EventMetadata` decoded without `ObjectOnly`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -117,7 +117,18 @@ macro_rules! object_only_serde {
     };
 }
 
-object_only_serde!(EventMetadata);
+impl Serialize for EventMetadata {
+    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
+        Self::serialize(self, serializer)
+    }
+}
+
+impl<'de> Deserialize<'de> for EventMetadata {
+    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
+        Self::deserialize(deserializer)
+    }
+}
+
 object_only_serde!(Origin);
 object_only_serde!(ErasureConfig);
 
```

Result: caught by `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`.

### h02: `ObjectOnly` forwards a struct to `deserialize_any`

```diff
--- a/crates/gotoes/src/object_only.rs
+++ b/crates/gotoes/src/object_only.rs
@@ -22,7 +22,7 @@ impl<'de, D: Deserializer<'de>> Deserializer<'de> for ObjectOnly<D> {
         _fields: &'static [&'static str],
         visitor: V,
     ) -> Result<V::Value, D::Error> {
-        self.0.deserialize_map(visitor)
+        self.0.deserialize_any(visitor)
     }
 
     serde::forward_to_deserialize_any! {
```

Result: caught by `event::tests::given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused`.

### p06: `rfc3339` a public module

```diff
--- a/crates/gotoes/src/lib.rs
+++ b/crates/gotoes/src/lib.rs
@@ -6,7 +6,7 @@ mod event;
 mod filter;
 mod object_only;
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

Result: not caught by a test (92 of 92 pass); refused by `scripts/structure-check` and by the lint stage.
