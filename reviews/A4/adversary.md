Commit: f69e37441ba5ebc1640df006576071113e4c6f9b
Verdict: fail

# Test-adversary report, slices A2, A3 and A4 (third round)

The previous review was of ba800c7630e611792bf48451eac65849db6757ff. Each
attempt was applied to a detached worktree of f69e374 and run with
`cargo nextest run --workspace --all-targets --no-tests=pass`. The unmodified
commit ran 58 tests, all passing.

39 attempts: 11 wrong implementations passed, 28 were caught.

| Part | Attempts | Wrong and passed | Caught |
|---|---|---|---|
| The 22 that passed at ba800c7 | 22 | 0 | 22 |
| New code: `in_utc`, `earlier_by`, `some` | 10 | 4 (e03, e05, e06, e07) | 6 |
| Further attempts on A2, A3, A4 | 7 | 7 (f04, f11, g01, g02, g06, h05, h06) | 0 |

Weight: e06 (an interval above about 292 years becomes the earliest time)
is the form a careless author is most likely to write, and h05 (resolving
an interval drops `to_sequence`, `from_primary` and `at_least_sequence`) and
g06 (an event with an empty owner matches every owner filter) do the most
harm. e07 needs a query start in the year -9999 and is the weakest.

## Tests that are needed

### A4: `crates/gotoes/src/query_options/tests.rs`

1. **A time in the first or last year held, whose UTC form is in range, is
   converted and not replaced** (e03): for example
   `9999-01-01 0:00 +1` resolves to `9998-12-31 23:00 UTC`,
   `9999-06-01 12:00 -1` to `9999-06-01 13:00 UTC`, and
   `-9999-12-31 0:00 -1` to `-9999-12-31 1:00 UTC`.
2. **A long interval whose start is still in range is subtracted, not
   replaced by the earliest time** (e05, e06): an interval of 300 years
   (above what an `i64` of nanoseconds holds) and one of 11 000 years, from
   a query start in 2026, each give the exact earlier time.
3. **A query start whose UTC form is before the earliest time counts from
   the earliest time** (e07): `from_interval` of one second with a start of
   `-9999-01-01 0:00 +1` resolves to the earliest time.
4. **Resolving a time selector changes only `from_time` and
   `from_interval`** (h05, h06): set every other field
   (`stream`, `to_sequence`, `from_primary`, `at_least_sequence`,
   `since_sequence`, `latest_n`, `from_now`, `from_latest_schema_type`),
   resolve once with `from_interval` and once with `from_time`, and compare
   the whole struct with the expected one. The present tests read only
   `from_time` and `from_interval` after resolving.

### A3: `crates/gotoes/src/filter/tests.rs`

5. **A list of three or more values matches on any of them** (g02): the
   event's owner, aggregate ID and schema type each as the third value of a
   list. No list in a test has more than two values.
6. **The wildcard is honoured wherever it is in the list** (g01): owners
   `["team:other", "*", "team:third"]` matches.
7. **An event whose field is empty does not match a filter that names a
   value for it** (g06): an event with an empty owner against
   `owners: ["team:demo"]`, and the same for namespace, aggregate ID and
   schema type.

### A2: `crates/gotoes/src/event/tests.rs`, `golden/times.json`

8. **A field name that differs in case is not matched** (f04):
   `"Seq"` or `"ID"` in place of `"seq"` or `"id"` is refused as an absent
   field. `MAPPING.md` has the row; no test holds it.
9. **A time holding `60` anywhere but the seconds is accepted** (f11): a
   reference case in the year 2060, `2060-01-01T00:00:00Z`. No accepted
   reference case has `60` in its date or time of day.

## The 22 wrong implementations that passed at ba800c7

All 22 are now caught. The diffs are in the report for ba800c7 (this file's
previous version, commit f69e374); d06 and d07 were rewritten for the new
`resolve_time_start`. nextest stops a run at the first failure, so a row
names at least one catching test, not necessarily all.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| b03 | a 60th second refused only on 31 December | `rfc3339::tests::given_each_time_go_was_given_when_parsed_then_it_is_accepted_or_refused_as_go_does` (case `2026-06-30T23:59:60Z`) |
| b04 | a fraction longer than ten digits refused | the same test (case with eleven digits) |
| b13 | offset hours above 14 refused | the same test (cases `+23:59`, `-23:59`) |
| b16 | the decode error has no text | `rfc3339::tests::given_a_string_that_is_not_a_time_when_decoded_then_the_error_quotes_it` |
| b18 | a JSON number accepted as a Unix time | `rfc3339::tests::given_a_number_for_a_time_when_decoded_then_it_is_refused` |
| c02 | any owner containing `*` is the wildcard | `filter::tests::given_an_owner_that_contains_the_wildcard_character_then_it_is_not_the_wildcard` |
| c03 | `aggregate_type: Some("")` matches every type | `filter::tests::given_an_empty_aggregate_type_that_is_set_then_only_an_empty_aggregate_type_matches` |
| c04 | namespace matched as a prefix | `filter::tests::given_a_value_that_is_a_prefix_of_the_events_then_it_does_not_match` |
| c05 | listed values matched as prefixes | the same test |
| c06 | every comparison ignores case | `filter::tests::given_a_value_that_differs_only_in_case_then_it_does_not_match` |
| c07 | aggregate IDs ignored when an aggregate type is set | `filter::tests::given_every_field_set_when_one_field_alone_differs_then_the_filter_does_not_match` |
| c08 | namespace ignored when schema types are set | the same test |
| c09 | only the first two filters considered | `filter::tests::given_three_filters_when_only_the_last_matches_then_the_event_is_selected` |
| c10 | owner not checked when aggregate IDs are set | `filter::tests::given_every_field_set_when_one_field_alone_differs_then_the_filter_does_not_match` |
| d02 | `latest_n: Some(0)` not counted | `query_options::tests::given_a_selector_holding_a_zero_or_empty_value_then_it_still_counts_as_set` |
| d03 | zero-valued start selectors not counted | the same test |
| d05 | the negative error always carries -1 | `query_options::tests::given_another_negative_at_least_sequence_then_the_error_carries_and_prints_that_value` |
| d14 | the negative text prints only the last digit | the same test |
| d06 | `from_time` wins over `from_interval` | `query_options::tests::given_both_time_selectors_when_resolved_then_the_interval_is_used` |
| d07 | the interval cut to whole seconds | `query_options::tests::given_an_interval_with_a_fraction_of_a_second_when_resolved_then_the_fraction_is_kept` |
| d13 | `latest_n` on a live query refused | `query_options::tests::given_latest_n_on_a_live_query_then_it_is_accepted` |
| d15 | `from_primary` on a live query accepted with `to_sequence` | `query_options::tests::given_from_primary_on_a_live_query_with_other_options_then_it_is_still_refused` |

## Wrong implementations that passed

### New code in `query_options.rs`

### e03: `in_utc` replaces every time in the year 9999 or -9999, in range or not

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -16,13 +16,11 @@ const LATEST: OffsetDateTime = PrimitiveDateTime::MAX.assume_utc();
 /// holds becomes the nearest one it does hold: a time east of UTC can only
 /// fall before the earliest, and one west of UTC only after the latest.
 fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
-    let out_of_range = if time.offset().is_positive() {
-        EARLIEST
-    } else {
-        LATEST
-    };
-    time.checked_to_offset(UtcOffset::UTC)
-        .unwrap_or(out_of_range)
+    match time.year() {
+        9999 => LATEST,
+        -9999 => EARLIEST,
+        _ => time.to_offset(UtcOffset::UTC),
+    }
 }
 
 /// The time `interval` before `time`, or the earliest time when that is
```

Result: PASSED (58 of 58). No test caught it. `9999-01-01 0:00 +1` becomes the latest time; its UTC form, `9998-12-31 23:00`, is in range. The only tested times in those years are the two that overflow.

### e05: `earlier_by` gives the earliest time for any interval above 10 000 years

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -30,6 +30,7 @@ fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
 fn earlier_by(time: OffsetDateTime, interval: Duration) -> OffsetDateTime {
     time::Duration::try_from(interval)
         .ok()
+        .filter(|interval| interval.whole_days() <= 10_000 * 365)
         .and_then(|interval| time.checked_sub(interval))
         .unwrap_or(EARLIEST)
 }
```

Result: PASSED (58 of 58). No test caught it. From a start in 2026 an interval of 10 001 years ends in the year -7975, which the type holds. The tested intervals are under an hour or reach before the earliest time.

### e06: `earlier_by` converts the interval through an `i64` of nanoseconds

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -28,9 +28,9 @@ fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
 /// The time `interval` before `time`, or the earliest time when that is
 /// before it.
 fn earlier_by(time: OffsetDateTime, interval: Duration) -> OffsetDateTime {
-    time::Duration::try_from(interval)
+    i64::try_from(interval.as_nanos())
         .ok()
-        .and_then(|interval| time.checked_sub(interval))
+        .and_then(|nanoseconds| time.checked_sub(time::Duration::nanoseconds(nanoseconds)))
         .unwrap_or(EARLIEST)
 }
 
```

Result: PASSED (58 of 58). No test caught it. Any interval above about 292 years becomes the earliest time: 300 years before 2026 should be 1726.

### e07: a query start out of range in UTC always counts from the latest time

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -143,7 +143,9 @@ impl QueryOptions {
     #[must_use]
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
-            let started = in_utc(query_started_at);
+            let started = query_started_at
+                .checked_to_offset(UtcOffset::UTC)
+                .unwrap_or(LATEST);
             self.from_time = Some(earlier_by(started, interval));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
```

Result: PASSED (58 of 58). No test caught it. A start east of UTC that falls before the earliest time should count from the earliest time. Only the west side is tested for the interval branch.

### Further attempts

### f04: `seq` and `id` also accepted under Go's capitalised names

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -44,8 +44,10 @@ fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
+    #[serde(alias = "Seq")]
     pub seq: i64,
     /// The event ID: supplied by the caller, or a ULID the store generated.
+    #[serde(alias = "ID", alias = "Id")]
     pub id: String,
     /// The owner: the scope the event belongs to.
     pub owner: String,
```

Result: PASSED (58 of 58). No test caught it. `MAPPING.md` says a name that differs in case is not matched and the field is refused as absent.

### f11: a time is refused when `60` appears anywhere in its date and time

```diff
--- a/crates/gotoes/src/rfc3339.rs
+++ b/crates/gotoes/src/rfc3339.rs
@@ -22,7 +22,7 @@ const FRACTION_DIGITS: usize = 9;
 /// Parses an RFC 3339 time. `None` when `text` is not one.
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
-    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
+    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.contains("60") {
         return None;
     }
     let (fraction, zone) = split_fraction(rest)?;
```

Result: PASSED (58 of 58). No test caught it. Every time in the year 2060 is refused, and any with `60` in another position.

### g01: the wildcard honoured only as the first or last owner

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -39,7 +39,10 @@ impl Filter {
     }
 
     fn matches_owner(&self, owner: &str) -> bool {
-        self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
+        [self.owners.first(), self.owners.last()]
+            .into_iter()
+            .flatten()
+            .any(|listed| listed == OWNER_WILDCARD)
             || matches_any(owner, &self.owners)
     }
 }
```

Result: PASSED (58 of 58). No test caught it.

### g02: only the first two values of a list are compared

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -46,7 +46,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || values.iter().take(2).any(|listed| listed == value)
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: PASSED (58 of 58). No test caught it. Applies to owners, aggregate IDs and schema types.

### g06: an event whose field is empty matches any filter value for that field

```diff
--- a/crates/gotoes/src/filter.rs
+++ b/crates/gotoes/src/filter.rs
@@ -29,7 +29,9 @@ impl Filter {
     #[must_use]
     pub fn matches(&self, metadata: &EventMetadata) -> bool {
         self.matches_owner(&metadata.owner)
-            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
+            && (self.namespace.is_empty()
+                || metadata.namespace.is_empty()
+                || self.namespace == metadata.namespace)
             && self
                 .aggregate_type
                 .as_ref()
@@ -46,7 +48,7 @@ impl Filter {
 
 /// True when `values` is empty or contains `value`.
 fn matches_any(value: &str, values: &[String]) -> bool {
-    values.is_empty() || values.iter().any(|listed| listed == value)
+    values.is_empty() || value.is_empty() || values.iter().any(|listed| listed == value)
 }
 
 /// Reports whether an event with `metadata` is selected by `filters`: by
```

Result: PASSED (58 of 58). No test caught it. An event with an empty owner is selected by a filter for `team:demo`.

### h05: resolving an interval returns options holding only `from_time` and `stream`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -144,7 +144,11 @@ impl QueryOptions {
     pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
         if let Some(interval) = self.from_interval.take() {
             let started = in_utc(query_started_at);
-            self.from_time = Some(earlier_by(started, interval));
+            return Self {
+                from_time: Some(earlier_by(started, interval)),
+                stream: self.stream,
+                ..Self::default()
+            };
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
         }
```

Result: PASSED (58 of 58). No test caught it. `to_sequence`, `from_primary`, `at_least_sequence` and `latest_n` are dropped.

### h06: resolving `from_time` clears `since_sequence` and `latest_n`

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -147,6 +147,8 @@ impl QueryOptions {
             self.from_time = Some(earlier_by(started, interval));
         } else if let Some(from_time) = self.from_time {
             self.from_time = Some(in_utc(from_time));
+            self.since_sequence = None;
+            self.latest_n = None;
         }
         self
     }
```

Result: PASSED (58 of 58). No test caught it. `validate` refuses these combinations, so this is reached only by a caller that does not validate; the same test as h05 would hold it.

## Wrong implementations that were caught

### e01: `in_utc` saturates in the wrong direction

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -17,9 +17,9 @@ const LATEST: OffsetDateTime = PrimitiveDateTime::MAX.assume_utc();
 /// fall before the earliest, and one west of UTC only after the latest.
 fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
     let out_of_range = if time.offset().is_positive() {
-        EARLIEST
-    } else {
         LATEST
+    } else {
+        EARLIEST
     };
     time.checked_to_offset(UtcOffset::UTC)
         .unwrap_or(out_of_range)
```

Result: caught by `given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held` and `given_a_query_start_out_of_range_in_utc_when_an_interval_is_resolved_then_it_counts_from_the_latest_time`.

### e02: `in_utc` leaves an out-of-range time as it was

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -16,13 +16,7 @@ const LATEST: OffsetDateTime = PrimitiveDateTime::MAX.assume_utc();
 /// holds becomes the nearest one it does hold: a time east of UTC can only
 /// fall before the earliest, and one west of UTC only after the latest.
 fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
-    let out_of_range = if time.offset().is_positive() {
-        EARLIEST
-    } else {
-        LATEST
-    };
-    time.checked_to_offset(UtcOffset::UTC)
-        .unwrap_or(out_of_range)
+    time.checked_to_offset(UtcOffset::UTC).unwrap_or(time)
 }
 
 /// The time `interval` before `time`, or the earliest time when that is
```

Result: caught by the same two tests.

### e04: `earlier_by` gives the latest time when the subtraction is out of range

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -31,7 +31,7 @@ fn earlier_by(time: OffsetDateTime, interval: Duration) -> OffsetDateTime {
     time::Duration::try_from(interval)
         .ok()
         .and_then(|interval| time.checked_sub(interval))
-        .unwrap_or(EARLIEST)
+        .unwrap_or(LATEST)
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: caught by `given_an_interval_reaching_before_the_earliest_time_when_resolved_then_it_is_the_earliest`.

### e10: `earlier_by` leaves the time unchanged when the subtraction is out of range

```diff
--- a/crates/gotoes/src/query_options.rs
+++ b/crates/gotoes/src/query_options.rs
@@ -30,8 +30,7 @@ fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
 fn earlier_by(time: OffsetDateTime, interval: Duration) -> OffsetDateTime {
     time::Duration::try_from(interval)
         .ok()
-        .and_then(|interval| time.checked_sub(interval))
-        .unwrap_or(EARLIEST)
+        .map_or(EARLIEST, |interval| time.checked_sub(interval).unwrap_or(time))
 }
 
 /// Configures a query. At most one start selector may be set:
```

Result: caught by the same test.

### e08: `some` removed from `erasure`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -29,14 +29,6 @@ fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> R
     T::deserialize(deserializer)
 }
 
-/// Decodes an optional field that, when written, must hold a value: `null`
-/// is refused.
-fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
-    deserializer: D,
-) -> Result<Option<T>, D::Error> {
-    T::deserialize(deserializer).map(Some)
-}
-
 /// The metadata of an event.
 ///
 /// Decoding refuses JSON in which a field other than `erasure` or
@@ -63,7 +55,6 @@ pub struct EventMetadata {
     /// When the event may be erased; `None` for an event kept for ever.
     #[serde(
         default,
-        deserialize_with = "some",
         skip_serializing_if = "Option::is_none"
     )]
     pub erasure: Option<ErasureConfig>,
```

Result: caught by `event::tests::given_null_for_a_metadata_field_when_decoded_then_it_is_refused`.

### e09: `some` turns a decode error into an absent erasure

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -34,7 +34,7 @@ fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> R
 fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
     deserializer: D,
 ) -> Result<Option<T>, D::Error> {
-    T::deserialize(deserializer).map(Some)
+    Ok(T::deserialize(deserializer).ok())
 }
 
 /// The metadata of an event.
```

Result: caught by `given_null_for_a_metadata_field_when_decoded_then_it_is_refused` and `given_an_expiry_that_is_not_rfc_3339_when_decoded_then_it_is_refused`.
