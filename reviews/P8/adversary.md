Commit: 6fce5f46db6149095ac8a4e698472af3ce2b3694
Verdict: pass

# Test adversary, slice P8 (fourth review)

Base 57425ef61da747d931b653d44cd0ca99e102169a (slice P1's reviewed head).
Modules reviewed: `bound_statement`, `erasure` (`aggregate`, `expired`,
`expiry`, `scope`) and `notification` of `crates/gotoes-postgres`. The
third review was of f4ef155. Each variant was applied in a scratch worktree
at 6fce5f4, formatted with `cargo fmt --all`, and run with
`timeout 200 cargo nextest run -p gotoes-postgres` (CARGO_TARGET_DIR
unset). The unmodified commit passes 117 tests in that crate.

All seven non-exempt survivors of the third review (A3, A4, A5, A6, A7,
A10, A15) are now caught, and so are its bounds B8 and B9 at the sizes they
had. No wrong implementation of class (a) or (b) passed. Three class (c)
variants and four size-bound variants passed; they are listed below and do
not fail the slice.

## Summary

| Variant | Result | Class |
|---|---|---|
| R-A3 erase-expired table name loses `;` | caught | |
| R-A4 erase-aggregate table name cut at its last `.` | caught | |
| R-A5 scope of only U+1680 refused | caught | |
| R-A6 `LISTEN` identifier loses U+00AD | caught | |
| R-A7 `erasable_before` adds the seconds of the clock's offset | caught | |
| R-A10 erase-aggregate parameters lose characters of four UTF-8 bytes | caught | |
| R-A15 erase-expired refuses a batch size over 1,000 at watermark `i64::MIN` | caught | |
| R-B8 notify channel cut to 63 bytes | caught | |
| R-B9 erase-expired table name cut to 63 bytes | caught | |
| F1 highest sequence found through `f64` | caught | |
| F2 highest sequence compared as `u64` | caught | |
| F3 erasable instant truncated to microseconds (PostgreSQL's precision) | caught | |
| F4 `checked_sub`/`checked_to_offset`, clamped to the earliest time only | caught | |
| F5 `to_offset(UTC).saturating_sub(margin)` | caught | |
| F7 batch size capped at 1,000 | caught | |
| F8 watermark raised to 0 | caught | |
| F9 overdue bound raised to 0 | caught | |
| F10 erase-expired reads the clock itself, ignoring `now` | caught | |
| F11 erase-aggregate parameters cut at the first NUL (as `QuoteIdentifier` does) | caught | |
| F12 scope parameter refused when it trims to empty | caught | |
| F19 `unix_timestamp_nanos` narrowed to `i64` | caught | |
| C4 erase-expired refuses batch sizes 2 to 1,000 at a watermark over 1,000 | caught | |
| C1 `LISTEN` identifier loses U+2029 | passed | (c) |
| C2 scope of only U+2029 refused | passed | (c) |
| C4b erase-expired refuses batch sizes 2 to 999 at a watermark over 1,000 | passed | (c) |
| B5 notify looks at the first 4,096 sequences only | passed | size bound, exempt |
| B6 `LISTEN` identifier cut to 65,535 bytes | passed | size bound, exempt |
| B7 erase-aggregate parameters cut to 65,536 characters | passed | size bound, exempt |
| B10 erase-expired table name cut to 1,024 bytes | passed | size bound, exempt |
| F6 margin subtracted in whole seconds, nanoseconds put back | passed | not wrong |

## Wrong implementations that passed

None of class (a) or (b).

## Class (c) variants that passed (do not fail the slice)

Each needs an edit that names a character or a range of values no case
holds. They belong to two families the third review named; the commit
closed the members it listed (U+1680, U+00AD, characters above U+FFFF, the
corners of watermark and batch size) and the next member of each family
passes. For each family one test refuses all of it, not one more example.

### C1. The `LISTEN` identifier loses U+2029 — class (c)

The `listen` cases now hold U+00AD, U+1680, U+2028, U+200B, U+FEFF, U+00A0
and a character above U+FFFF; none holds U+2029 (nor U+2000 to U+200A,
U+202F, U+205F or format characters such as U+2060).

```diff
diff --git a/crates/gotoes-postgres/src/notification.rs b/crates/gotoes-postgres/src/notification.rs
--- a/crates/gotoes-postgres/src/notification.rs
+++ b/crates/gotoes-postgres/src/notification.rs
@@ -43,6 +43,8 @@ pub(crate) fn listen_statement(channel: &str) -> String {
 /// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
 fn quote_identifier(name: &str) -> String {
     let name = name.split('\0').next().unwrap_or(name);
+    let name = name.replace('\u{2029}', "");
+    let name = name.as_str();
     format!("\"{}\"", name.replace('"', "\"\""))
 }
 
```

Test that refuses the family: in `notification/tests.rs`, for every
`char` from `'\u{1}'` to `char::MAX` other than `"`, `listen_statement`
of `format!("a{c}b")` is `format!("LISTEN \"a{c}b\"")`. That is lib/pq's
rule for every character but NUL and `"`, which the reference cases already
pin; about 1.1 million calls, well under a second. The same loop over
`erase_aggregate_statement` (each parameter `format!("a{c}b")`, sent
unchanged) and over the table name of the three statements and
`notify_statement` refuses every one-character drop or replacement in
those too (the A3/A10 family).

### C2. A scope parameter of only U+2029 is refused — class (c)

The reference file has, as a whole parameter in each position, the space,
tab, LF, CR, VT, FF, NUL, U+0085, U+00A0, U+2003, U+2028, U+3000, U+200B,
U+FEFF, U+1680, U+00AD and U+1F600. U+2029 is not among them.

```diff
diff --git a/crates/gotoes-postgres/src/erasure/scope.rs b/crates/gotoes-postgres/src/erasure/scope.rs
--- a/crates/gotoes-postgres/src/erasure/scope.rs
+++ b/crates/gotoes-postgres/src/erasure/scope.rs
@@ -48,7 +48,11 @@ pub(crate) fn validate_erase_scope(
         (aggregate_type, EraseScopeError::AggregateType),
         (aggregate_id, EraseScopeError::AggregateId),
     ];
-    match parameters.into_iter().find(|(value, _)| value.is_empty()) {
+    match parameters.into_iter().find(|(value, _)| {
+        value
+            .chars()
+            .all(|c| c == char::from_u32(0x2029).unwrap_or_default())
+    }) {
         Some((_, refusal)) => Err(refusal),
         None => Ok(()),
     }
```

Test that refuses the family: in `erasure/aggregate_tests.rs`, for every
`char` `c` (including NUL), `validate_erase_scope` accepts `c.to_string()`
in each of the four positions. Only the empty string is refused; one loop
states that for every one-character value.

### C4b. Erase-expired refuses batch sizes 2 to 999 when the watermark is over 1,000 — class (c)

The new cases pair the watermarks `i64::MIN`, -1, 0 and `i64::MAX` with the
batch sizes `i64::MIN`, 0, 1, 1,001 and `i64::MAX`; the batch sizes 2 to
999 meet only the watermark 41, and 1,000 meets the watermarks `i64::MIN`,
-1, 0, 1, 41, 1,000 and `i64::MAX`. The variant C4, which also took in
1,000, is caught by the case (`i64::MAX`, 1,000).

```diff
diff --git a/crates/gotoes-postgres/src/erasure/expired.rs b/crates/gotoes-postgres/src/erasure/expired.rs
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -42,7 +42,7 @@ pub(crate) fn erase_expired_statement(
     watermark: i64,
     batch_size: i64,
 ) -> Result<BoundStatement, BatchSizeBelowOne> {
-    if batch_size < 1 {
+    if batch_size < 1 || (watermark > 1000 && (2..=999).contains(&batch_size)) {
         return Err(BatchSizeBelowOne(batch_size));
     }
     Ok(BoundStatement {
```

Test that refuses the family: in `erasure/expired_tests.rs`, over the
product of a list of watermarks (`i64::MIN`, -1000, -1, 0, 1, 41, 1000,
`i64::MAX`) and batch sizes (`i64::MIN`, -1, 0, 1, 2, 999, 1000, 1001,
`i64::MAX`), the call is refused exactly when the batch size is below 1,
and otherwise `$2` is the watermark and `$3` the batch size. The rule is
one comparison, so the product states it for every combination the store
can reach; the Go generator need not repeat it.

## Bounds beyond every size the tests use (exempt)

Each has a test over a range of sizes: sequences 0 to 1,000 per batch;
`LISTEN` channels of 0 to 5,000 bytes; scope parameters of 0 to 4,096
characters; table names of 0, 1, 6, 8, 9, 19, 32, 64 and 300 bytes.

### B5. Only the first 4,096 sequences are considered for the highest

```diff
diff --git a/crates/gotoes-postgres/src/notification.rs b/crates/gotoes-postgres/src/notification.rs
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

```diff
diff --git a/crates/gotoes-postgres/src/notification.rs b/crates/gotoes-postgres/src/notification.rs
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

```diff
diff --git a/crates/gotoes-postgres/src/erasure/aggregate.rs b/crates/gotoes-postgres/src/erasure/aggregate.rs
--- a/crates/gotoes-postgres/src/erasure/aggregate.rs
+++ b/crates/gotoes-postgres/src/erasure/aggregate.rs
@@ -26,7 +26,7 @@ pub(crate) fn erase_aggregate_statement(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
         ),
         parameters: [owner, namespace, aggregate_type, aggregate_id]
-            .map(|value| Parameter::Text(value.to_owned()))
+            .map(|value| Parameter::Text(value.chars().take(65536).collect()))
             .into(),
     })
 }
```

### B10. The erase-expired table name is cut to 1,024 bytes

The cut at 63 bytes (B9 of the third review) is now caught by the tables of
64 and 300 bytes. The same edit at 1,024 passes here and, by the same
reasoning, in `erasure_overdue_statement`, `erase_aggregate_statement` and
the notify channel (not run separately). The table-name check accepts no
name that long, so no store reaches it.

```diff
diff --git a/crates/gotoes-postgres/src/erasure/expired.rs b/crates/gotoes-postgres/src/erasure/expired.rs
--- a/crates/gotoes-postgres/src/erasure/expired.rs
+++ b/crates/gotoes-postgres/src/erasure/expired.rs
@@ -45,6 +45,7 @@ pub(crate) fn erase_expired_statement(
     if batch_size < 1 {
         return Err(BatchSizeBelowOne(batch_size));
     }
+    let table = table.get(..1024).unwrap_or(table);
     Ok(BoundStatement {
         sql: format!(
             "\n\t\tDELETE FROM {table}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
```

## The third review's survivors, run again

| # | Variant | Caught by |
|---|---|---|
| A3 | erase-expired table name loses `;` | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos` (table `ev;ents`) |
| A4 | erase-aggregate table name cut at its last `.` | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos` (`public.events`, `a.b.c`) |
| A5 | scope of only U+1680 refused | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...`, `given_each_erase_scope_go_was_given_then_it_is_accepted_or_refused_with_gos_text` |
| A6 | `LISTEN` identifier loses U+00AD | `notification::tests::given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` |
| A7 | offset seconds added | `erasure::expiry_tests::given_a_clock_whose_offset_has_seconds_then_the_result_is_the_exact_instant` |
| A10 | parameters lose four-byte characters | `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...` |
| A15 | refusal at (`i64::MIN`, over 1,000) | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...` |
| B8 | notify channel cut to 63 bytes | `notification::tests::given_each_committed_batch_go_was_given_then_the_notification_or_its_absence_is_gos` |
| B9 | erase-expired table name cut to 63 bytes | `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...` |

The variants the earlier reviews caught (S1 to S9, B1 to B4, N1 to N14,
C1 to C14 of the first two reviews, A8, A9, A13, A14) were not run again:
the cases and tests that caught them are still present and the reference
file only grew.

## Other wrong implementations that were caught

Each diff is against 6fce5f4; the test named is the first that failed.

- F1 `seqs.iter().map(|&s| s as f64).reduce(f64::max)? as i64`: `notification::tests::given_each_committed_batch_go_was_given_...` (`[9007199254740993, 9007199254740992]`).
- F2 `seqs.iter().max_by_key(|&&s| s as u64)?`: the same test (`[-1, 0]`).
- F3 `let instant = instant - instant.rem_euclid(1000);` after the subtraction: `erasure::golden_tests::given_each_clock_reading_go_was_given_then_erasable_before_is_the_instant_go_computes_in_utc` and five more.
- F4 `now.checked_sub(MARGIN).and_then(|t| t.checked_to_offset(UTC)).unwrap_or(earliest)`: `erasure::expiry_tests::given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time`, `given_a_time_near_the_earliest_at_an_offset_west_of_utc_then_the_result_is_exact`.
- F5 `now.to_offset(UTC).saturating_sub(MARGIN)`: `erasure::expiry_tests::given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` and two more (panics).
- F7 `Parameter::BigInt(batch_size.min(ERASURE_BATCH_SIZE))`: `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...`.
- F8 `Parameter::BigInt(watermark.max(0))`: the same test.
- F9 `Parameter::BigInt(bound.max(0))` in the overdue read: `erasure::golden_tests::given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`.
- F10 `erasable_before(OffsetDateTime::now_utc())` in erase-expired: `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...`.
- F11 each aggregate parameter cut at its first NUL: `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_...`.
- F12 `value.trim().is_empty()` in the scope check: the same test and `given_each_erase_scope_go_was_given_...`.
- F19 `i128::from(now.unix_timestamp_nanos() as i64)`: `erasure::golden_tests::given_each_clock_reading_go_was_given_...` and five `expiry_tests`.
- C4 refusal of batch sizes 2 to 1,000 at a watermark over 1,000: `erasure::golden_tests::given_each_erase_expired_call_go_was_given_...` (`i64::MAX`, 1,000).

## Written and dropped because it is not wrong

F6 subtracts the margin from the Unix seconds and puts the clock's
nanoseconds back. The margin is whole seconds and `unix_timestamp` floors,
so the result equals the slice's for every `OffsetDateTime`, clamps
included.

```diff
diff --git a/crates/gotoes-postgres/src/erasure/expiry.rs b/crates/gotoes-postgres/src/erasure/expiry.rs
--- a/crates/gotoes-postgres/src/erasure/expiry.rs
+++ b/crates/gotoes-postgres/src/erasure/expiry.rs
@@ -25,10 +25,13 @@ pub(crate) const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);
 /// and when `now` is so late that the result is after the latest, it is the
 /// latest. Go's `time.Time` holds both. No clock reads such a time.
 pub(crate) fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
-    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
-    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
-        PrimitiveDateTime::MIN.assume_utc()
-    } else {
-        PrimitiveDateTime::MAX.assume_utc()
-    })
+    let instant = now.unix_timestamp() - EXPIRED_ERASURE_MARGIN.whole_seconds();
+    OffsetDateTime::from_unix_timestamp(instant).map_or(
+        if instant.is_negative() {
+            PrimitiveDateTime::MIN.assume_utc()
+        } else {
+            PrimitiveDateTime::MAX.assume_utc()
+        },
+        |t| t.replace_nanosecond(now.nanosecond()).unwrap_or(t),
+    )
 }
```
