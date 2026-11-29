Commit: c9f86f4ccb6218d73a3034d0c21ce197af1953a5
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (tenth round)

The previous review was of 0920ec697c4673af5e80613bc9c9ef1b28b3a450; no
library code has changed since. Each attempt was applied to a detached
worktree of c9f86f4, formatted with `cargo fmt`, and run twice: with
`cargo nextest run --workspace --all-targets --no-tests=pass`, and with
`scripts/check full`. An attempt counts as caught when either refuses it.
The unmodified commit ran 99 tests, all passing. The pass rule is the one
in `.claude/agents/test-adversary.md` at this commit.

12 attempts: 5 wrong implementations passed both the tests and the gate,
7 were caught. The two bound variants (t07, r04) still fall under the
exception and were not run again; nothing they depend on has changed.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The seven that passed at 0920ec6 | 7 | 0 | 7 |
| Further attempts | 5 | 5 | 0 |

None of the five is a plain class (a). Three are contrived edits to
`validate` and `resolve_time_start` (class (c)), one needs a negative
sequence (class (b)), and one adds trait implementations to a public type
(class (a), weaker: it breaks nothing).

## Wrong implementations that passed, with their class

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| z3 | (c) | a live query with no start selector is refused as a start selector conflict | `QueryOptions { stream: true, ..default }`, the plainest live query, is refused. The edit is contrived; the missing test is not: no test validates `stream` set alone. |
| z4 | (c) | `from_primary` with a start selector is refused on a historical query | Go accepts it. `from_primary` on a historical query is tested alone and with `at_least_sequence`, not with a start selector. |
| z2 | (b) | a negative `since_sequence` is not counted as a start selector | `since_sequence: Some(-1)` with `from_now` is accepted; Go refuses it. No application has reason to send a negative sequence. |
| z1 | (c) | `resolve_time_start` leaves a `from_time` at the Unix epoch as it is | A `from_time` of `1970-01-01 01:00 +1` is not converted to UTC. The zero-as-unset slip applied to a time; a careless author is unlikely to write it. |
| s2 | (a), weaker | `Filter` also derives `PartialOrd`, `Ord` and `Hash` | Breaks no application. It adds trait implementations no row of `MAPPING.md` approves; removing them later would break callers. `scripts/public-surface` lists lines that begin with `pub`, and a derive or an `impl Trait for` line does not. |

## Tests that are needed

1. **A live query with nothing else set is accepted** (z3):
   `QueryOptions { stream: true, ..QueryOptions::default() }.validate()` is
   `Ok(())`, and the same with `to_sequence` set.
2. **`from_primary` on a historical query is accepted with each start
   selector and with `latest_n`** (z4): the cases of `start_selectors()`
   with `from_primary: true`.
3. **A negative `since_sequence` counts as a start selector** (z2):
   `since_sequence: Some(-1)` with `from_now` is `StartSelectorConflict`.
4. **A `from_time` at the Unix epoch is converted like any other** (z1):
   `1970-01-01 01:00 +1` resolves to `1970-01-01 00:00 UTC` with the offset
   UTC.
5. **No trait implementation beyond the approved ones** (s2): add to
   `scripts/public-surface` the lines that begin `#[derive(` and `impl`
   outside test files, so that a derive or an implementation is a line of
   `public-surface.txt`.

### One test in place of items 1 to 3

z2, z3 and z4 are the same kind as d13, d15, j08, z03 and y01 before them:
`validate` given a combination of options no test gives it. Each round has
added the combination just found. Go can give the answer for all of them at
once: have `golden/gen/main.go` write, for every combination of the ten
options set or not set (1024 cases, with a second pass using zero and
negative values for the numeric ones), the text `ValidateQueryOptions`
returns or none, and compare `validate` with that table as
`golden/filter_contract.json` is compared now. That would refuse every
variant of `validate` that differs from Go on any combination, found or
not yet found.

## The zero-value check asked for

For each `Option` field, each function that reads it, with the field at its
zero value:

| Field | Read by | Test with the zero value |
|---|---|---|
| `since_sequence` | `validate` | `given_a_selector_holding_a_zero_or_empty_value_then_it_still_counts_as_set` |
| `from_interval` | `validate` | the same test |
| `from_interval` | `resolve_time_start` | `given_an_interval_of_zero_when_resolved_then_the_start_is_the_query_start` |
| `from_latest_schema_type` | `validate` | the same test as `since_sequence` (empty string) |
| `latest_n` | `validate` | the same test (with a selector), and `given_latest_n_of_zero_alone_then_it_is_accepted_historical_and_live` |
| `to_sequence` | `at_least_target` | `given_zero_or_negative_sequences_when_the_target_is_asked_then_they_count_as_values` |
| `at_least_sequence` | `validate` | `given_an_at_least_sequence_of_zero_or_more_with_each_start_selector_then_it_is_accepted` (historical), `given_an_at_least_sequence_of_zero_on_a_live_query_then_it_is_refused` (live) |
| `at_least_sequence` | `at_least_target` | `given_zero_or_negative_sequences_when_the_target_is_asked_then_they_count_as_values` |
| `from_time` | `validate` | `start_selectors()` uses the Unix epoch, so it is held |
| `from_time` | `resolve_time_start` | none: z1 above |
| `Filter::aggregate_type` | `Filter::matches` | `given_an_empty_aggregate_type_that_is_set_then_only_an_empty_aggregate_type_matches` |
| `EventMetadata::erasure` | encoding and decoding | the reference case "erasure without expiry" |
| `ErasureConfig::expires_at` | encoding and decoding | `tests/public_api.rs` encodes and decodes an expiry at the Unix epoch and compares the metadata |

Every numeric and text field is held at zero in every function that reads
it. The one reader without a zero-value test is `resolve_time_start` for
`from_time`.

## The seven that passed at 0920ec6

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| q4 | a zero `from_interval` not resolved | `query_options::resolve_tests::given_an_interval_of_zero_when_resolved_then_the_start_is_the_query_start` |
| q1 | `at_least_sequence: Some(0)` accepted on a live query | `query_options::resolve_tests::given_an_at_least_sequence_of_zero_on_a_live_query_then_it_is_refused` |
| q2 | `at_least_target` is `None` for `at_least_sequence: Some(0)` | `query_options::resolve_tests::given_zero_or_negative_sequences_when_the_target_is_asked_then_they_count_as_values` |
| q3 | `at_least_target` ignores `to_sequence: Some(0)` | the same test |
| q11 | `at_least_target` never below 0 | the same test |
| q5 | `Event<T>` encodes only when `T` is also decodable | `tests/public_api.rs` does not compile (`EncodeOnly` in `given_a_payload_that_can_only_be_encoded_or_is_borrowed_then_the_event_encodes`) |
| s1 | a private method made public | not by a test (99 of 99 pass). `scripts/check full` fails at the structure stage: the line is not in `crates/gotoes/public-surface.txt`. |

The diffs are in the report for 0920ec6 (this file's previous version) and
apply unchanged.

## What this round tried and found held

- **The surface check.** By reading `scripts/public-surface` and
  `scripts/structure-check`: a public field, method, constant, type or
  re-export is a line that begins `pub`, so each is refused unless
  recorded; a changed field type or signature changes its line; an added
  error variant does not compile in `tests/public_api.rs`. What the check
  does not see is a trait implementation (s2). A `pub` produced by a macro
  whose invocation line does not begin with `pub` would also escape it; I
  did not file that, as it is a deliberate evasion of the check and not a
  wrong implementation of a slice.
- **Zero values.** The table above.
- **Filters, the event model, times.** I found no variant that earlier
  rounds had not tried and that passes: the tests added since round six
  hold each field alone and combined, empty values on either side, exact
  comparison, list and filter counts over a range, the JSON shape at each
  level, absent, `null`, repeated, unknown and differently-cased fields,
  the byte form, strict time decoding through both functions, and both
  bounds of the generic event.
- **`at_least_target`.** Every combination of set, not set, zero, negative
  and larger or smaller is in a test.

## Wrong implementations that passed

### `validate`

### z3: a live query with no start selector refused

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -110,6 +110,15 @@ impl QueryOptions {
         if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
+        if *self
+            == (Self {
+                stream: true,
+                to_sequence: self.to_sequence,
+                ..Self::default()
+            })
+        {
+            return Err(QueryOptionsError::StartSelectorConflict);
+        }
         if self.from_primary && self.stream {
             return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
         }
```

Result: Class (c). PASSED: 99 of 99 tests, and `scripts/check full` passes.

### z4: `from_primary` with a start selector refused on a historical query

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -110,7 +110,7 @@ impl QueryOptions {
         if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
             return Err(QueryOptionsError::StartSelectorConflict);
         }
-        if self.from_primary && self.stream {
+        if self.from_primary && (self.stream || starts == 1) {
             return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
         }
         match self.at_least_sequence {
```

Result: Class (c). PASSED: 99 of 99 tests, and `scripts/check full` passes.

### z2: a negative `since_sequence` not counted as a start selector

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -123,7 +123,7 @@ impl QueryOptions {
     /// How many of the five start selectors are set.
     fn start_selector_count(&self) -> usize {
         [
-            self.since_sequence.is_some(),
+            self.since_sequence.is_some_and(|sequence| sequence >= 0),
             self.from_time.is_some(),
             self.from_interval.is_some(),
             self.from_now,
```

Result: Class (b). PASSED: 99 of 99 tests, and `scripts/check full` passes.

### `resolve_time_start`

### z1: a `from_time` at the Unix epoch left as it is

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -143,7 +143,10 @@ impl QueryOptions {
         if let Some(interval) = self.from_interval.take() {
             let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
-        } else if let Some(from_time) = self.from_time {
+        } else if let Some(from_time) = self
+            .from_time
+            .filter(|time| time.unix_timestamp_nanos() != 0)
+        {
             self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
         }
         self
```

Result: Class (c). PASSED: 99 of 99 tests, and `scripts/check full` passes.

### Public surface

### s2: three more derives on `Filter`

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -11,7 +11,7 @@ mod tests;
 pub const OWNER_WILDCARD: &str = "*";
 
 /// Criteria for selecting events. Every field that is set must match.
-#[derive(Debug, Clone, Default, PartialEq, Eq)]
+#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
 pub struct Filter {
     /// Owners to include. Empty, or containing [`OWNER_WILDCARD`], matches
     /// every owner.
```

Result: Class (a), weaker. PASSED: 99 of 99 tests, and `scripts/check full` passes.
