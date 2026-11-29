Commit: 0920ec697c4673af5e80613bc9c9ef1b28b3a450
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (ninth round)

The previous review was of 60503354799e588a2e83256907327ae29b97a2a8; no
library code has changed since. Each attempt was applied to a detached
worktree of 0920ec6, formatted with `cargo fmt`, and run twice: with
`cargo nextest run --workspace --all-targets --no-tests=pass`, and with
`scripts/check full`. An attempt counts as caught when either refuses it.
The unmodified commit ran 95 tests, all passing, and passes
`scripts/check full`. The pass rule is the one in
`.claude/agents/test-adversary.md` at this commit.

11 attempts: 7 wrong implementations passed both the tests and the gate,
4 were caught. The two bound variants of the last round (t07, r04) still
fall under the exception and were not run again; no code or range test
they depend on has changed.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The four that passed and counted at 6050335 | 4 | 0 | 4 |
| Further attempts | 7 | 7 | 0 |

Five of the seven are one family that earlier rounds held for other
fields: **a zero treated as "not set"**. Round two found it for
`latest_n`, `since_sequence`, `from_interval` and `from_latest_schema_type`
in `validate`; the tests added then cover `validate`'s selector count and
nothing else that reads those fields.

## Wrong implementations that passed, with their class

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| q4 | (a) | `resolve_time_start` treats a zero `from_interval` as not set | `from_interval: Some(Duration::ZERO)` means "from the query's start". The variant leaves `from_time` unset, so the query reads the whole history. Zero-as-unset is the usual slip when porting a Go pointer field. |
| q1 | (a), weaker | `at_least_sequence: Some(0)` is accepted on a live query | Go refuses any `AtLeastSequence` on a live query. The live refusal is tested with 3 and with -1. |
| q2 | (a), weaker | `at_least_target` is `None` when `at_least_sequence` is `Some(0)` | Go returns 0 and true. A store would treat the read as one without the option. The effect is small, since every read reaches sequence 0. |
| q3 | (a), weaker | `at_least_target` ignores `to_sequence: Some(0)` | With `at_least_sequence` 5 and `to_sequence` 0 the target should be 0; the variant gives 5, so a read that can return nothing waits for sequence 5. |
| q5 | (a), weaker | `Event<T>` encodes only when `T` can also be decoded (`T: Serialize + DeserializeOwned`) | `Event<&RawValue>` decodes but cannot be encoded again, which is what a server passing an event on does, and a payload type that is only `Serialize` cannot be encoded. One bound written for both impls is a likely slip. Every payload a test encodes is also decodable and owned. |
| s1 | (a), weaker | a private method of a public type is made `pub` (`QueryOptions::start_selector_count`) | Breaks no application. It adds a public item no row of `MAPPING.md` approves, with no line in `lib.rs` or `public-items.txt`. `FACTORY.md` records this as a limit of the surface check ("a public field or method added to a type that is already public is not such a line"). The same holds for an added trait implementation or derive. |
| q11 | (b) | `at_least_target` is never below 0 | Differs only when `to_sequence` is negative, which no application has reason to send; `validate` does not refuse it and Go returns the negative value. |

## Tests that are needed

1. **A zero interval resolves to the query's start** (q4), in
   `query_options/resolve_tests.rs`: `from_interval: Some(Duration::ZERO)`
   with start `2026-07-19 12:00 +2` gives
   `from_time: Some(2026-07-19 10:00 UTC)` and `from_interval: None`.
2. **Zero is a value for the sequence options too** (q1, q2, q3, q11):
   - `at_least_sequence: Some(0)` with `stream` is
     `AtLeastSequenceOnLiveQuery`;
   - `at_least_target` for (`Some(0)`, `None`) is `Some(0)`;
     for (`Some(5)`, `Some(0)`) is `Some(0)`;
     for (`Some(0)`, `Some(5)`) is `Some(0)`;
     for (`Some(5)`, `Some(-5)`) is `Some(-5)`.

   A general form that would have held the whole family from round two on:
   for every `Option` field of `QueryOptions`, one test per function that
   reads it, with the field at its zero value.
3. **An event with a borrowed payload, and one with a payload that is only
   `Serialize`, encodes** (q5), in `tests/public_api.rs`: decode
   `Event<&RawValue>` from text and encode it again, comparing the bytes
   with the input; and encode an `Event<P>` where `P` derives `Serialize`
   only.
4. **No public method, field, trait implementation or derive beyond the
   approved ones** (s1): only the public API snapshot `FACTORY.md` plans
   holds this. Until it exists this is a recorded limit, and whether a
   recorded limit counts against this verdict is for whoever owns the pass
   rule to say; as the rule is written, it counts.

## The four that passed and counted at 6050335

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| k1 | an event whose value is empty never matches a list | `filter::list_tests::given_an_event_with_a_field_empty_then_filters_that_do_not_name_that_field_still_match` and `filter::list_tests::given_an_event_with_every_text_field_empty_then_the_filters_that_match_everything_match_it` |
| k2 | the wildcard owner does not match an event with an empty owner | the same two tests |
| h06 | `Event<T>` decodes only for owned payload types | `tests/public_api.rs` does not compile (`given_text_that_outlives_the_event_then_a_payload_can_borrow_from_it`) |
| p06b | `rfc3339::parse` public and re-exported by name | not by a test (95 of 95 pass). `scripts/check full` fails at the structure stage: `lib.rs` re-exports a name `crates/gotoes/public-items.txt` does not list. |

The diffs are in the report for 6050335 (this file's previous version) and
apply unchanged.

## What this round tried and found held

- **The surface check.** A re-export under another name, a re-export of a
  dependency crate, a public item declared in `lib.rs`, a glob and a public
  module are each refused by `scripts/structure-check` as written (read,
  and p06b run). A field added to a public struct or a variant added to the
  error does not compile in `tests/public_api.rs`, which names every field
  and matches every variant. What it does not see is s1.
- **Filters.** With the new empty-field tests I found no variant left: each
  field alone and combined, both directions for empty values, exact
  equality from both ends, the wildcard's position and field, list and
  filter counts over a range.
- **Event model and times.** Shape (object only, at each level), absent,
  `null`, repeated, unknown and differently-cased fields, the byte form,
  strict time decoding through both decode functions, the decode bound.
  The one gap found is the encode bound, q5.
- **Query options.** The order of the rules, every pair of selectors, the
  error values and texts, the arithmetic and clamping of
  `resolve_time_start`. The gaps found are the zero values above.

## Wrong implementations that passed

### Zero treated as not set

### q4: a zero `from_interval` not resolved

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -140,7 +140,11 @@ impl QueryOptions {
     /// years this crate's time type holds becomes the nearest time it holds.
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
-        if let Some(interval) = self.from_interval.take() {
+        if let Some(interval) = self
+            .from_interval
+            .take()
+            .filter(|interval| !interval.is_zero())
+        {
             let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
```

Result: Class (a). PASSED: 95 of 95 tests, and `scripts/check full` passes.

### q1: `at_least_sequence: Some(0)` accepted on a live query

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -114,7 +114,9 @@ impl QueryOptions {
             return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
         }
         match self.at_least_sequence {
-            Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
+            Some(value) if self.stream && value != 0 => {
+                Err(QueryOptionsError::AtLeastSequenceOnLiveQuery)
+            }
             Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
             _ => Ok(()),
         }
```

Result: Class (a), weaker. PASSED: 95 of 95 tests, and `scripts/check full` passes.

### q2: `at_least_target` is `None` for `at_least_sequence: Some(0)`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -154,7 +154,7 @@ impl QueryOptions {
     /// read returns nothing above it. `None` for a read without the option.
     #[must_use]
     pub fn at_least_target(&self) -> Option<i64> {
-        let at_least = self.at_least_sequence?;
+        let at_least = self.at_least_sequence.filter(|&sequence| sequence != 0)?;
         Some(self.to_sequence.map_or(at_least, |to| to.min(at_least)))
     }
 }
```

Result: Class (a), weaker. PASSED: 95 of 95 tests, and `scripts/check full` passes.

### q3: `at_least_target` ignores `to_sequence: Some(0)`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -155,6 +155,10 @@ impl QueryOptions {
     #[must_use]
     pub fn at_least_target(&self) -> Option<i64> {
         let at_least = self.at_least_sequence?;
-        Some(self.to_sequence.map_or(at_least, |to| to.min(at_least)))
+        Some(
+            self.to_sequence
+                .filter(|&to| to != 0)
+                .map_or(at_least, |to| to.min(at_least)),
+        )
     }
 }
```

Result: Class (a), weaker. PASSED: 95 of 95 tests, and `scripts/check full` passes.

### Others

### q5: `Event<T>` encodes only when `T` is also decodable

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -121,7 +121,7 @@ object_only_serde!(EventMetadata);
 object_only_serde!(Origin);
 object_only_serde!(ErasureConfig);
 
-impl<T: Serialize> Serialize for Event<T> {
+impl<T: Serialize + serde::de::DeserializeOwned> Serialize for Event<T> {
     fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
         Self::serialize(self, serializer)
     }
```

Result: Class (a), weaker. PASSED: 95 of 95 tests, and `scripts/check full` passes.

### s1: a private method made public

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -121,7 +121,8 @@ impl QueryOptions {
     }
 
     /// How many of the five start selectors are set.
-    fn start_selector_count(&self) -> usize {
+    #[must_use]
+    pub fn start_selector_count(&self) -> usize {
         [
             self.since_sequence.is_some(),
             self.from_time.is_some(),
```

Result: Class (a), weaker. PASSED: 95 of 95 tests, and `scripts/check full` passes.

### q11: `at_least_target` never below 0

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -155,6 +155,10 @@ impl QueryOptions {
     #[must_use]
     pub fn at_least_target(&self) -> Option<i64> {
         let at_least = self.at_least_sequence?;
-        Some(self.to_sequence.map_or(at_least, |to| to.min(at_least)))
+        Some(
+            self.to_sequence
+                .map_or(at_least, |to| to.min(at_least))
+                .max(0),
+        )
     }
 }
```

Result: Class (b). PASSED: 95 of 95 tests, and `scripts/check full` passes.
