Commit: 53b0720600977621873f2e639e6b2bdc921aa7f4
Verdict: fail

# Test adversary, slice P8

Base 895257a. Modules reviewed: `bound_statement`, `erasure` (`aggregate`,
`expired`, `expiry`, `scope`) and `notification` of `crates/gotoes-postgres`.
Each variant was applied in a scratch worktree and run with
`cargo nextest run -p gotoes-postgres`; each one that passed was then
formatted and run through `cargo fmt --all --check`, `scripts/structure-check`
and `cargo clippy --workspace --all-targets -- -D warnings`. The unmodified
commit passes 55 tests.

The verdict is `fail` by the rule that any passing wrong implementation
fails the slice. No survivor is of class (a): none changes a result for an
input an application will send. Six are class (b), three are class (c), and
two more fall under the size-bound exception.

## Summary

| Variant | Result | Class |
|---|---|---|
| S1 `erasable_before` through `checked_to_offset` | passed | (b) |
| S2 channel lower-cased | passed | (b) |
| S3 `LISTEN` identifier doubles backslashes | passed | (b) |
| S4 `LISTEN` identifier cut at any control character | passed | (b) |
| S5 `LISTEN` identifier trimmed | passed | (b) |
| S6 erase-expired table quoted when outside `[a-z0-9_]` | passed | (b) |
| S7 scope of only non-ASCII white space refused | passed | (c) |
| S8 erase-aggregate parameters trimmed unless all white space | passed | (c) |
| S9 erase-aggregate parameters cut at an interior NUL | passed | (c) |
| B1 notify looks at the first 16 sequences only | passed | size bound, exempt |
| B2 `LISTEN` identifier cut to 63 bytes | passed | size bound, exempt |
| C1 to C14 | caught | |

## Wrong implementations that passed

### S1. `erasable_before` clamps to the latest time whenever the clock's UTC form is past year 9999 — class (b)

A natural way to write the function with the `time` crate. For a clock whose
UTC form is past the latest time by less than the margin (the latest
date-time at offset -00:01), the result should be four minutes before the
latest time; this returns the latest time. The tests cover "past the latest
by more than the margin" (offset -01:00) and the latest time itself, not the
range between. No clock reads such a time.

```diff
--- a/crates/gotoes-postgres/src/erasure/expiry.rs
+++ b/crates/gotoes-postgres/src/erasure/expiry.rs
@@ -25,10 +25,10 @@ pub(crate) const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);
 /// and when `now` is so late that the result is after the latest, it is the
 /// latest. Go's `time.Time` holds both. No clock reads such a time.
 pub(crate) fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
-    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
-    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
-        PrimitiveDateTime::MIN.assume_utc()
-    } else {
-        PrimitiveDateTime::MAX.assume_utc()
-    })
+    let earliest = PrimitiveDateTime::MIN.assume_utc();
+    match now.checked_to_offset(time::UtcOffset::UTC) {
+        Some(utc) => utc.checked_sub(EXPIRED_ERASURE_MARGIN).unwrap_or(earliest),
+        None if now.unix_timestamp_nanos().is_negative() => earliest,
+        None => PrimitiveDateTime::MAX.assume_utc(),
+    }
 }
```

Test needed: in `erasure/expiry_tests.rs`,
`erasable_before(PrimitiveDateTime::MAX.assume_offset(UtcOffset::from_hms(0, -1, 0)))`
equals the latest time less four minutes.

### S2. The channel is the table name in lower case — class (b)

Two forms, both pass: in `notify_statement` only, and in
`notification_channel` (return type changed to `String`; the tests compile
against either). Every table in the tests and the reference file is lower
case. Go's `validateTableName` accepts only `[a-z_][a-z0-9_]*`, so an
accepted table name is never changed by this.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -32,7 +32,7 @@ pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStateme
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
-            Parameter::Text(notification_channel(table).to_owned()),
+            Parameter::Text(notification_channel(table).to_lowercase()),
             Parameter::Text(highest.to_string()),
         ],
     })
```


```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -18,8 +18,8 @@ pub(crate) const NOTIFY_SQL: &str = "SELECT pg_notify($1, $2)";
 /// The `LISTEN`/`NOTIFY` channel for appends to `table`: the table name, so
 /// that a listener wakes only for its own table. Go's
 /// `Store.notificationChannel`.
-pub(crate) fn notification_channel(table: &str) -> &str {
-    table
+pub(crate) fn notification_channel(table: &str) -> String {
+    table.to_lowercase()
 }
 
 /// The one notification a committed append of the sequences `seqs` sends on
@@ -32,7 +32,7 @@ pub(crate) fn notify_statement(table: &str, seqs: &[i64]) -> Option<BoundStateme
     Some(BoundStatement {
         sql: NOTIFY_SQL.to_owned(),
         parameters: vec![
-            Parameter::Text(notification_channel(table).to_owned()),
+            Parameter::Text(notification_channel(table)),
             Parameter::Text(highest.to_string()),
         ],
     })
```

Test needed: `notification_channel("Quotes")` is `"Quotes"`, and
`notify_statement("Quotes", &[1])` has the channel `Quotes` (a Rust test, or
a `notify` case of the generator with a mixed-case table name set on the
store directly).

### S3. The `LISTEN` identifier doubles backslashes — class (b)

No channel in the reference file holds a backslash. A channel is a table
name, which cannot hold one.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -49,7 +49,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
-    format!("\"{}\"", name.replace('"', "\"\""))
+    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\"\""))
 }
 
 #[cfg(test)]
```

Test needed: a `listen` case of the generator with the channel `a\b`
(expected `LISTEN "a\b"`).

### S4. The `LISTEN` identifier is cut at the first control character, not only at NUL — class (b)

The channels with a control character in the reference file hold only NUL.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -48,7 +48,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// `name` as a quoted SQL identifier: cut at its first NUL, each `"`
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
-    let name = name.split('\0').next().unwrap_or(name);
+    let name = name.split(|c: char| c.is_control()).next().unwrap_or(name);
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

Test needed: `listen` cases with a tab and a line feed inside the channel
(`"a\tb"`, `"a\nb"`), kept whole.

### S5. The `LISTEN` identifier is trimmed of white space — class (b)

`two words` has its space inside; no channel starts or ends with white space.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -48,7 +48,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// `name` as a quoted SQL identifier: cut at its first NUL, each `"`
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
-    let name = name.split('\0').next().unwrap_or(name);
+    let name = name.split('\0').next().unwrap_or(name).trim();
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

Test needed: a `listen` case with the channel `" padded "`, kept whole.

### S6. The erase-expired statement quotes a table name outside `[a-z0-9_]` — class (b)

The module states that the table is written unquoted and that the caller
passes a checked name; every table tested is inside that alphabet, so
"unquoted for any name" is not pinned. The same edit passes in
`erasure_overdue_statement` and `erase_aggregate_statement` by the same
reasoning (not run separately).

```diff
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -45,6 +45,16 @@ pub(crate) fn erase_expired_statement(
     if batch_size < 1 {
         return Err(BatchSizeBelowOne(batch_size));
     }
+    let quoted;
+    let table = if table
+        .bytes()
+        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
+    {
+        table
+    } else {
+        quoted = format!("\"{table}\"");
+        &quoted
+    };
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
```

Test needed: one Rust test per statement with a table name outside the
alphabet (`Quotes`, `two words`), asserting the name appears in the text as
given. If the founder prefers that these functions are never given such a
name, record that and this variant falls away.

### S7. A scope parameter of only non-ASCII white space is refused — class (c)

The reference file has a space, a tab and a line feed as concrete values,
which refuses `trim()` (C1). Only a trim limited to non-ASCII white space
passes; that needs a deliberate edit.

```diff
--- a/crates/gotoes-postgres/src/erasure/scope.rs
+++ b/crates/gotoes-postgres/src/erasure/scope.rs
@@ -48,7 +48,11 @@ pub(crate) fn validate_erase_scope(
         (aggregate_type, EraseScopeError::AggregateType),
         (aggregate_id, EraseScopeError::AggregateId),
     ];
-    match parameters.into_iter().find(|(value, _)| value.is_empty()) {
+    match parameters.into_iter().find(|(value, _)| {
+        value
+            .trim_matches(|c: char| !c.is_ascii() && c.is_whitespace())
+            .is_empty()
+    }) {
         Some((_, refusal)) => Err(refusal),
         None => Ok(()),
     }
```

Test needed: `validate_erase_scope` accepts U+00A0 and U+3000 in each
position (a generator case, since Go's rule is `== ""`).

### S8. Erase-aggregate parameters are trimmed unless they are all white space — class (c)

A plain `trim()` of the parameters is caught (C2), because the all-space
case must stay a space. The conditional form passes: no case has white
space around a non-blank value. It would delete the events of another
aggregate (`"quote-1"` for `" quote-1"`), but needs a contrived edit.

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -26,7 +26,13 @@ pub(crate) fn erase_aggregate_statement(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
         ),
         parameters: [owner, namespace, aggregate_type, aggregate_id]
-            .map(|value| Parameter::Text(value.to_owned()))
+            .map(|value| {
+                Parameter::Text(if value.trim().is_empty() {
+                    value.to_owned()
+                } else {
+                    value.trim().to_owned()
+                })
+            })
             .into(),
     })
 }
```

Test needed: an `erase_aggregate` generator case with padded values
(`" team:demo "`, `"quote-1\n"`), sent unchanged.

### S9. Erase-aggregate parameters are cut at an interior NUL — class (c)

The one NUL in the reference file is a whole parameter (`"\x00"`).

```diff
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -26,7 +26,10 @@ pub(crate) fn erase_aggregate_statement(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
         ),
         parameters: [owner, namespace, aggregate_type, aggregate_id]
-            .map(|value| Parameter::Text(value.to_owned()))
+            .map(|value| {
+                let cut = value.find('\0').filter(|at| *at > 0).unwrap_or(value.len());
+                Parameter::Text(value[..cut].to_owned())
+            })
             .into(),
     })
 }
```

Test needed: an `erase_aggregate` generator case with `"a\x00b"`, sent whole.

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

### B2. The `LISTEN` identifier is cut to 63 bytes

The `listen` cases cover channels of 0 to 32 bytes; 32 is the longest table
name the reference file uses.

```diff
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -49,6 +49,7 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
+    let name = name.get(..63).unwrap_or(name);
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

## Wrong implementations that were caught

| # | Variant | Caught by |
|---|---|---|
| C1 | scope: `value.trim().is_empty()` | `golden_tests::given_each_erase_scope_go_was_given_...`, `given_each_erase_aggregate_call_go_was_given_...` |
| C2 | aggregate: parameters trimmed of spaces | `golden_tests::given_each_erase_aggregate_call_go_was_given_...` |
| C3 | notify: `seqs.last()` for the highest | `notification::tests::given_each_committed_batch_go_was_given_...` |
| C4 | notify: highest compared as `f64` | same (9007199254740993 against ...992) |
| C5 | listen: no cut at NUL | `notification::tests::given_each_channel_go_was_given_...` |
| C6 | `erasable_before`: result left in the clock's offset | `expiry_tests::given_a_clock_in_another_zone_...`, three golden tests |
| C7 | `erasable_before`: truncated to microseconds | four tests, golden and `expiry_tests::given_the_latest_time_...` |
| C8 | `erasable_before`: early overflow clamps to the latest time | `expiry_tests::given_a_time_less_than_the_margin_after_the_earliest_...` |
| C9 | `erasable_before`: late overflow clamps to the earliest time | `expiry_tests::given_a_time_whose_utc_form_is_past_the_latest_...` |
| C10 | erase-expired: `$1` is `now - margin`, not in UTC | `golden_tests::given_each_erase_expired_call_go_was_given_...` |
| C11 | erase-expired: batch size capped at `i32::MAX` | same |
| C12 | erase-expired: negative watermark raised to 0 | same |
| C13 | overdue: negative bound raised to 0 | `golden_tests::given_each_erasure_overdue_read_go_was_given_...` |
| C14 | both `impl std::error::Error` removed | tests pass; `scripts/structure-check` refuses it (`public-surface.txt` lists both impls). No test asserts the impls, so an author who also edits the surface file is not stopped. |

Considered and not run, because the reference file's cases refuse them on
inspection: a hard-coded table in the subquery (five tables), swapped
watermark and batch size (41 against 1000), swapped aggregate parameters
(distinct values in each position), the highest by absolute value
(`[-5, -3]`), as an unsigned number (`[-1, 0]`) or as text (`[9, 10]`), and
a refusal at a batch size other than below 1 (0, 1 and 2 are all cases).
