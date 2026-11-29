Commit: d5e3a295713ad69dd3c2189dd6d48f33d00538f6
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (eleventh round)

The previous review was of c9f86f4ccb6218d73a3034d0c21ce197af1953a5; no
library code has changed since. Each attempt was applied to a detached
worktree of d5e3a29, formatted with `cargo fmt`, and run twice: with
`cargo nextest run --workspace --all-targets --no-tests=pass`, and with
`scripts/check full`. An attempt counts as caught when either refuses it.
The unmodified commit ran 102 tests, all passing. The pass rule is the one
in `.claude/agents/test-adversary.md` at this commit.

7 attempts: 2 wrong implementations passed both the tests and the gate,
5 were caught. The two bound variants (t07, r04) still fall under the
exception and were not run again; nothing they depend on has changed.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The five that passed at c9f86f4 | 5 | 0 | 5 |
| Further attempts | 2 | 2 (d1, n1) | 0 |

Both are in the event model's decoding (slice A2). I found nothing left in
filters (A3) or query options (A4).

## Wrong implementations that passed, with their class

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| d1 | (a), weaker | `origin` is decoded through a `serde_json::Value` to check that it is an object | A repeated field inside `origin` is accepted and the last one taken: `{"actor":"u","actor":"v"}` decodes to the actor `v`. `MAPPING.md` says a field written twice is refused. Going through a `Value` is the other obvious way to refuse an array, so the mistake is plausible; JSON with a repeated key is uncommon. The repeated-field test covers `seq` only. |
| n1 | (c) | `seq` written as `7.0` is accepted as 7 | Go refuses a number with a fraction part for an `int64`. A deliberate leniency; no test gives a field a value of the wrong JSON type other than `null`, an array for an object, and a number for a time. |

I ran both on the inputs named: the unmodified code refuses each
(`duplicate field \`actor\``, `invalid type: floating point \`7.0\``), the
variant accepts it.

## Tests that are needed

1. **A repeated field is refused in each of the four types** (d1), in
   `crates/gotoes/src/event/tests.rs`: extend
   `given_a_field_written_twice_when_decoded_then_it_is_refused` from
   `seq` to `metadata` and `data` in the event, `actor` and `agent` in the
   origin, `expires_at` in the erasure, and one more metadata field, each
   expecting an error that names the field.
2. **A value of the wrong JSON type is refused for each field** (n1): one
   table test. For each field of the event, the metadata, the origin and
   the erasure, and for each JSON type the field does not take (a number
   with a fraction and a string for `seq`; a number, `true`, an object and
   an array for each text field and each time; a string, a number and
   `true` for `metadata`, `origin` and `erasure`), decoding fails. Like the
   `null` and absent-field tests, it holds every field at once, so the
   next lenient decoder for one field is refused too.

## The five that passed at c9f86f4

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| z3 | a live query with no start selector refused | `query_options::table_tests::given_every_combination_of_options_when_validated_then_the_result_is_gos` |
| z4 | `from_primary` with a start selector refused on a historical query | the same test |
| z2 | a negative `since_sequence` not counted as a start selector | the same test (the negative value set) |
| z1 | a `from_time` at the Unix epoch left as it is | `query_options::resolve_tests::given_a_from_time_at_the_unix_epoch_when_resolved_then_it_is_converted_to_utc` |
| s2 | three more derives on `Filter` | not by a test (102 of 102 pass). `scripts/check full` fails at the structure stage: the `#[derive(` line differs from `crates/gotoes/public-surface.txt`. |

The diffs are in the report for c9f86f4 (this file's previous version) and
apply unchanged.

## What this round tried and found held

- **`validate` and `at_least_target`.** `golden/query_options.json` gives
  Go's answer for all 1024 combinations with typical, zero and negative
  values. A variant that passes must agree with Go on all 3072 cases and on
  the single-value tests (-1, -5, -42, 0, 7, `i64::MAX`). I looked for one
  that differs only on other values (a different positive or negative
  number) and found none that is not a hard-coded list of the tested
  values.
- **`resolve_time_start`.** Each branch, both selectors together, every
  other field untouched, zero and sub-second intervals and starts, the
  Unix epoch, intervals of centuries and `Duration::MAX`, the order of
  subtraction and clamping in both directions, and the edge of the years
  held. Nothing new found.
- **Filters.** Each field alone and combined, empty values on either side,
  exact comparison from both ends, case, white space, the wildcard's
  position and field, list and filter counts over a range, the Go contract
  table. Nothing new found.
- **Times.** Go's accept and refuse table through `parse` and through both
  decode functions, the encoded text, fraction lengths over a range,
  non-ASCII input at every position, encoding failure. Nothing new found.
- **The public surface.** By reading `scripts/public-surface`: any line
  holding `pub`, and any line beginning `#[derive(` or `impl`, is recorded,
  so a public item, a derive or a trait implementation cannot be added,
  removed or change its line unrecorded; `tests/public_api.rs` holds what
  is recorded. Ways around it that I did not file, because each is a
  deliberate evasion of the check and not a wrong implementation of a
  slice: a derive written as `#[cfg_attr(all(), derive(...))]`, and a
  `pub` item or an `impl` produced by a macro whose invocation line holds
  neither word.
- **The event model.** Field names, order and omission, absent, `null`,
  unknown and differently-cased fields, an array for an object at each
  level, the byte form, both bounds of the generic event. The two gaps
  found are above: a repeated field outside the metadata, and a value of
  the wrong JSON type.

## Wrong implementations that passed

### d1: `origin` decoded through a `serde_json::Value`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -71,6 +71,7 @@ pub struct EventMetadata {
     )]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
+    #[serde(deserialize_with = "object")]
     pub origin: Origin,
 }
 
@@ -132,3 +133,14 @@ impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
         Self::deserialize(ObjectOnly(deserializer))
     }
 }
+
+/// Decodes a value that must be a JSON object.
+fn object<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
+    deserializer: D,
+) -> Result<T, D::Error> {
+    let value = serde_json::Value::deserialize(deserializer)?;
+    if !value.is_object() {
+        return Err(serde::de::Error::custom("an object is expected"));
+    }
+    serde_json::from_value(value).map_err(serde::de::Error::custom)
+}
```

Result: Class (a), weaker. PASSED: 102 of 102 tests, and `scripts/check full` passes.

### n1: `seq` accepts a number written with `.0`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -47,6 +47,7 @@ fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
 #[serde(remote = "Self")]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
+    #[serde(deserialize_with = "whole")]
     pub seq: i64,
     /// The event ID: supplied by the caller, or a ULID the store generated.
     pub id: String,
@@ -132,3 +133,13 @@ impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
         Self::deserialize(ObjectOnly(deserializer))
     }
 }
+
+/// Decodes a sequence, taking a number written with `.0` as the integer.
+fn whole<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
+    let number = serde_json::Number::deserialize(deserializer)?;
+    let text = number.to_string();
+    text.strip_suffix(".0")
+        .unwrap_or(&text)
+        .parse()
+        .map_err(serde::de::Error::custom)
+}
```

Result: Class (c). PASSED: 102 of 102 tests, and `scripts/check full` passes.
