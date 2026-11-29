Commit: 441bd1328bb0350c99cc5871d997f572788f8028
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (fifth round)

The previous review was of 5e1b1c6a5866db08a2172e259774e2475387fe3d. Each
attempt was applied to a detached worktree of 441bd13 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 73 tests, all passing.

16 attempts: 5 wrong implementations passed, 11 were caught.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The eight that passed at 5e1b1c6 | 8 | 0 | 8 |
| The change in ddd45ff and 441bd13 (`utc_at`, `nanoseconds`) | 5 | 2 (m03, m04) | 3 |
| Further attempts on A2, A3, A4 | 3 | 3 (n04, o01, q01) | 0 |

## Classes

- **(a)** a mistake a careless author could plausibly make, that changes
  results for inputs applications will send;
- **(b)** changes results only for inputs outside any realistic use;
- **(c)** needs a deliberate, contrived edit.

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| m03 | (a) | the query start is taken in whole seconds (`unix_timestamp()`) before the interval is taken off | Every `from_interval` query starts up to one second too early, because a real query start has a fraction of a second. |
| m04 | (a) | `from_time` is resolved in whole seconds | A `from_time` with a fraction is moved back to the whole second, so the read includes events from before the time asked for. An event's `created` has nanoseconds, so a caller resuming from one sends such a time. |
| n04 | (a), weaker | `expires_at` is decoded with the `time` crate's RFC 3339 parser, not `crate::rfc3339::parse` | An expiry Go refuses is accepted: lower-case `t` and `z`, and a 60th second, which decodes to `23:59:59.999999999`. The mistake is likely (it is the module the first version of the slice used); the strings are uncommon. |
| o01 | (a), weaker | `*` is the wildcard in aggregate IDs and schema types too | `aggregate_ids: ["*"]` or `schema_types: ["*"]` selects every event; in Go it selects only an event whose value is `*`. The mistake is likely (the check moved into the shared helper); a `*` in those lists is uncommon. |
| q01 | (c) | a time string is trimmed before it is parsed | `" 2027-02-27T00:00:00Z"` is accepted for `created` and `expires_at`. |

m03 and m04 are the ones to fix first: every time a test resolves is on a
whole second.

## Tests that are needed

1. **A query start with a fraction of a second keeps it when an interval is
   taken off** (m03): start `2026-07-19 12:00:00.123456789 +2`, interval 45
   minutes, resolves to `2026-07-19 9:15:00.123456789 UTC`.
2. **A `from_time` with a fraction of a second keeps it** (m04):
   `2026-07-19 5:30:00.987654321 -7` resolves to
   `2026-07-19 12:30:00.987654321 UTC`.
3. **`expires_at` is decoded as strictly as `created`** (n04, q01): decode
   metadata with each refused case of `golden/times.json` as the expiry and
   as `created`, and expect an error for each. That replaces the two
   single-string tests and holds the wiring of both decode functions to
   `parse`; the present reference test calls `parse` directly.
4. **`*` is a wildcard only among owners** (o01):
   `aggregate_ids: ["*"]` and `schema_types: ["*"]` do not match the quote
   event, and `namespace: "*"` and `aggregate_type: Some("*")` do not
   either.

## The eight wrong implementations that passed at 5e1b1c6

All eight are now caught. i02, i03 and i04 were rewritten for `utc_at`; the
other five diffs are those of the report for 5e1b1c6 (this file's previous
version, commit c2ed85f) and apply unchanged. nextest stops a run at the
first failure, so a row names at least one catching test, not necessarily
all.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| i02 | no clamp: an out-of-range result panics | `resolve_tests::given_an_interval_whose_result_is_just_out_of_range_then_it_is_the_nearest_time_held`, and three more |
| i03 | an out-of-range result is always the earliest time | the same test, and `tests::given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held` |
| i04 | an out-of-range result is always the latest time | the same test, and three more |
| l10 | `split_at` after a length check in `parse` | `rfc3339::tests::given_a_string_with_a_character_of_several_bytes_at_any_position_then_it_is_refused` |
| l03 | a time that cannot be formatted encodes as `""` | `rfc3339::tests::given_a_time_rfc_3339_cannot_write_when_encoded_then_it_is_an_error` |
| j08 | a negative `at_least_sequence` refused only when alone | `query_options::tests::given_a_negative_at_least_sequence_with_each_other_option_then_it_is_still_refused` |
| k05 | filter comparisons trim white space | `filter::tests::given_a_value_with_white_space_around_it_then_it_does_not_match` |
| k07 | listed values match as suffixes | `filter::tests::given_a_value_that_is_a_suffix_of_the_events_or_empty_then_it_does_not_match` |

The note in the last report on `earlier_by` (a subtraction in local time)
no longer applies: the start is computed as an instant, and
`given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact`
holds it.

## Wrong implementations that passed

### The change in ddd45ff and 441bd13

### m03: the query start taken in whole seconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -141,7 +141,8 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
+            let start = i128::from(query_started_at.unix_timestamp()) * 1_000_000_000
+                - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
```

Result: Class (a). PASSED (73 of 73). No test caught it. Every query start in the tests is on a whole second.

### m04: `from_time` resolved in whole seconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -144,7 +144,9 @@ impl QueryOptions {
             let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
-            self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
+            self.from_time = Some(utc_at(
+                i128::from(from_time.unix_timestamp()) * 1_000_000_000,
+            ));
         }
         self
     }
```

Result: Class (a). PASSED (73 of 73). No test caught it. Every `from_time` in the tests that is in range is on a whole second.

### Further attempts

### n04: `expires_at` decoded with the `time` crate's parser

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -111,6 +111,9 @@ pub(crate) mod option {
     pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
         deserializer: D,
     ) -> Result<Option<OffsetDateTime>, D::Error> {
-        super::deserialize(deserializer).map(Some)
+        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
+        OffsetDateTime::parse(&text, &time::format_description::well_known::Rfc3339)
+            .map(Some)
+            .map_err(serde::de::Error::custom)
     }
 }
```

Result: Class (a), weaker. PASSED (73 of 73). No test caught it. Run on an expiry of `2027-02-27t00:00:00z` and of `2026-12-31T23:59:60Z`: the variant accepts both; the unmodified code refuses both. The only refused expiry in a test is `27/02/2027`.

### o01: `*` is the wildcard in every list

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -46,7 +46,10 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty()
+        || values
+            .iter()
+            .any(|listed| listed == OWNER_WILDCARD || listed == value)
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (a), weaker. PASSED (73 of 73). No test caught it. No test puts `*` in aggregate IDs or schema types.

### q01: a time string trimmed before parsing

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -83,7 +83,7 @@ pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
     deserializer: D,
 ) -> Result<OffsetDateTime, D::Error> {
     let text = String::deserialize(deserializer)?;
-    parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
+    parse(text.trim()).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
 }
 
 /// The same for an optional time. The field must be absent, not `null`,
```

Result: Class (c). PASSED (73 of 73). No test caught it. Run on an expiry of `" 2027-02-27T00:00:00Z"`: the variant accepts it; the unmodified code refuses it. The leading and trailing space cases are tested on `parse` only.

## Wrong implementations that were caught

### m01: the interval held in an `i64` of nanoseconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -29,7 +29,7 @@ fn utc_at(nanoseconds: i128) -> OffsetDateTime {
 /// The length of `interval` in nanoseconds. A `Duration` holds at most
 /// about 1.8e28 of them, which an `i128` holds; the fallback is never used.
 fn nanoseconds(interval: Duration) -> i128 {
-    i128::try_from(interval.as_nanos()).unwrap_or(i128::MAX)
+    i128::from(i64::try_from(interval.as_nanos()).unwrap_or(i64::MAX))
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: caught by `resolve_tests::given_an_interval_of_centuries_whose_start_is_in_range_then_the_exact_time_is_given` and `tests::given_an_interval_reaching_before_the_earliest_time_when_resolved_then_it_is_the_earliest`.

### m02: the interval taken in whole seconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -29,7 +29,7 @@ fn utc_at(nanoseconds: i128) -> OffsetDateTime {
 /// The length of `interval` in nanoseconds. A `Duration` holds at most
 /// about 1.8e28 of them, which an `i128` holds; the fallback is never used.
 fn nanoseconds(interval: Duration) -> i128 {
-    i128::try_from(interval.as_nanos()).unwrap_or(i128::MAX)
+    i128::from(interval.as_secs()) * 1_000_000_000
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: caught by `tests::given_an_interval_with_a_fraction_of_a_second_when_resolved_then_the_fraction_is_kept`.

### m08: the query start clamped before the interval is taken off

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -141,7 +141,8 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            let start = query_started_at.unix_timestamp_nanos() - nanoseconds(interval);
+            let start = utc_at(query_started_at.unix_timestamp_nanos()).unix_timestamp_nanos()
+                - nanoseconds(interval);
             self.from_time = Some(utc_at(start));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(utc_at(from_time.unix_timestamp_nanos()));
```

Result: caught by `resolve_tests::given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping` and `resolve_tests::given_an_interval_whose_result_is_just_out_of_range_then_it_is_the_nearest_time_held`.
