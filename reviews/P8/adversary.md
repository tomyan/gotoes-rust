Commit: da8f284f54efef40e3d3a6c2639167f7e4ffb52a
Verdict: fail

# Test adversary, slice P8 (second review)

Base 895257a. Modules reviewed: `bound_statement`, `erasure` (`aggregate`,
`expired`, `expiry`, `scope`) and `notification` of `crates/gotoes-postgres`.
The first review was of 53b0720. Each variant was applied in a scratch
worktree, formatted with `cargo fmt --all`, and run with
`cargo nextest run -p gotoes-postgres`; each one that passed was then run
through `scripts/structure-check`,
`cargo clippy --workspace --all-targets --quiet -- -D warnings` and
`cargo doc --workspace --no-deps` with `-D warnings`, and counts as passed
only when all of those accept it. The unmodified commit passes 61 tests.

All nine variants that survived the first review (S1 to S9) are now caught,
and so is the 63-byte bound B2.

The verdict is `fail` only by the rule that any passing wrong implementation
fails the slice. No survivor is of class (a): none changes a result for an
input an application will send. Three are class (b) and four are class (c).
Three more fall under the size-bound exception.

The class (c) survivors are of a kind no finite test list ends: each
hard-codes a different treatment for one character or one formatting option
that no case uses. They are listed because the rule asks for them; the
caller decides whether they are worth a case each.

## Summary

| Variant | Result | Class |
|---|---|---|
| N1 `erasable_before` subtracts the margin in the clock's offset, then converts | passed | (b) |
| N4 erase-expired table name trimmed | passed | (b) |
| N5 no notification when the table name is empty | passed | (b) |
| N7 scope of only U+200B or U+FEFF refused | passed | (c) |
| N11 erase-aggregate table name cut at a NUL | passed | (c) |
| N12 `LISTEN` identifier loses U+FEFF | passed | (c) |
| N13 scope refusal text applies a format width to the parameter name | passed | (c) |
| B1 notify looks at the first 16 sequences only | passed | size bound, exempt |
| B3 `LISTEN` identifier cut to 255 bytes | passed | size bound, exempt |
| B4 erase-aggregate parameters cut to 64 characters | passed | size bound, exempt |
| S1 to S9, B2 (survivors of the first review) | caught | |
| N9, N10, N14 and C1 to C14 | caught | |

## Wrong implementations that passed

### N1. `erasable_before` subtracts the margin from the clock's local date-time, then converts to UTC — class (b)

A natural way to write the function with the `time` crate
(`checked_sub`, then `checked_to_offset`). `OffsetDateTime::checked_sub`
fails when the local date-time leaves the years -9999 to 9999, so for a
clock whose local form is within the margin of the earliest date-time, at an
offset west of UTC, this returns the earliest time where the exact result is
in range. For `-9999-01-01T00:02:00-01:00` the result should be
`-9999-01-01T00:57:00Z`; this returns `-9999-01-01T00:00:00Z` (confirmed
with a probe test: it passes on the commit and fails on this variant). The
tests at the early end use UTC and offset +14:00 only. No clock reads such a
time.

```diff
--- a/crates/gotoes-postgres/src/erasure/expiry.rs
+++ b/crates/gotoes-postgres/src/erasure/expiry.rs
@@ -25,10 +25,11 @@ pub(crate) const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);
 /// and when `now` is so late that the result is after the latest, it is the
 /// latest. Go's `time.Time` holds both. No clock reads such a time.
 pub(crate) fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
-    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
-    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
-        PrimitiveDateTime::MIN.assume_utc()
-    } else {
-        PrimitiveDateTime::MAX.assume_utc()
-    })
+    now.checked_sub(EXPIRED_ERASURE_MARGIN)
+        .and_then(|bound| bound.checked_to_offset(time::UtcOffset::UTC))
+        .unwrap_or(if now.unix_timestamp_nanos().is_negative() {
+            PrimitiveDateTime::MIN.assume_utc()
+        } else {
+            PrimitiveDateTime::MAX.assume_utc()
+        })
 }
```

Test needed: in `erasure/expiry_tests.rs`,
`erasable_before((PrimitiveDateTime::MIN + Duration::minutes(2)).assume_offset(UtcOffset::from_hms(-1, 0, 0)))`
equals the earliest time plus 57 minutes, in UTC.

### N4. The erase-expired statement trims the table name — class (b)

The tables of the reference file now include `Quotes`, `two words` and
`quo"te`, which refuse quoting and case changes (S6). None starts or ends
with white space. The same edit passes in `erasure_overdue_statement` and
`erase_aggregate_statement` by the same reasoning (not run separately). The
table-name check refuses such a name, so no store sends one.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -45,6 +45,7 @@ pub(crate) fn erase_expired_statement(
     if batch_size < 1 {
         return Err(BatchSizeBelowOne(batch_size));
     }
+    let table = table.trim();
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
```

Test needed: a table named `" events "` in the generator's table list (it
then reaches `erase_expired`, `erasure_overdue`, `erase_aggregate`, `notify`
and `listen`), written into the text as given.

### N5. No notification when the table name is empty — class (b)

Every `notify` case has a table name of at least one byte. Go's
`notifyCommitted` returns early only for no sequences. No store is on a
table with an empty name.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -28,6 +28,9 @@ pub(crate) fn notification_channel(table: &str) -> &str {
 /// notification, not ten. `None` when `seqs` is empty: nothing is sent.
 /// The statement of Go's `notifyCommitted`.
 pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStatement> {
+    if table.is_empty() {
+        return None;
+    }
     let highest = seqs.iter().max()?;
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
```

Test needed: `notify_statement("", &[1])` is the statement with the channel
`""` and the payload `1` (a Rust test, as for the capitals; or a `notify`
case of the generator with the table name set on the store directly).

### N7. A scope parameter of only U+200B or U+FEFF is refused — class (c)

The reference file now has U+00A0, U+3000, U+2003, CR, VT and FF in each
position, which refuses every white-space trim (S7 is caught). The
zero-width characters are not white space and no case holds one.

```diff
--- a/crates/gotoes-postgres/src/erasure/scope.rs
+++ b/crates/gotoes-postgres/src/erasure/scope.rs
@@ -48,7 +48,10 @@ pub(crate) fn validate_erase_scope(
         (aggregate_type, EraseScopeError::AggregateType),
         (aggregate_id, EraseScopeError::AggregateId),
     ];
-    match parameters.into_iter().find(|(value, _)| value.is_empty()) {
+    match parameters
+        .into_iter()
+        .find(|(value, _)| value.chars().all(|c| c == '\u{200B}' || c == '\u{FEFF}'))
+    {
         Some((_, refusal)) => Err(refusal),
         None => Ok(()),
     }
```

Test needed: `erase_aggregate` generator cases with U+200B and U+FEFF as a
whole parameter, accepted and sent unchanged.

### N11. The erase-aggregate statement cuts the table name at a NUL — class (c)

No table in the reference file holds a NUL. The edit copies what
`quote_identifier` does to a channel.

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -21,6 +21,7 @@ pub(crate) fn erase_aggregate_statement(
     aggregate_id: &str,
 ) -> Result<BoundStatement, EraseScopeError> {
     validate_erase_scope(owner, namespace, aggregate_type, aggregate_id)?;
+    let table = table.split('\0').next().unwrap_or(table);
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
```

Test needed: a table name holding a NUL (`"ev\x00ents"`) in the generator's
table list, written into the text whole. N4's test and this one could be one
table.

### N12. The `LISTEN` identifier loses U+FEFF — class (c)

The `listen` cases now hold backslashes, control characters, padding and
U+00A0 (S3, S4 and S5 are caught). None holds U+FEFF.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -49,7 +49,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
-    format!("\"{}\"", name.replace('"', "\"\""))
+    format!("\"{}\"", name.replace('"', "\"\"").replace('\u{feff}', ""))
 }
 
 #[cfg(test)]
```

Test needed: a `listen` case with the channel `"\ufeffbom"`, kept whole.

### N13. The scope refusal's text applies a format width to the parameter name — class (c)

`to_string()` and `{}` give Go's text. `format!("{:>40}", error)` gives
the text unpadded on the commit and pads the parameter name inside the
sentence on this variant. No test formats a refusal with a width or
precision, and nothing in the crate does.

```diff
--- a/crates/gotoes-postgres/src/erasure/scope.rs
+++ b/crates/gotoes-postgres/src/erasure/scope.rs
@@ -25,7 +25,9 @@ impl fmt::Display for EraseScopeError {
             Self::AggregateType => "aggregate type",
             Self::AggregateId => "aggregate ID",
         };
-        write!(f, "erase {parameter} is required")
+        f.write_str("erase ")?;
+        f.pad(parameter)?;
+        f.write_str(" is required")
     }
 }
 
```

Test needed: `format!("{:>40}", EraseScopeError::Owner)` and
`format!("{:.3}", ...)` equal `to_string()`, if the founder wants the
`Display` flags pinned. The same holds for `BatchSizeBelowOne`.

## Bounds beyond every size the tests use (exempt)

### B1. Only the first 16 sequences are considered for the highest

The `notify` cases cover 0, 1, 2, 3, 4 and 10 sequences, with the highest in
first, middle and last position: a range of sizes.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -28,7 +28,7 @@ pub(crate) fn notification_channel(table: &str) -> &str {
 /// notification, not ten. `None` when `seqs` is empty: nothing is sent.
 /// The statement of Go's `notifyCommitted`.
 pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStatement> {
-    let highest = seqs.iter().max()?;
+    let highest = seqs.iter().take(16).max()?;
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
```

### B3. The `LISTEN` identifier is cut to 255 bytes

The `listen` cases now cover channels of 0 to 200 bytes, including 63 and
64 (the first review's 63-byte cut, B2, is caught by
`notification::tests::given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends`).

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -49,6 +49,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
+    let name = name.get(..255).unwrap_or(name);
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

### B4. Erase-aggregate parameters are cut to 64 characters

The `erase_aggregate` cases have parameters of 1 to 11 characters.

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -26,7 +26,13 @@ pub(crate) fn erase_aggregate_statement(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
         ),
         parameters: [owner, namespace, aggregate_type, aggregate_id]
-            .map(|value| Parameter::Text(value.to_owned()))
+            .map(|value| {
+                let end = value
+                    .char_indices()
+                    .nth(64)
+                    .map_or(value.len(), |(at, _)| at);
+                Parameter::Text(value[..end].to_owned())
+            })
             .into(),
     })
 }
```

## The first review's survivors, run again

| # | Variant | Caught by |
|---|---|---|
| S1 | `erasable_before` through `checked_to_offset`, latest time whenever the UTC form is past year 9999 | `erasure::expiry_tests::given_a_time_whose_utc_form_is_past_the_latest_by_less_than_the_margin_then_the_result_is_exact` |
| S2 | channel lower-cased, in `notify_statement` and in `notification_channel` | `notification::tests::given_a_table_name_with_capitals_then_the_channel_and_the_notification_keep_them`, `given_each_committed_batch_go_was_given_...`, `given_each_table_go_was_given_then_its_channel_is_gos` |
| S3 | `LISTEN` identifier doubles backslashes | `notification::tests::given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` |
| S4 | `LISTEN` identifier cut at any control character | same |
| S5 | `LISTEN` identifier trimmed | same |
| S6 | erase-expired table quoted when outside `[a-z0-9_]` | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos` |
| S7 | scope of only non-ASCII white space refused | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...`, `given_each_erase_scope_go_was_given_...` |
| S8 | erase-aggregate parameters trimmed unless all white space | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...` |
| S9 | erase-aggregate parameters cut at an interior NUL | same |
| B2 | `LISTEN` identifier cut to 63 bytes | `notification::tests::given_each_channel_go_was_given_...` |

## Other wrong implementations that were caught

| # | Variant | Caught by |
|---|---|---|
| N9 | the refusal holds the batch size raised to `i64::MIN + 1` | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...` |
| N10 | overdue: the bound lowered to `i64::MAX - 1` | `erasure::golden_tests::given_each_erasure_overdue_read_go_was_given_...` |
| N14 | the batch-size refusal's text clamps the number to `-i64::MAX` | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...` |
| C1 to C13 | the first review's caught variants (not run again; the cases that caught them are all still in the reference file, which only grew) | as in the first review |
| C14 | both `impl std::error::Error` removed | now also by a test: `erasure::expired_tests::given_the_refusals_then_each_is_an_error` does not compile without them, as well as `scripts/structure-check` |

Considered and not run, because the cases refuse them on inspection: the
highest taken from the first and last sequence only (`[2, 3, 1]`), the
timestamp cut to microseconds (clock readings with nine fractional digits
reach all three statements), a case change of an erase-aggregate parameter
(`Team:Demo`), a table name lower-cased (`Quotes`), and the first-review
list (hard-coded table in the subquery, swapped parameters, the highest by
absolute value, as unsigned or as text, a refusal at a batch size other than
below 1).

Two variants were written and dropped because they are not wrong: choosing
the clamp by `now.year()` in place of the sign of the instant (the two agree
wherever the result is out of range), and S1 with the exact computation
added to its late branch.
