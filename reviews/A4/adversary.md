Commit: e7ad7e3a28f7edd39f064c71494706256e2d004f
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (twelfth round)

The previous review was of d5e3a295713ad69dd3c2189dd6d48f33d00538f6; e7ad7e3
adds `crates/gotoes/src/event/shape_tests.rs` and changes no library code
beyond declaring it. Each attempt was applied to a detached worktree of
e7ad7e3, formatted with `cargo fmt`, and run twice: with
`cargo nextest run --workspace --all-targets --no-tests=pass`, and with
`scripts/check full`. An attempt counts as caught when either refuses it.
The unmodified commit ran 104 tests, all passing. The pass rule is the one
in `.claude/agents/test-adversary.md` at this commit.

5 attempts: 3 wrong implementations passed both the tests and the gate,
2 were caught. The two bound variants (t07, r04) still fall under the
exception and were not run again.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The two that passed at d5e3a29 | 2 | 0 | 2 |
| Further attempts | 3 | 3 (e5, e6, e8) | 0 |

**All three are class (c), and all three are one kind: a decoder that
accepts one more input than it should, an input no test gives it.** I
found no wrong implementation of class (a) or (b) that passes. The verdict
is fail because the rule as written counts class (c); see "A limit of the
rule" below, which the owner of the rule should read before another round.

## Wrong implementations that passed, with their class

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| e5 | (c) | `seq` is also accepted as a string of digits (`"seq":"7"`) | Go refuses a string for an `int64`. The type table gives `seq` the string `"text"`, which this variant still refuses. |
| e6 | (c) | a time is also accepted as a string of digits, read as seconds since the Unix epoch (`"created":"1795947330"`) | Go refuses it. The times table has no string of digits; the number test gives JSON numbers, not strings. |
| e8 | (c) | `schema_type`, `aggregate_type` and `aggregate_id` are also accepted under camel-case names (`schemaType`) | `MAPPING.md` says a field under another name is absent and refused. The other-case test renames `seq`, `id` and `owner` only. |

I ran each on its input: the unmodified code refuses all three
(`invalid type: string "7"`, `"1795947330" is not an RFC 3339 time`,
`missing field \`schema_type\``); each variant accepts its own.

## Tests that would hold these three

1. **A string of digits is refused where a number or a time is wanted**
   (e5, e6): add `("digits", json!("7"))` to `one_of_each_type` in
   `event/shape_tests.rs`, taken by the text fields only; and add
   `"1795947330"` and `"0"` to the refused strings of `golden/times.json`.
2. **Each field under its camel-case and capitalised names is absent**
   (e8): extend
   `given_a_field_name_in_another_case_when_decoded_then_the_field_is_absent_and_refused`
   to every field of the four types, with the capitalised and the
   camel-case spelling of each.

## A limit of the rule

These tests would hold e5, e6 and e8, and the next round would find three
more of the same kind: `seq` accepted as `"0x7"`, a time accepted as
`"now"`, a field accepted under the name `sequence`. For a decoder whose
job is to refuse, a deliberate edit that accepts one specific input the
tests do not give always exists, whatever finite set of inputs the tests
give. It is the same fact as the bound exception already in the rule (no
finite test refuses every bound), for inputs in place of sizes.

What the tests now hold for refusal is a table: every field of every type,
against every JSON type, absent, `null`, repeated, an array for an object,
another case of the name; and for times, Go's answer for 46 strings and
every position of a non-ASCII character. A variant passes only by adding a
special case for an input outside that table.

Two ways to settle it, both for the owner of the rule:

- **Extend the exception**: a variant whose only fault is that it accepts
  one more specific input (a value, a spelling of a name), where a table
  test covers each field against each kind of input, does not count; list
  such variants under their own heading, as for bounds. Under that rule
  this round's verdict would be pass.
- **A differential test against Go**: generate random and mutated JSON
  events, decode each with Go and with Rust, and compare accept or refuse
  (allowing for the recorded differences in `MAPPING.md`). It needs a new
  test dependency and the Go toolchain in the gate, and it narrows the gap
  without closing it.

I have not applied either; the verdict above follows the rule as it is.

## The two that passed at d5e3a29

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| d1 | `origin` decoded through a `serde_json::Value` | `event::shape_tests::given_a_field_written_twice_at_any_level_when_decoded_then_it_is_refused_by_name` |
| n1 | `seq` accepts a number written with `.0` | `event::shape_tests::given_a_value_of_a_json_type_a_field_does_not_take_when_decoded_then_it_is_refused` |

The diffs are in the report for d5e3a29 (this file's previous version) and
apply unchanged.

## What this round tried and found held

I looked in each file for a mistake of class (a) or (b): one a careless
author could make without meaning to. For each candidate I named the test
that fails; none was left to run.

- **`event.rs`.** A field attribute dropped or changed (`default`,
  `skip_serializing_if`, `with`, `deserialize_with`): the reference
  byte-comparison, the absent-field and the `null` tests. A type not
  decoded through `ObjectOnly`, or `ObjectOnly` forwarding a struct to
  `deserialize_any`: the array test. A decoder that goes through a
  `Value`: the repeated-field test, and for the event the raw payload
  bytes. A wrong JSON type accepted for any field: the type table. The
  generic event's bounds: `tests/public_api.rs` (borrowed, encode-only,
  owned payloads).
- **`rfc3339.rs`.** Each piece of `parse` (shape, the 60th second, the
  fraction's length and cut, the zone): Go's table, the fraction range,
  the non-ASCII positions. The two decode functions' use of `parse`: the
  table run through `created` and `expires_at`. Encoding: Go's encoded
  text, and the failure test.
- **`filter.rs`.** Any field ignored, compared loosely, or treated
  specially when empty on either side; the wildcard's position and field;
  the number of values and filters: the tests named in rounds two to
  nine, and Go's contract table.
- **`query_options.rs`.** `validate` and `at_least_target`: Go's answer
  for 3072 cases. `resolve_time_start`: each branch, both selectors,
  untouched fields, zero, sub-second, epoch, centuries, `Duration::MAX`,
  the order and direction of clamping.
- **The public surface.** `public-surface.txt`, `public-items.txt` and
  `tests/public_api.rs`. The two evasions of the text search (a derive
  under `cfg_attr`, a `pub` or `impl` from a macro) are not counted, as
  instructed.

## Wrong implementations that passed

### e5: `seq` also accepted as a string of digits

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
@@ -134,3 +135,11 @@ impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
         Self::deserialize(ObjectOnly(deserializer))
     }
 }
+
+/// Decodes a sequence written as a number or as a string of digits.
+fn sequence<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
+    match serde_json::Value::deserialize(deserializer)? {
+        serde_json::Value::String(text) => text.parse().map_err(serde::de::Error::custom),
+        other => i64::deserialize(other).map_err(serde::de::Error::custom),
+    }
+}
```

Result: Class (c). PASSED: 104 of 104 tests, and `scripts/check full` passes.

### e6: a time also accepted as a string of digits

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -83,6 +83,13 @@ pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
     deserializer: D,
 ) -> Result<OffsetDateTime, D::Error> {
     let text = String::deserialize(deserializer)?;
+    if let Some(time) = text
+        .parse()
+        .ok()
+        .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
+    {
+        return Ok(time);
+    }
     parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
 }
 
```

Result: Class (c). PASSED: 104 of 104 tests, and `scripts/check full` passes.

### e8: three fields also accepted under camel-case names

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -58,10 +58,13 @@ pub struct EventMetadata {
     #[serde(with = "crate::rfc3339")]
     pub created: OffsetDateTime,
     /// The payload's schema name.
+    #[serde(alias = "schemaType")]
     pub schema_type: String,
     /// The aggregate type.
+    #[serde(alias = "aggregateType")]
     pub aggregate_type: String,
     /// The aggregate instance.
+    #[serde(alias = "aggregateId")]
     pub aggregate_id: String,
     /// The namespace.
     pub namespace: String,
```

Result: Class (c). PASSED: 104 of 104 tests, and `scripts/check full` passes.
