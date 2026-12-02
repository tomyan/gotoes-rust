Commit: e1bf7e35055a4b807c5a5f3c63329e29fd77cef3
Verdict: fail

# Test adversary, slice E2a, round 1

Reviewed: the crate-private append in `crates/gotoes-postgres/src/append.rs`
and `crates/gotoes-postgres/src/append/` (c68b533 and e1bf7e3), against Go's
`postgresstore/append.go`, `append_statement.go`, `sequence_taken.go` and
`notification_channel.go` at d9c89c7.

Method: each wrong implementation was applied in a throwaway worktree at
e1bf7e3. Then `cargo nextest run -p gotoes-postgres --no-fail-fast` was run
under a timeout, against the run's PostgreSQL cluster. Unmodified, the suite
passes 400 of 400. For each survivor, a probe test was written in the
throwaway tree (not committed). It passes on e1bf7e3 and fails on the
variant, which shows that the variant changes a result.

## Summary

34 variants were run. 21 were refused. 13 passed:

- 4 are class (a), two faults in two forms each: v01 and p01b, v02 and
  p02b.
- 3 are class (b), all from one mistake: v17, v28 and v29.
- 1 is class (c): v18.
- 5 are equivalent, meaning no input tells them apart from the code as
  written: v11, v16, v23, v24 and v32.

The verdict is fail, on the two class (a) faults and the class (b) one.

## Survivors of class (a)

### p01b: the primary key is read before the SQLSTATE is checked

This follows the shape of Go's `statementFailure`, which calls
`sequenceTaken` before `isUniqueConstraintViolation`. Go's `sequenceTaken`
returns before it reads the primary key when the code is not 23505. This
version reads the key first for every failure.

```diff
--- a/crates/gotoes-postgres/src/append/failure.rs
+++ b/crates/gotoes-postgres/src/append/failure.rs
@@ -108,12 +108,6 @@ impl Appender<'_> {
         let unique_violation = statement.code() == Some(&SqlState::UNIQUE_VIOLATION);
-        if !unique_violation {
-            return AppendError::Driver {
-                step: DriverStep::Statement,
-                source: statement,
-            };
-        }
         match self.sequence_taken(&statement).await {
@@ -125,6 +119,12 @@ impl Appender<'_> {
             Ok(None) => {}
         }
+        if !unique_violation {
+            return AppendError::Driver {
+                step: DriverStep::Statement,
+                source: statement,
+            };
+        }
         self.duplicate_after_conflict(batch, statement).await
```

v01 is an earlier form of the same fault. It reads the key before the check
and keeps "append statement" only when that read succeeds. It also passed.

No test caught it. The fault matters for any statement failure that is not
a unique violation when the read of the primary key also fails. A lost
connection is the realistic case. The primary key name is kept only after
the first unique violation, so most stores do not have it. The append then
returns `AppendError::Classify`, with the text "append statement: connection
closed (classifying it failed: read primary key name of T: connection
closed)". Go returns "append statement: connection closed". Every other
failure that is not a unique violation also costs one more catalogue query.

Test needed: keep the sequence name with a live client, then append on a
closed client. Assert `AppendError::Driver { step: Statement, .. }` and the
text "append statement: connection closed". A second test would refuse it
too: data that is not JSON on a table with no primary key, asserting "append
statement: invalid input syntax for type json". Both probes passed on
e1bf7e3 and failed on p01b and on v01.

### p02b: after a duplicate key, the last stored position is reported

```diff
--- a/crates/gotoes-postgres/src/append/failure.rs
+++ b/crates/gotoes-postgres/src/append/failure.rs
@@ -160,6 +160,7 @@ impl Appender<'_> {
     ) -> AppendError {
+        let mut found = None;
         for (position, batch_event) in batch.iter().enumerate() {
@@ -170,14 +171,14 @@ impl Appender<'_> {
                 Ok(Some(stored)) => {
-                    return duplicate_error(&event.schema_type, event.data.as_bytes(), &stored);
+                    found = Some(duplicate_error(&event.schema_type, event.data.as_bytes(), &stored));
                 }
                 Ok(None) => {}
             }
         }
-        AppendError::Driver {
+        found.unwrap_or(AppendError::Driver {
             step: DriverStep::KeyConflictUnread,
             source: statement,
-        }
+        })
```

v02, which runs the same loop in reverse (`.enumerate().rev()`), also passed.

No test caught it. The only tests that reach `duplicate_after_conflict`
(`given_a_concurrent_append_of_the_same_event_key_...` and
`given_a_duplicate_key_whose_stored_row_the_driver_cannot_read_...`) have
just one stored key. The fault matters when a caller sends a multi-event
batch again while the first send is still running. The module documentation
describes this: an append that was dropped and then retried. The duplicate
then carries the sequence of the last position, where Go reports the first.
The in-batch path has a test for this ordering
(`given_a_key_repeated_with_another_payload_...`). This path does not.

Test needed: in one open transaction, hold inserts of two keys, "held-a" and
"held-b". Append the batch [held-a, held-b], wait for its lock wait, and
commit the held transaction. Assert
`Duplicate::EventAlreadyExists { sequence }` with the sequence of held-a.
The probe passed on e1bf7e3 and failed on p02b and v02.

## Survivors of class (b)

### v17, v28 and v29: a stored row is compared with the data as written

Go compares a stored row with the event's `Data`, which still holds the
markers, in three places:

- `readAppendResult`, ported as v17 in `result.rs`;
- the end of `statementFailure`, ported as v28 in `failure.rs`;
- the earlier-position loop of `inBatchDuplicateError`, ported as v29 in
  `failure.rs`.

The variant compares the as-written form instead. That form is used for the
in-batch copy, and an author could easily confuse the two fields of
`PreparedBatchEvent`.

```diff
--- a/crates/gotoes-postgres/src/append/result.rs        (v17)
-                batch_event.event.data.as_bytes(),
+                &batch_event.as_written,
--- a/crates/gotoes-postgres/src/append/failure.rs       (v28)
-                    return duplicate_error(&event.schema_type, event.data.as_bytes(), &stored);
+                    return duplicate_error(&event.schema_type, &batch_event.as_written, &stored);
--- a/crates/gotoes-postgres/src/append/failure.rs       (v29)
-                    return duplicate_error(&event.schema_type, event.data.as_bytes(), &stored);
+                    return duplicate_error(&event.schema_type, &earlier.as_written, &stored);
```

No test caught any of the three. A marker never equals a stored sequence,
so Go always reports a stored event with references that is sent again as
an `IdempotencyConflict`. The variant reports `EventAlreadyExists` when the
batch position a reference names equals the sequence that the stored row's
reference holds. Take a fresh table and store [a, b → 0], at sequences 1
and 2. Then append [c, d, b → 1]. Go reports a conflict at 2, and v17
reports "already exists" at 2. This can only happen where stored sequences
are as small as batch positions, so it is class (b).

Tests needed, one for each site:

- the case above, through the statement's `existing` rows. The probe passed
  on e1bf7e3 and failed on v17.
- the same case through the held-insert race, for `duplicate_after_conflict`
  (v28).
- the same case with a repeated key later in the batch, for
  `in_batch_duplicate_error` (v29).

The v28 and v29 cases follow from the same comparison. They were not run
with a probe of their own.

## Class (c) variants that passed

v18 hard-codes the primary key name. It reads the primary key, so that the
no-primary-key test still sees `Classify`, and then ignores the name and
tests `constraint.ends_with("_pkey")`. Writing it takes intent: the read's
result is kept only to defeat
`given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_classifying_fails`.

```diff
-        if constraint != primary_key {
+        if !constraint.ends_with("_pkey") || primary_key.is_empty() {
```

Test that would refuse it: rename the table's primary key, for example to
`quotes_seq_key`, insert a gap marker at the next value, and assert that the
append retries and succeeds.

## Equivalent variants that passed (no input tells them apart)

- v11, in `notify.rs`: `seqs.last()` in place of `max()`. The sequences are
  strictly increasing in batch order. The order test asserts this.
- v16, in `prepared.rs`: the repeat check is moved before the as-written
  preparation, but both branches still prepare first. The probe with an
  unwritable marker on a repeated key gave `Prepare { position: 1 }` as
  before.
- v23, in `notify.rs`: the channel name is lowercased. `validate_table_name`
  admits only `[a-z_][a-z0-9_]*`.
- v24, in `result.rs`: `kind != "inserted"` in place of
  `kind == "existing"`. The statement writes only those two kinds.
- v32, in `result.rs`: two struct fields are reordered in the scan. The
  column indices are the same.

## Refused variants

| Variant | Wrong implementation | Refused by |
|---|---|---|
| v03 | in-batch copy takes the repeat's schema type | `prepare_tests::given_a_key_repeated_twice_...` |
| v04 | 4 attempts | `retry_tests::given_four_...`, `given_five_...`, `failure_tests::given_a_violation_detail_...` |
| v05 | 6 attempts | `retry_tests::given_five_...`, `failure_tests::given_a_violation_detail_...` |
| v06 | `Classify` retried like a taken sequence | `failure_tests::given_a_table_with_no_primary_key_...` |
| v07 | only the last lost sequence kept | `retry_tests::given_five_...`, `failure_tests::given_a_violation_detail_...` |
| v08 | sequence name never kept | `failure_tests::given_catalogue_reads_...` |
| v09 | primary key name never kept | `failure_tests::given_catalogue_reads_...` |
| v10 | notification carries the lowest sequence | `notify_tests` (ten events, both tests) |
| v12 | `batch_size` fixed at 1 | `notify_tests::given_pg_notify_fails_when_ten_...` |
| v13 | `(seq)=(N` matched without `)` | `text_tests::given_violation_details_...` |
| v14 | offset sign from seconds | `parameter_tests::given_times_at_other_offsets_...` |
| v15 | fraction not trimmed | `parameter_tests` (two tests) |
| v19 | failed primary key read ignored | `failure_tests::given_a_table_with_no_primary_key_...` |
| v20 | `inserted < len` | `result_tests::given_more_inserted_rows_...` |
| v21 | failed read after duplicate skipped | `stored_failure_tests::given_a_duplicate_key_whose_stored_row_...` |
| v22 | non-unique failure classified as an unread conflict | `failure_tests::given_data_that_is_not_json_...` |
| v25 | origin actor and agent swapped | `parameter_tests::given_a_batch_...`, `order_tests::given_markers_...`, `duplicate_tests::...different_origin...` |
| v26 | duplicate check context names position + 1 | `failure_tests::given_a_repeated_key_and_no_table_...`, `stored_failure_tests::given_a_repeated_key_...` |
| v27 | position equal to the batch length accepted | `result_tests::given_a_row_naming_a_position_outside_...` |
| v30 | last attempt returns its own result | `retry_tests::given_five_...`, the race test, `failure_tests::given_a_violation_detail_...` |
| v31 | payload in hexadecimal | `notify_tests::...ten_events...highest_sequence` |

The runner, the variant lists, the diffs, the logs and the probe tests are in
the session scratchpad, `adv-E2a-tools/`.
