Commit: f5fa306fcb672bfb8a4192d43353cc19a7d98123
Verdict: capped

# Test adversary, slice E1, round 2 (the last)

Reviewed: `apply_schema` (`crates/gotoes-postgres/src/apply_schema.rs`),
`check_table` and `CheckTableError`
(`crates/gotoes-postgres/src/schema_check/database.rs`), and the tests added
by f5fa306: `src/database_tests/apply_schema_failure_tests.rs`,
`src/database_tests/check_table_failure_tests.rs` and the boundary index test
in `apply_schema_tests.rs`. Go reference: `postgresstore/apply_schema.go`,
`retired_columns.go` and `schema_check.go` at d9c89c7.

Method: each wrong implementation was applied in a throwaway worktree at
f5fa306, and `cargo nextest run -p gotoes-postgres --no-fail-fast` was run
under a timeout (339 tests, the run's PostgreSQL 16 cluster). Unmodified, the
suite passes. For each survivor I wrote a probe test, and checked that it
passes on the unmodified commit and fails on the variant.

## Summary

All 31 round-1 variants were run again. Every round-1 survivor of class (a),
(b) or (c) is now refused. The commit message's mapping of each survivor to
its test is correct. m08, which round 1 could not refuse, is refused by the
start-step test.

18 new variants were tried. 16 were refused. 2 passed: n05 and n06. Both
discard the error of one of the three catalogue queries. The new catalogue
test makes only the columns query fail, so no test makes the indexes or
constraints query fail on its own. n06 is class (a) and n05 is class (b).
One (a) or (b) survivor is enough for this verdict, and this is round two, so
the verdict is capped.

m23 and m27 remain equivalent. m29 passed and is class (c). Round 1 left it
out of its report, so it is listed below.

## Round-1 variants, re-run

| Variant | Round 1 | Now refused by |
|---|---|---|
| m01 LOCK removed | passed (a) | `apply_schema_failure_tests::given_another_session_reading_the_table_when_applied_then_the_lock_step_times_out` |
| m02 SHARE MODE | passed (a) | the lock test |
| m03 no transaction and no lock | passed (a) | the lock, commit and start tests |
| m04 drop error swallowed | passed (a) | `given_a_view_on_the_retired_column_when_applied_then_the_drop_step_fails` |
| m05 drop step given the lock context | passed (a) | the view test |
| m06 lock context text | passed (a) | the lock test |
| m07 lock error swallowed | passed (a) | the lock test |
| m08 start context text | passed (b) | `given_a_connection_lost_before_the_migration_begins_when_applied_then_the_start_step_fails` |
| m09 commit context text | passed (a) | `given_a_commit_the_database_refuses_when_applied_then_the_commit_step_fails` |
| m12 no source after the create | passed (c) | all four apply_schema failure tests |
| m13 catalogue failure as ExistsQuery | passed (a) | `check_table_failure_tests::given_a_catalogue_query_that_fails_then_the_error_names_the_catalogue_read` |
| m14 catalogue error with the driver's Display | passed (a) | the catalogue test |
| m15 exists error with the driver's Display | passed (a) | `given_an_exists_query_that_fails_on_the_server_then_the_error_holds_the_server_message` |
| m16 no source for CatalogueQuery | passed (a) | the catalogue test |
| m17 name qualified with `public.` | passed (a) | `given_a_table_in_a_schema_of_its_own_then_the_check_passes`, the catalogue test |
| m28 "table" dropped from the catalogue text | passed (a) | the catalogue test |
| m30 catalogue error swallowed | passed (a) | the catalogue test |
| m10, m11, m18 to m22, m24 to m26, m31 | refused | still refused (m31 now also by the exists-query test) |
| m23 rows that fail to scan skipped | equivalent | passes; still equivalent (no reachable row fails to scan) |
| m27 name lower-cased | equivalent | passes; still equivalent |
| m29 empty name reads the catalogue | not reported | passes; class (c), below |

## New variants that passed

### n06: the constraints query's error discarded. Class (a).

```diff
@@ -133,7 +133,8 @@ async fn read_table_catalogue(
             definition: row.try_get(1)?,
         })
     })
-    .await?;
+    .await
+    .unwrap_or_default();
     Ok(TableCatalogue::from_rows(columns, indexes, constraints))
```

This is the m30 mistake made at the level of one query: the author treats a
failed read as "no constraints". If the connection is lost after the indexes
query, which is the same input round 1 accepted for m13 and m30, the check no
longer reports "postgresstore: reading the catalogue of table T: connection
closed". It reports that the table differs from the definition and lists
every constraint as missing. The operator is told the table is wrong when it
is not. None of the slice's tests refuses it: the catalogue test makes the
columns query fail, which stops the read before the constraints query.

Test needed: a function `pg_get_constraintdef(oid)` that raises, created in
the session's own schema ahead of `pg_catalog` (the same method as the
exists-query test). Only the constraints query calls that function. Assert
"postgresstore: reading the catalogue of table T: <message>", the
`CatalogueQuery` variant and the driver's error as the source.
`probe_constraints_query_fails` below does this. It passes on f5fa306 and
fails on n06.

### n05: the indexes query's error discarded. Class (b).

```diff
@@ -126,7 +126,8 @@ async fn read_table_catalogue(
             valid: row.try_get(3)?,
         })
     })
-    .await?;
+    .await
+    .unwrap_or_default();
     let constraints = read_rows(client, CONSTRAINTS_QUERY, table_name, |row| {
```

This is the same mistake as n06, but its inputs are narrower. A lost
connection also fails the constraints query that follows, so the error is
still `CatalogueQuery`. The result differs only when the indexes query fails
on the server and the next query succeeds. That would be a cancellation or
statement timeout on exactly that query, which does not happen in normal
operation. The check then lists every index as missing.

Test needed: a table named `pg_index` in the session's own schema ahead of
`pg_catalog`. Only the indexes query reads `pg_index`. Assert
"postgresstore: reading the catalogue of table T: column i.indexrelid does not
exist", the variant and the source. `probe_indexes_query_fails` below does
this. It passes on f5fa306 and fails on n05.

## Class (c) variants that passed

- m29: `if exists || table_name.is_empty()`. The catalogue is read for an
  empty name even when the exists query says the table is missing. This
  singles out one input. `check_table` has no caller in the library yet, and
  every caller of the store validates the name first. No test refuses it. A
  test that calls `check_table` with `""` and asserts the "does not exist"
  refusal would refuse it.

## New variants refused

| Variant | Refused by |
|---|---|
| n01 `LOCK ... NOWAIT` | the lock test (reads "could not obtain lock", not the lock timeout) |
| n02 create run inside the migration transaction | `table_name_tests::given_a_valid_name_and_a_closed_connection_then_apply_schema_fails_creating_the_table` |
| n03 no source for ExistsQuery | `schema_check_tests::given_a_closed_connection_then_the_error_says_which_query_failed` |
| n04 the table-name error given as source | `table_name_tests::given_a_name_that_is_not_an_unquoted_identifier_...`, `given_only_public_items_...` |
| n07 LOCK after the ALTER | the lock test |
| n08 the migration skipped when no retired column is present | the lock, commit and start tests |
| n10 "postgresstore: " missing from the exists text | the exists-query test, the closed-connection test |
| n11 "postgresstore: " missing from the catalogue text | the catalogue test |
| n19 catalogue read whether or not the table exists | `schema_check_tests::given_no_table_then_the_error_names_the_table` |
| n20 LOCK and ALTER in one batch, drop context | the lock test |
| n21 LOCK and ALTER in one batch, lock context | the view test |
| n22 commit error swallowed | the commit test |
| n23 `IN EXCLUSIVE MODE` | the lock test (EXCLUSIVE does not conflict with ACCESS SHARE) |
| n24 `IN SHARE ROW EXCLUSIVE MODE` | the lock test |
| n25 boundary index without `DESC` | `schema_sql_tests::...`, `golden_tests::the_schema_text_is_gos_byte_for_byte`, two schema_check golden tests |
| n26 boundary index with owner and schema_type swapped | the same four tests |

## Do the new tests pass for the right reason

- Lock test: it asserts the step's text and `LOCK_NOT_AVAILABLE`. A missing
  lock, a weaker lock (SHARE, SHARE ROW EXCLUSIVE, EXCLUSIVE), NOWAIT, the
  wrong order and a merged batch were all refused. The create step's
  `CREATE ... IF NOT EXISTS` on the existing table does not wait for the
  reader, so the timeout happens at the lock and not earlier.
- View test: it asserts the drop step's text and SQLSTATE 2BP01. Both the
  swallowed error and the wrong context were refused.
- Commit test: it asserts the commit step's text and `RAISE_EXCEPTION`, and
  drops the event trigger before asserting. Swallowing the commit error, or
  skipping the migration, was refused.
- Start test: the wrapper refuses only a write that contains the bytes of
  START TRANSACTION, so the create step gets through and the start step
  fails. Starting the transaction before the create (n02) changes which step
  fails first, and the create test refuses that. No wrong implementation
  found passes this test for the wrong reason.
- Own-schema and exists-query tests: no wrong implementation found passes
  either for the wrong reason.
- Catalogue test: correct as far as it goes, but it reaches only the first of
  the three catalogue queries. That is why n05 and n06 survive.

## Probe source, as run (`src/database_tests/adversary_probe_tests.rs`)

These are in probe form. They do not follow the repository's naming,
Given/When/Then layout or "No Go test" comments.

```rust
use std::error::Error;

use super::{connect_in_new_schema, fresh_table_name};
use crate::apply_schema;
use crate::schema_check::database::{CheckTableError, check_table};

async fn probe_shadowed(shadow: &str, expected: &str) {
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("probe_");
    apply_schema(&mut client, &table).await.unwrap();
    client.batch_execute(&format!("{shadow}; SELECT set_config('search_path', current_schema() || ', pg_catalog', false)")).await.unwrap();
    let error = check_table(&client, &table).await.expect_err("fails");
    assert_eq!(error.to_string(), format!("postgresstore: reading the catalogue of table {table}: {expected}"));
    assert!(matches!(error, CheckTableError::CatalogueQuery { .. }));
    assert!(error.source().and_then(|s| s.downcast_ref::<tokio_postgres::Error>()).is_some());
}

#[tokio::test]
async fn probe_indexes_query_fails() {
    probe_shadowed("CREATE TABLE pg_index (carrier int)", "column i.indexrelid does not exist").await;
}

#[tokio::test]
async fn probe_constraints_query_fails() {
    probe_shadowed("CREATE FUNCTION pg_get_constraintdef(oid) RETURNS text LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'quote constraints unavailable'; END $$", "quote constraints unavailable").await;
}
```

## Entries for TIDY.md

- `reviews/E1/adversary.md`, n06, class (a): `check_table` discards an error
  from the constraints query, so a connection lost after the indexes query is
  reported as a table that lacks every constraint. The test that would refuse
  it: in a schema of its own, a `pg_get_constraintdef(oid)` that raises, ahead
  of `pg_catalog` in the search_path. Assert "postgresstore: reading the
  catalogue of table T: <message>", `CheckTableError::CatalogueQuery` and the
  driver's error as the source (`probe_constraints_query_fails` in the
  review).
- `reviews/E1/adversary.md`, n05, class (b): `check_table` discards an error
  from the indexes query when only that query fails. The test that would
  refuse it: in a schema of its own, a table named `pg_index` ahead of
  `pg_catalog`. Assert "postgresstore: reading the catalogue of table T:
  column i.indexrelid does not exist", the variant and the source
  (`probe_indexes_query_fails` in the review).
