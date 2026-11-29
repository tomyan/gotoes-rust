Commit: 5e1b1c6a5866db08a2172e259774e2475387fe3d
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (fourth round)

The previous review was of f69e37441ba5ebc1640df006576071113e4c6f9b. Each
attempt was applied to a detached worktree of 5e1b1c6 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 66 tests, all passing.

21 attempts: 8 wrong implementations passed, 13 were caught.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The eleven that passed at f69e374 | 11 | 0 | 11 |
| The change in c3022a4 (`resolve_time_start`) | 5 | 3 (i02, i03, i04) | 2 |
| Further attempts on A2, A3, A4 | 5 | 5 (j08, k05, k07, l03, l10) | 0 |

## Classes

Each wrong implementation that passed is marked:

- **(a)** a mistake a careless author could plausibly make, that changes
  results for inputs applications will send;
- **(b)** changes results only for inputs outside any realistic use;
- **(c)** needs a deliberate, contrived edit.

| Attempt | Class | Wrong implementation | Harm |
|---|---|---|---|
| l10 | (a) | `parse` splits the string at byte 19 with `split_at` after a length check | Decoding panics on a time string with a multi-byte character across byte 19, for example `"2026-11-29T10:15:3éZ"`. No application sends that on purpose; any client that can send JSON can. It is the form many authors write first. |
| i02 | (b) | after the interval is taken off, `to_offset` with no clamp | Panics when the result is out of range in UTC. Needs a query start in the last hours of the year 9999 or the first of -9999. |
| i03 | (b) | after the interval is taken off, an out-of-range result is always the earliest time | A start west of UTC after the latest time resolves to the year -9999. Same inputs as i02. |
| i04 | (b) | the same, always the latest time | A start east of UTC before the earliest time resolves to the year 9999. Same inputs as i02. |
| l03 | (b) | a time that cannot be formatted encodes as `""` | Encoding succeeds with an empty string where it should fail. Needs a time with a negative year or an offset holding seconds, which no decoded time has. |
| j08 | (c) | a negative `at_least_sequence` is refused only when no other option is set | A negative value with `since_sequence`, `to_sequence`, `latest_n` or `from_primary` is accepted. |
| k05 | (c) | every filter comparison trims white space | A filter for `" delivery"` matches the namespace `delivery`. |
| k07 | (c) | listed values match as suffixes | `owners: ["demo"]` matches the owner `team:demo`; a list holding `""` matches everything. |

Only l10 is class (a). i02 to i04 are one gap: the clamp applied after the
interval is taken off is reached by no test, in either direction.

## Tests that are needed

1. **A time string with a multi-byte character where the date and time end
   is refused, not a panic** (l10): `parse("2026-11-29T10:15:3éZ")` is
   `None`, and the same through decoding `created`. A case with a non-ASCII
   character in each of the date, the fraction and the zone would hold the
   other slices of the string too.
2. **An interval taken off a query start, giving a time out of range in
   UTC, resolves to the nearest time held** (i02, i03, i04), in both
   directions:
   - start `9999-12-31 23:59:59 -1`, interval one second: the latest time;
   - start `-9999-01-01 0:30 +1`, interval one second: the earliest time.

   In the present tests the first start is used with one hour, which lands
   in range, and the east-side start (`0:00 +1`) leaves the range in local
   time, so `earlier_by` returns the earliest time and `in_utc` clamps
   nothing.
3. **A time that cannot be formatted fails to encode** (l03): encoding
   metadata whose `created` has a negative year, or an offset with seconds,
   is an error. `MAPPING.md` states this; no test holds it.
4. **A negative `at_least_sequence` is refused with each other option set**
   (j08): the cases of
   `given_an_at_least_sequence_of_zero_or_more_with_each_start_selector_then_it_is_accepted`
   with the value -1, each expecting `NegativeAtLeastSequence(-1)`.
5. **A filter value with white space around it does not match** (k05):
   `" delivery"`, `"delivery "` for the namespace, and the same for a listed
   value and the aggregate type.
6. **A filter value that is a suffix of the event's does not match** (k07):
   `owners: ["demo"]`, `aggregate_ids: ["123"]`,
   `schema_types: ["received_v1"]`; and a list holding `""` does not match a
   non-empty value.

## The eleven wrong implementations that passed at f69e374

All eleven are now caught. The diffs are in the report for f69e374 (this
file's previous version, commit 5e1b1c6); e07, h05 and h06 were rewritten
for the new `resolve_time_start`. nextest stops a run at the first failure,
so a row names at least one catching test, not necessarily all.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| e03 | `in_utc` replaces every time in the year 9999 or -9999 | `resolve_tests::given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_then_it_is_converted` |
| e05 | `earlier_by` gives the earliest time for an interval above 10 000 years | `resolve_tests::given_an_interval_of_centuries_whose_start_is_in_range_then_the_exact_time_is_given` |
| e06 | `earlier_by` converts through an `i64` of nanoseconds | the same test |
| e07 | a query start out of range in UTC is replaced by the latest time before the interval is taken off | `resolve_tests::given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest` and `resolve_tests::given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping` |
| f04 | `seq` and `id` accepted under capitalised names | `event::tests::given_a_field_name_in_another_case_when_decoded_then_the_field_is_absent_and_refused` |
| f11 | a time refused when `60` appears anywhere in it | `rfc3339::tests::given_each_time_go_was_given_when_parsed_then_it_is_accepted_or_refused_as_go_does` (case `2060-01-01T00:00:00Z`) |
| g01 | the wildcard honoured only first or last | `filter::tests::given_the_matching_value_as_the_third_of_a_list_then_the_filter_matches` |
| g02 | only the first two listed values compared | the same test |
| g06 | an event with an empty field matches any filter value | `filter::tests::given_an_event_with_an_empty_field_then_a_filter_naming_a_value_does_not_match` |
| h05 | resolving an interval keeps only `from_time` and `stream` | `resolve_tests::given_every_other_field_set_when_an_interval_is_resolved_then_only_the_time_selectors_change` |
| h06 | resolving `from_time` clears `since_sequence` and `latest_n` | `resolve_tests::given_every_other_field_set_when_from_time_is_resolved_then_only_from_time_changes` |

e07 as written for the old code clamped the start and then took the
interval off. That form is caught. The form that fits the new order,
clamping the result in one direction only, is i04 below and passes.

## Wrong implementations that passed

### The change in c3022a4

### i02: the result converted to UTC with no clamp

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -145,7 +145,7 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(in_utc(earlier_by(query_started_at, interval)));
+            self.from_time = Some(earlier_by(query_started_at, interval).to_offset(UtcOffset::UTC));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: Class (b). PASSED (66 of 66). No test caught it. Run on start `9999-12-31 23:59:59 -1` with one second, and on `-9999-01-01 0:30 +1` with one second: both panic; the unmodified code gives the latest and the earliest time.

### i03: an out-of-range result is always the earliest time

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -145,7 +145,11 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(in_utc(earlier_by(query_started_at, interval)));
+            self.from_time = Some(
+                earlier_by(query_started_at, interval)
+                    .checked_to_offset(UtcOffset::UTC)
+                    .unwrap_or(EARLIEST),
+            );
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: Class (b). PASSED (66 of 66). No test caught it. Start `9999-12-31 23:59:59 -1` with one second resolves to `-9999-01-01 0:00`; the unmodified code gives the latest time.

### i04: an out-of-range result is always the latest time

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -145,7 +145,11 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(in_utc(earlier_by(query_started_at, interval)));
+            self.from_time = Some(
+                earlier_by(query_started_at, interval)
+                    .checked_to_offset(UtcOffset::UTC)
+                    .unwrap_or(LATEST),
+            );
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: Class (b). PASSED (66 of 66). No test caught it. Start `-9999-01-01 0:30 +1` with one second resolves to the latest time; the unmodified code gives the earliest.

### Further attempts

### j08: a negative `at_least_sequence` refused only when it is the only option set

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -119,7 +119,7 @@ impl QueryOptions {
         }
         match self.at_least_sequence {
             Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
-            Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
+            Some(value) if value < 0 && *self == (Self { at_least_sequence: Some(value), ..Self::default() }) => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
             _ => Ok(()),
         }
     }
```

Result: Class (c). PASSED (66 of 66). No test caught it. The negative value is tested alone and with `stream`, where the live-query refusal comes first.

### k05: filter comparisons trim white space

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -29,11 +29,11 @@ impl Filter {
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
-            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
+            && (self.namespace.is_empty() || self.namespace.trim() == metadata.namespace.trim())
             && self
                 .aggregate_type
                 .as_ref()
-                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
+                .is_none_or(|wanted| wanted.trim() == metadata.aggregate_type.trim())
             && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
             && matches_any(&metadata.schema_type, &self.schema_types)
     }
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().any(|listed| listed.trim() == value.trim())
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (c). PASSED (66 of 66). No test caught it.

### k07: listed values match as suffixes

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().any(|listed| value.ends_with(listed.as_str()))
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: Class (c). PASSED (66 of 66). No test caught it. The prefix test does not hold the other end of the string.

### l03: a time that cannot be formatted encodes as an empty string

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -5,7 +5,7 @@
 //! accepts the same ones, except four kinds that Go's standard library
 //! accepts outside RFC 3339 (`MAPPING.md`, "Times").
 
-use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};
+use serde::{Deserialize, Deserializer, Serializer, de::Error as _};
 use time::OffsetDateTime;
 use time::format_description::well_known::Rfc3339;
 
@@ -74,7 +74,7 @@ pub(crate) fn serialize<S: Serializer>(
     value: &OffsetDateTime,
     serializer: S,
 ) -> Result<S::Ok, S::Error> {
-    let text = value.format(&Rfc3339).map_err(S::Error::custom)?;
+    let text = value.format(&Rfc3339).unwrap_or_default();
     serializer.serialize_str(&text)
 }
 
```

Result: Class (b). PASSED (66 of 66). No test caught it. Run on a time in the year -1: the variant writes `""`; the unmodified code returns an error.

### l10: `split_at` after a length check in `parse`

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -21,7 +21,10 @@ const FRACTION_DIGITS: usize = 9;
 
 /// Parses an RFC 3339 time. `None` when `text` is not one.
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
-    let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
+    if text.len() < DATE_TIME_SHAPE.len() {
+        return None;
+    }
+    let (date_time, rest) = text.split_at(DATE_TIME_SHAPE.len());
     if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
         return None;
     }
```

Result: Class (a). PASSED (66 of 66). No test caught it. Run on `2026-11-29T10:15:3éZ`: the variant panics (byte 19 is inside `é`); the unmodified code returns `None`. No test gives `parse` a non-ASCII string.

## Wrong implementations that were caught

### i01: the old order: clamp the start to UTC, then take the interval off

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -145,7 +145,7 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(in_utc(earlier_by(query_started_at, interval)));
+            self.from_time = Some(earlier_by(in_utc(query_started_at), interval));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: caught by `resolve_tests::given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping`.

### i05: the result left at the query start's offset

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -145,7 +145,7 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            self.from_time = Some(in_utc(earlier_by(query_started_at, interval)));
+            self.from_time = Some(earlier_by(query_started_at, interval));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: caught by `tests::given_from_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc`.

## Note, outside the verdict: the code at this commit

`earlier_by` subtracts in the query start's local time, and a subtraction
that leaves the range in local time gives the earliest time even when the
exact UTC result is in range. Run on the unmodified code: start
`-9999-01-01 0:30 -1` (01:30 UTC) with an interval of one hour resolves to
`-9999-01-01 0:00 UTC`; the exact time is `-9999-01-01 0:30 UTC`. The error
is at most the offset, and only within a day of the earliest time, so it is
of class (b). The doc comment ("the nearest time it holds") does not cover
it. This is for the cold reviewer, not a test gap.
