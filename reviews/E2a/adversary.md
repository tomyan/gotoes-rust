Commit: cf8de7c3d69056320c7d95ce8b42f19e0b953561
Verdict: capped

# Test adversary, slice E2a, round 2

Reviewed: the crate-private append in `crates/gotoes-postgres/src/append.rs`
and `crates/gotoes-postgres/src/append/` at cf8de7c. The review covers the
rework since e1bf7e3: the unnamed statements (`query_typed`,
`query_typed_one`, `query_typed_opt` and `execute_typed`), the new
`classify_tests.rs`, `drop_read_tests.rs` and `drop_tests.rs`. The reference
is Go's `postgresstore` at d9c89c7. This is round 2, the last round.

Method: each wrong implementation was applied in a throwaway worktree at
cf8de7c. Then `cargo nextest run -p gotoes-postgres --no-fail-fast` was run
under `timeout 600`, against the run's PostgreSQL cluster (the nextest
setup script `scripts/test-postgres`). Unmodified, the suite passes 411 of
411. For each survivor that a test can detect, a probe test was written in
the throwaway tree and not committed. It passes on cf8de7c (416 of 416
with the probes) and fails on the variant.

## Summary

- All 8 round-1 survivors are now refused.
- 27 new variants were run: 19 were refused and 8 passed.
- Of the 8 that passed:
  - 1 is class (a): n16.
  - 4 are class (c): n15, n02, n03 and n04.
  - 3 are equivalent: n10, n18 and n19.

The verdict is capped, on n16.

## Round-1 survivors

| Variant | Refused by |
|---|---|
| v01, primary key read before the code check, kept when the read succeeds | `classify_tests::given_a_closed_connection_when_the_statement_is_sent_then_it_fails_as_the_statement`, `classify_tests::given_data_that_is_not_json_on_a_table_with_no_primary_key_then_it_fails_as_the_statement` |
| p01b, Go's shape: primary key read first, code checked after | the same two tests |
| v02, after a conflict the loop runs in reverse | `classify_tests::given_both_keys_of_a_batch_stored_first_when_appended_then_the_first_position_is_reported` |
| p02b, after a conflict the last stored position is kept | the same test |
| v17, `existing` row compared with `as_written` | `classify_tests::given_a_stored_reference_sent_again_when_the_statement_finds_it_then_it_conflicts` |
| v28, read after a conflict compared with `as_written` | `classify_tests::given_a_reference_stored_first_by_another_session_then_it_conflicts` |
| v29, earlier in-batch position compared with `as_written` | `classify_tests::given_a_stored_reference_sent_again_before_a_repeated_key_then_it_conflicts` |
| v18, `_pkey` suffix in place of the primary key's name | `classify_tests::given_a_renamed_primary_key_when_a_gap_marker_takes_the_sequence_then_the_retry_succeeds` |

## Survivor of class (a)

### n16: any integrity violation (class 23) is classified like a unique violation

```diff
--- a/crates/gotoes-postgres/src/append/failure.rs
+++ b/crates/gotoes-postgres/src/append/failure.rs
-        let unique_violation = statement.code() == Some(&SqlState::UNIQUE_VIOLATION);
+        let unique_violation = statement.code().is_some_and(|code| code.code().starts_with("23"));
```

No test caught it. Two tests reach the code check, but neither uses a
class-23 code other than 23505. The closed-connection test has no code,
and the data that is not JSON fails with 22P02. A careless author can make
this mistake by checking the class "integrity constraint violation" in
place of Go's `pqErr.Code != "23505"`.

The fault matters on a table where an operator has added a CHECK, foreign
key or exclusion constraint. `schema_check.rs` admits such a constraint
("operators may add their own", Go founder decision of 2026-10-12).
`failure_tests` already uses an added unique index in the same way. When
such a constraint refuses an event, Go returns "append statement: new row
for relation "T" violates check constraint "C"". The variant reads the
primary key and then reads every batch key. It returns
`Driver { step: KeyConflictUnread }`, with the text "event key conflicted
but no stored event under the batch's keys could be read: new row for
relation ...". Where the primary key's name is not kept, a failed read
turns this into `Classify`.

Probe, which passed on cf8de7c and failed on n16:

```rust
#[tokio::test]
async fn probe_n16_check_violation_fails_as_the_statement() {
    let table = AppendTable::new("probe_check_").await;
    let name = &table.table;
    table.client.batch_execute(&format!(
        "ALTER TABLE {name} ADD CONSTRAINT {name}_no_withdrawn CHECK (schema_type <> 'quote_withdrawn_v1')"
    )).await.expect("add the check");
    let mut event = test_event("quote", "x");
    event.schema_type = "quote_withdrawn_v1".to_owned();
    let error = table.append(&[event]).await.expect_err("the check refuses it");
    assert_eq!(error.to_string(), format!(
        "append statement: new row for relation \"{name}\" violates check constraint \"{name}_no_withdrawn\""));
    assert!(matches!(error, AppendError::Driver { .. }), "{error:?}");
}
```

Test needed: an operator's CHECK constraint (or foreign key) refuses an
event. Assert `AppendError::Driver { step: Statement, .. }` and the text
"append statement: new row for relation ... violates check constraint ...".

## Class (c) variants that passed

### n15: a unique violation with no constraint name is taken as the primary key's

```diff
-        let constraint = server.and_then(|error| error.constraint()).unwrap_or("");
+        let constraint = server.and_then(|error| error.constraint()).unwrap_or(primary_key.as_str());
```

PostgreSQL names the constraint in every unique violation that an index
raises. The only way to get 23505 with no constraint name is a function
that raises it itself, such as an operator's trigger
`RAISE EXCEPTION USING ERRCODE = 'unique_violation'`. That is an unusual
setup. Go compares `""` with the primary key's name and reports the
conflict unread. The variant retries five times and fails with
`SequenceTakenOnEveryAttempt` ("sequence not named by PostgreSQL: " each
time). Test that would refuse it: probe
`probe_n15_unique_violation_with_no_constraint_is_not_a_taken_sequence`, a
BEFORE INSERT trigger that raises 23505 with no constraint. Assert the
"event key conflicted but no stored event ..." text. The probe passed on
cf8de7c and failed on n15.

### n02, n03 and n04: a read or the notification runs as a named statement

```diff
--- a/crates/gotoes-postgres/src/append/notify.rs          (n02)
-            .execute_typed(
-                NOTIFY_SQL,
-                &[(&channel, Type::TEXT), (&payload, Type::TEXT)],
-            )
+            .execute(NOTIFY_SQL, &[&channel, &payload])
--- a/crates/gotoes-postgres/src/append/catalogue.rs       (n03)
-            .query_typed_one(SEQUENCE_NAME_QUERY, &[(&table, Type::TEXT)])
+            .query_one(SEQUENCE_NAME_QUERY, &[&table])
--- a/crates/gotoes-postgres/src/append/catalogue.rs       (n04)
-            .query_typed_opt(PRIMARY_KEY_QUERY, &[(&table, Type::TEXT)])
+            .query_opt(PRIMARY_KEY_QUERY, &[&table])
```

Each is the pre-rework call. tokio-postgres prepares a named statement
(`s0`, ...), runs it and closes it. No test caught them. The commit message
and the doc of `drop_tests.rs` say that every drop test checks
`pg_prepared_statements`. The check reads the table after the drop, and by
then tokio-postgres has closed the statement. None of these three
statements waits while it is parsed: two of them name no user table, and
`pg_constraint` is never locked exclusively. So the drop always lands after
the parse, and the drop tests cannot tell these statements from unnamed
ones. Only `n01` (the append statement) and `n05` (the stored-event read)
were refused. Their parse waits on the table lock.

No result differs from Go. The differences are one more round trip per
call, and a named statement on the session while the call runs. A named
statement is left behind only if a drop lands in the parse round trip. The
differences can be seen only through an unusual setup: a function on the
server that reads `pg_prepared_statements`, or a pooler in transaction
mode. Tests that would refuse them: probes `probe_n02_notification_is_unnamed`,
`probe_n03_sequence_read_is_unnamed` and
`probe_n04_primary_key_read_is_unnamed`. Each shadows the function the
statement calls (`pg_notify`, `pg_get_serial_sequence` or `to_regclass`)
with one that records the session's `pg_prepared_statements` in a log
table before it calls `pg_catalog`'s. Each asserts that every recorded list
is empty. Each probe passed on cf8de7c and failed on its variant (n03
recorded `["s0"]`).

## Equivalent variants that passed (no input tells them apart)

- n10, in `append.rs`: the append statement's parameters are declared
  `varchar`, not `text`. Every use casts them or assigns them to `text`
  columns, and an unbounded `varchar` behaves as `text` there.
- n19, in `catalogue.rs`: the sequence-name parameter is declared
  `varchar`. `pg_get_serial_sequence(text, text)` takes it by an implicit
  cast.
- n18, in `failure.rs`: `rows.last()` in place of `rows.first()` in
  `existing_event_content`. The event-key unique constraint allows at most
  one row. Without that constraint the row order is unspecified, in Go too.

## Refused variants

| Variant | Wrong implementation | Refused by |
|---|---|---|
| n01 | append statement prepared as a named statement (`prepare_typed` and `query`) | `drop_tests::given_an_append_dropped_while_its_statement_waits_to_be_parsed_...` |
| n05 | stored-event read as a named statement | `drop_read_tests::given_an_append_dropped_while_it_reads_for_a_repeated_key_...`, `..._after_a_duplicate_key_...` |
| n06 | stored-event read: owner and namespace swapped | 9 tests, among them `classify_tests::given_both_keys_...`, `duplicate_tests::given_a_key_repeated_...` |
| n07 | stored-event read: aggregate type and id swapped | 9 tests, as n06 |
| n08 | stored-event read: aggregate id in place of id | 9 tests, as n06 |
| n09 | notification payload is the batch size | `notify_tests` (both listener tests) |
| n11 | append parameters declared `unknown` | 38 tests |
| n12 | no primary key read as an empty name | `failure_tests::given_a_table_with_no_primary_key_...` |
| n13 | in-batch earlier positions read in reverse | `duplicate_tests::given_a_key_repeated_with_another_payload_...` |
| n14 | after a conflict, only position 0 is read | `classify_tests::given_a_reference_stored_first_by_another_session_...`, `stored_failure_tests::given_a_duplicate_key_whose_stored_row_...` |
| n17 | clock read once for all attempts | `retry_tests::given_four_...`, `order_tests::given_an_empty_batch_...` |
| n20 | an empty batch notifies with payload 0 | `order_tests::given_an_empty_batch_...` |
| n21 | taken-sequence text from the message, not the detail | `failure_tests::given_a_violation_detail_...`, `retry_tests::given_five_...` |
| n22 | unread conflict reported as "append statement" | `failure_tests::given_a_unique_violation_on_no_event_key_...` |
| n23 | kept sequence name ignored on a closed client | `classify_tests::given_a_closed_connection_...`, `failure_tests::given_catalogue_reads_...` |
| n25 | erasure time never sent | `parameter_tests::given_a_batch_...`, two `order_tests` |
| n26 | seconds of the offset dropped | `parameter_tests::given_times_at_other_offsets_...` |
| n27 | year 0 written as AD | `parameter_tests::given_other_days_of_a_year_before_1_...`, `given_utc_times_...` |
| n28 | fraction truncated to microseconds | `parameter_tests::given_utc_times_...`, `order_tests::given_a_creation_time_with_nanoseconds_...` |

The runner, the variant lists (`r1.py`, `new.py`, `probes.py`), the diffs,
the logs and the probe file `zz_probe_tests.rs` are in the session
scratchpad, `adv2-E2a-tools/`.

## Entries for TIDY.md

- `reviews/E2a/adversary.md`, n16, class (a): `statement_failure` treats
  only 23505 as a unique violation, and no test asserts this for another
  class-23 code. Test that would refuse it: an operator's CHECK constraint
  refuses an event, and the append fails with
  `AppendError::Driver { step: Statement, .. }` and "append statement: new
  row for relation ... violates check constraint ..." (probe
  `probe_n16_check_violation_fails_as_the_statement` above).
