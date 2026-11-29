Commit: f4ef155922755cda9c0226f354dd559b968b7e62
Verdict: fail

# Test adversary, slice P8 (third review)

Base 895257a. Modules reviewed: `bound_statement`, `erasure` (`aggregate`,
`expired`, `expiry`, `scope`) and `notification` of `crates/gotoes-postgres`.
The first review was of 53b0720 and the second of da8f284. Each variant was
applied in a scratch worktree, formatted with `cargo fmt --all`, and run
with `cargo nextest run -p gotoes-postgres`; each one that passed was then
run through `scripts/structure-check`,
`cargo clippy --workspace --all-targets --quiet -- -D warnings` and
`cargo doc --workspace --no-deps` with `-D warnings`, and counts as passed
only when all of those accept it. The unmodified commit passes 106 tests in
that crate.

All seven non-exempt survivors of the second review (N1, N4, N5, N7, N11,
N12, N13) are now caught, and so are its three exempt bounds at the sizes
they had (B1 at 16 sequences, B3 at 255 bytes, B4 at 64 characters).

The verdict is `fail` only by the rule that any passing wrong implementation
fails the slice. No survivor is of class (a): I found no wrong
implementation that changes a result for a table, clock reading, watermark,
batch size, sequence list or scope an application will send, apart from one
contrived edit (A10) that drops characters outside the Basic Multilingual
Plane. Two survivors are class (b) and five are class (c). Five more fall
under the size-bound exception.

As in the second review, the class (b) and (c) survivors are of a kind no
finite list of cases ends: each treats one character, one character range
or one combination of arguments that no case holds differently. Two of them
point at a whole dimension no case covers, not one character, and one case
each closes it: no string in the reference file holds a character of four
UTF-8 bytes (A10), and no clock reading has an offset with seconds (A7).

## Summary

| Variant | Result | Class |
|---|---|---|
| A3 erase-expired table name loses `;` | passed | (b) |
| A4 erase-aggregate table name loses a schema qualifier (`public.`) | passed | (b) |
| A5 scope of only U+1680 refused | passed | (c) |
| A6 `LISTEN` identifier loses U+00AD | passed | (c) |
| A7 `erasable_before` adds the seconds of the clock's offset | passed | (c) |
| A10 erase-aggregate parameters lose characters of four UTF-8 bytes | passed | (c) |
| A15 erase-expired refuses a batch size over 1,000 when the watermark is `i64::MIN` | passed | (c) |
| B5 notify looks at the first 4,096 sequences only | passed | size bound, exempt |
| B6 `LISTEN` identifier cut to 65,535 bytes | passed | size bound, exempt |
| B7 erase-aggregate parameters cut to 65,536 characters | passed | size bound, exempt |
| B8 notify channel cut to 63 bytes | passed | size bound, exempt |
| B9 erase-expired table name cut to 63 bytes | passed | size bound, exempt |
| N1, N4, N5, N7, N11, N12, N13, B1, B3, B4 (survivors of the second review) | caught | |
| A8, A9, A13, A14 | caught | |

## Wrong implementations that passed

### A3. The erase-expired statement removes `;` from the table name — class (b)

An author who distrusts a name written into SQL unquoted could add this.
The tables of the reference file hold a space, a tab, a line feed, a `"`,
a NUL, U+FEFF and capitals; none holds `;`. The same edit passes in
`erasure_overdue_statement` and `erase_aggregate_statement` by the same
reasoning (not run separately). The table-name check refuses such a name,
so no store sends one.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -45,6 +45,7 @@ pub(crate) fn erase_expired_statement(
     if batch_size < 1 {
         return Err(BatchSizeBelowOne(batch_size));
     }
+    let table = table.replace(';', "");
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
```

Test needed: a table named `ev;ents` in the generator's table list (it then
reaches `erase_expired`, `erasure_overdue`, `erase_aggregate`, `notify` and
`listen`), written into the text as given.

### A4. The erase-aggregate statement drops everything up to the last `.` of the table name — class (b)

Go writes a schema-qualified name as given. No table in the reference file
holds a `.`. The same edit passes in the two statements of `expired.rs` by
the same reasoning (not run separately). The table-name check refuses a
`.`, so no store sends one.

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -21,6 +21,7 @@ pub(crate) fn erase_aggregate_statement(
     aggregate_id: &str,
 ) -> Result<BoundStatement, EraseScopeError> {
     validate_erase_scope(owner, namespace, aggregate_type, aggregate_id)?;
+    let table = table.rsplit('.').next().unwrap_or(table);
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
```

Test needed: a table named `public.events` in the generator's table list,
written into the text whole. A3's test and this one could be one table
(`public.ev;ents`).

### A5. A scope parameter of only U+1680 is refused — class (c)

The reference file has, as a whole parameter in each position, the space,
tab, LF, CR, VT, FF, NUL, U+0085, U+00A0, U+2003, U+2028, U+3000, U+200B
and U+FEFF, which refuses every trim (`str::trim` would be caught by any of
them). U+1680 (and U+2029, U+202F, U+205F, U+2000 to U+200A except U+2003)
are white space that no case holds, so only an edit that names one of them
passes.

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
+        .find(|(value, _)| value.chars().all(|c| c == '\u{1680}'))
+    {
         Some((_, refusal)) => Err(refusal),
         None => Ok(()),
     }
```

Test needed: none that ends the family; an `erase_aggregate` case with
U+1680 as a whole parameter refuses this one.

### A6. The `LISTEN` identifier loses U+00AD — class (c)

The `listen` cases hold backslashes, C0 control characters, DEL, padding,
U+00A0, U+200B, U+2028 and U+FEFF at both ends. None holds a soft hyphen.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -43,7 +43,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
-    format!("\"{}\"", name.replace('"', "\"\""))
+    format!("\"{}\"", name.replace('"', "\"\"").replace('\u{ad}', ""))
 }
 
 #[cfg(test)]
```

Test needed: none that ends the family; a `listen` case with the channel
`"soft\u00adhyphen"` refuses this one.

### A7. `erasable_before` adds the seconds of the clock's offset — class (c)

Every clock reading in the reference file and in `expiry_tests.rs` has an
offset of whole minutes (the reference file writes RFC 3339, which holds no
other). For a clock at offset +00:00:30 this returns an instant 30 seconds
late. Go's `time.Time` and `OffsetDateTime` both hold such offsets; only a
zone's local mean time before standard time has one, so no clock reads it.

```diff
--- a/crates/gotoes-postgres/src/erasure/expiry.rs
+++ b/crates/gotoes-postgres/src/erasure/expiry.rs
@@ -25,7 +25,9 @@ pub(crate) const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);
 /// and when `now` is so late that the result is after the latest, it is the
 /// latest. Go's `time.Time` holds both. No clock reads such a time.
 pub(crate) fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
-    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
+    let instant = now.unix_timestamp_nanos()
+        + i128::from(now.offset().seconds_past_minute()) * 1_000_000_000
+        - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
     OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
         PrimitiveDateTime::MIN.assume_utc()
     } else {
```

Test needed: in `erasure/expiry_tests.rs`, `erasable_before` of
`from_unix_timestamp(1_795_947_330)` moved to the offset
`UtcOffset::from_hms(0, 0, 30)` has the Unix time `1_795_947_030`.

### A10. Erase-aggregate parameters lose every character of four UTF-8 bytes — class (c)

No string in `golden/postgres_erasure.json` holds a character above
U+FFFF: the non-ASCII characters are `ü`, `ï`, `ö`, U+0085, U+00A0, U+2003,
U+200B, U+2028, U+3000 and U+FEFF, of two or three bytes each. An
application can send an owner or aggregate ID with such a character, but
only a deliberate edit treats them differently in Rust, where a `&str` is
copied whole.

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -26,7 +26,7 @@ pub(crate) fn erase_aggregate_statement(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
         ),
         parameters: [owner, namespace, aggregate_type, aggregate_id]
-            .map(|value| Parameter::Text(value.to_owned()))
+            .map(|value| Parameter::Text(value.chars().filter(|c| c.len_utf8() < 4).collect()))
             .into(),
     })
 }
```

Test needed: an `erase_aggregate` generator case whose parameters hold a
character above U+FFFF (for example owner `"team:\U0001F69A"`), sent
unchanged; a `listen` channel and a table with one would cover the other
statements.

### A15. Erase-expired refuses a batch size over 1,000 when the watermark is `i64::MIN` — class (c)

The `erase_expired` cases vary the watermark at batch size 1,000 and the
batch size at watermark 41; the two extremes never meet. Only an edit that
names the untested combination passes. No store has a negative watermark.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -42,7 +42,7 @@ pub(crate) fn erase_expired_statement(
     watermark: i64,
     batch_size: i64,
 ) -> Result<BoundStatement, BatchSizeBelowOne> {
-    if batch_size < 1 {
+    if batch_size < 1 || watermark < i64::MIN + 1 && batch_size > 1000 {
         return Err(BatchSizeBelowOne(batch_size));
     }
     Ok(BoundStatement {
```

Test needed: `erase_expired` generator cases at the corners
(`i64::MIN`, `i64::MAX`), (`i64::MAX`, `i64::MAX`), (`i64::MIN`, 1) and
(`i64::MAX`, 1) of watermark and batch size.

## Bounds beyond every size the tests use (exempt)

Each has a test over a range of sizes.

### B5. Only the first 4,096 sequences are considered for the highest

The `notify` cases cover 0, 1, 2, 3, 4, 10, 16, 17, 100 and 1,000
sequences, with the highest first, in the middle and last. The second
review's bound of 16 (B1) is caught.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -22,7 +22,7 @@ pub(crate) const NOTIFY_SQL: &str = "SELECT pg_notify($1, $2)";
 /// notification, not ten. `None` when `seqs` is empty: nothing is sent.
 /// The statement of Go's `notifyCommitted`.
 pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStatement> {
-    let highest = seqs.iter().max()?;
+    let highest = seqs.iter().take(4096).max()?;
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
```

### B6. The `LISTEN` identifier is cut to 65,535 bytes

The `listen` cases cover channels of 0 to 5,000 bytes, including 63, 64,
255 and 256. The second review's bound of 255 (B3) is caught.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -43,6 +43,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
+    let name = name.get(..65535).unwrap_or(name);
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

### B7. Erase-aggregate parameters are cut to 65,536 characters

The `erase_aggregate` cases have parameters of 0 to 11, 64, 65, 255, 256,
1,000, 3,000 and 4,096 characters. The second review's bound of 64 (B4) is
caught.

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
+                    .nth(65536)
+                    .map_or(value.len(), |(at, _)| at);
+                Parameter::Text(value[..end].to_owned())
+            })
             .into(),
     })
 }
```

### B8. The notify channel is cut to 63 bytes

The `notify` cases have table names of 0, 1, 6, 8, 9, 19 and 32 bytes. 63
is PostgreSQL's limit on an identifier, so an author could choose it; the
table-name check accepts no name that long (its derived names would be over
63 bytes), so no store reaches the cut.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -26,7 +26,12 @@ pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStateme
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
-            Parameter::Text(notification_channel(table).to_owned()),
+            Parameter::Text(
+                notification_channel(table)
+                    .get(..63)
+                    .unwrap_or(notification_channel(table))
+                    .to_owned(),
+            ),
             Parameter::Text(highest.to_string()),
         ],
     })
```

### B9. The erase-expired table name is cut to 63 bytes

The tables of the reference file are 0 to 32 bytes. The same edit passes in
`erasure_overdue_statement` and `erase_aggregate_statement` by the same
reasoning (not run separately). A table of 64 bytes in the generator's
table list would refuse B8 and B9 at this size, if the founder wants the
number 63 pinned.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -45,6 +45,7 @@ pub(crate) fn erase_expired_statement(
     if batch_size < 1 {
         return Err(BatchSizeBelowOne(batch_size));
     }
+    let table = table.get(..63).unwrap_or(table);
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
```

## The second review's survivors, run again

| # | Variant | Caught by |
|---|---|---|
| N1 | `erasable_before` subtracts the margin in the clock's offset, then converts | `erasure::expiry_tests::given_a_time_near_the_earliest_at_an_offset_west_of_utc_then_the_result_is_exact` |
| N4 | erase-expired table name trimmed | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos` |
| N5 | no notification when the table name is empty | `notification::tests::given_an_empty_table_name_then_the_notification_is_still_built`, `given_each_committed_batch_go_was_given_then_the_notification_or_its_absence_is_gos` |
| N7 | scope of only U+200B or U+FEFF refused | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...`, `given_each_erase_scope_go_was_given_...` |
| N11 | erase-aggregate table name cut at a NUL | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...` |
| N12 | `LISTEN` identifier loses U+FEFF | `notification::tests::given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` |
| N13 | scope refusal text applies a format width to the parameter name | `erasure::expired_tests::given_a_format_width_or_precision_then_the_refusal_texts_are_unchanged` |
| B1 | notify looks at the first 16 sequences only | `notification::tests::given_each_committed_batch_go_was_given_...` |
| B3 | `LISTEN` identifier cut to 255 bytes | `notification::tests::given_each_channel_go_was_given_...` |
| B4 | erase-aggregate parameters cut to 64 characters | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...` |

## Other wrong implementations that were caught

### A8. The batch-size refusal formats the number with the caller's formatter

Caught by `erasure::expired_tests::given_a_format_width_or_precision_then_the_refusal_texts_are_unchanged`.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -21,7 +21,9 @@ pub(crate) struct BatchSizeBelowOne(pub(crate) i64);
 
 impl fmt::Display for BatchSizeBelowOne {
     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
-        write!(f, "erase expired events: batch size {} is below 1", self.0)
+        f.write_str("erase expired events: batch size ")?;
+        fmt::Display::fmt(&self.0, f)?;
+        f.write_str(" is below 1")
     }
 }
 
```

### A9. The highest sequence is found by folding from 0

Caught by `notification::tests::given_each_committed_batch_go_was_given_then_the_notification_or_its_absence_is_gos` (`[-1]`, `[-5, -3]`).

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -22,7 +22,10 @@ pub(crate) const NOTIFY_SQL: &str = "SELECT pg_notify($1, $2)";
 /// notification, not ten. `None` when `seqs` is empty: nothing is sent.
 /// The statement of Go's `notifyCommitted`.
 pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStatement> {
-    let highest = seqs.iter().max()?;
+    if seqs.is_empty() {
+        return None;
+    }
+    let highest = seqs.iter().copied().fold(0, i64::max);
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
```

### A13. The payload is the highest sequence without its sign

Caught by the same test.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -27,7 +27,7 @@ pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStateme
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
             Parameter::Text(notification_channel(table).to_owned()),
-            Parameter::Text(highest.to_string()),
+            Parameter::Text(highest.unsigned_abs().to_string()),
         ],
     })
 }
```

### A14. The overdue statement's instant is left in the clock's offset

Caught by `erasure::golden_tests::given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`.

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -74,7 +74,7 @@ pub(crate) fn erasure_overdue_statement(
             "\n\t\tSELECT min(erasure_expires_at) FROM {table}\n\t\tWHERE erasure_expires_at IS NOT NULL\n\t\tAND erasure_expires_at < $1\n\t\tAND seq <= $2"
         ),
         parameters: vec![
-            Parameter::Timestamp(erasable_before(now)),
+            Parameter::Timestamp(now - super::expiry::EXPIRED_ERASURE_MARGIN),
             Parameter::BigInt(bound),
         ],
     }
```

The variants the first two reviews caught (S1 to S9, B2, N9, N10, N14, C1
to C14) were not run again: the cases and tests that caught them are all
still present, and the reference file only grew.

Considered and not run, because the cases refuse them on inspection: the
margin subtracted in whole seconds or in `i64` nanoseconds (clock readings
with nine fractional digits, and in the years 1 and 9999), the watermark
raised to 0 or the batch size capped at 1,000 (`-1`, `i64::MIN`, 1,001 and
`i64::MAX` are cases), the notify channel trimmed or cut at a NUL
(`" events "` and `"nul\x00name"` are notify tables), the payload or a
sequence bound sent as another parameter type (the generator's form names
the Go type), a `LISTEN` identifier quoted only when it needs it
(`LISTEN "events"`), and only the first `"` doubled (`a"b"c`).

One variant was written and dropped because it is not wrong: choosing the
clamp in `erasable_before` by `now.year() < 1970` in place of the sign of
the instant (the two agree wherever the result is out of range).
