Commit: 1c9a8c782e82e330926bf9586406d4cc27458879
Verdict: fail

# Test adversary, slice E1, round 1

Reviewed: `apply_schema` (`crates/gotoes-postgres/src/apply_schema.rs`),
`check_table` and `CheckTableError`
(`crates/gotoes-postgres/src/schema_check/database.rs`), and `cause_text`
(`crates/gotoes-postgres/src/driver_error.rs`). Go reference:
`postgresstore/apply_schema.go`, `retired_columns.go` and `schema_check.go` at
d9c89c7.

Method: each wrong implementation was applied in a throwaway worktree at
1c9a8c7 and `cargo nextest run -p gotoes-postgres --no-fail-fast` was run
under a timeout (331 tests, the run's PostgreSQL 16 cluster). Unmodified, the
suite passes. For each survivor I then wrote a probe test (listed at the end)
and checked that it passes on the unmodified commit and fails on the variant.
The query constants are pinned by `schema_check/golden_tests.rs` (slice P5),
so query-text variants were not tried again.

## Summary

30 variants. 11 caught by the slice's tests. 19 passed. Of those:
2 have no observable effect (equivalent). 16 are class (a) or (b), which
makes the verdict fail. 1 is class (c). For 15 of the 16 (a)/(b) variants,
a probe test written for this review fails on the variant and passes on the
commit. The one left (m08) can only be reached by a connection that fails
at one point in the sequence.

The commit message says "No test can tell the LOCK statement from its
absence." That is not true. With `lock_timeout` set and a second session
holding `ACCESS SHARE` on the table, the commit fails at the LOCK step, under
the LOCK step's context. Without the LOCK statement, or with a weaker mode,
the same run fails at the ALTER, under "drop retired columns" (probe_lock_contention).

## Variants that passed the slice's tests

### apply_schema: the retired-column transaction

m01, LOCK statement removed. Class (a). A plausible port omission ("ALTER
TABLE takes the lock anyway"). If the lock waits under a `lock_timeout`,
the error then names the drop step, not Go's lock step.
```diff
-    transaction
-        .batch_execute(&format!("LOCK TABLE {table_name} IN ACCESS EXCLUSIVE MODE"))
-        .await
-        .map_err(|source| {
-            statement_failed(
-                "lock events table for retired column migration".to_owned(),
-                source,
-            )
-        })?;
```
Caught by no slice test. Refused by probe_lock_contention.

m02, weaker lock mode. Class (a).
```diff
-        .batch_execute(&format!("LOCK TABLE {table_name} IN ACCESS EXCLUSIVE MODE"))
+        .batch_execute(&format!("LOCK TABLE {table_name} IN SHARE MODE"))
```
Caught by no slice test. Refused by probe_lock_contention: the holder's
ACCESS SHARE does not conflict with SHARE, so the timeout moves to the ALTER.

m03, no transaction and no lock: the ALTER runs on its own. Class (a).
```diff
-    let transaction = client
-        .transaction()
-        .await
-        .map_err(|source| statement_failed("start retired column migration".to_owned(), source))?;
-    transaction
-        .batch_execute(&format!("LOCK TABLE {table_name} IN ACCESS EXCLUSIVE MODE"))
-        ...
-        })?;
+    let transaction = client;
 ...
-    transaction
-        .commit()
-        .await
-        .map_err(|source| statement_failed("commit retired column migration".to_owned(), source))
+    Ok(())
```
Caught by no slice test. Refused by probe_lock_contention.

m04, error from the drop step swallowed. Class (a). An ALTER that fails
(for example, a view that depends on the retired column) aborts the
transaction. COMMIT then rolls it back, and tokio-postgres reports success, so
`apply_schema` returns `Ok(())` and leaves the retired column in place.
```diff
-        .map_err(|source| statement_failed("drop retired columns".to_owned(), source))?;
+        .ok();
```
Caught by no slice test. Refused by probe_dependent_view.

m05, drop step given the lock step's context (copy and paste). Class (a).
```diff
-        .map_err(|source| statement_failed("drop retired columns".to_owned(), source))?;
+        .map_err(|source| statement_failed("lock events table for retired column migration".to_owned(), source))?;
```
Caught by no slice test. Refused by probe_dependent_view.

m06, lock context text wrong. Class (a).
```diff
-                "lock events table for retired column migration".to_owned(),
+                "lock table for retired column migration".to_owned(),
```
Caught by no slice test. Refused by probe_lock_contention.

m07, error from the lock step swallowed. Class (a). A lock timeout is then
reported by the ALTER as "drop retired columns: current transaction is
aborted ...".
```diff
-        .map_err(|source| {
-            statement_failed(
-                "lock events table for retired column migration".to_owned(),
-                source,
-            )
-        })?;
+        .ok();
```
Caught by no slice test. Refused by probe_lock_contention.

m08, start-transaction context text wrong. Class (b). The BEGIN after a
successful create can fail only if the connection is lost between the two
statements.
```diff
-        .map_err(|source| statement_failed("start retired column migration".to_owned(), source))?;
+        .map_err(|source| statement_failed("begin retired column migration".to_owned(), source))?;
```
Caught by no test, including my probes. The test it needs: a client built
with `Config::connect_raw` over a test-side stream wrapper. The wrapper fails
the write of the simple-query message `BEGIN`, after the create has been
answered. The test then asserts "start retired column migration: connection
closed" and that the source is the driver's error. No library change is
needed. The founder may judge that this test costs more than it is worth.

m09, commit context text wrong. Class (a).
```diff
-        .map_err(|source| statement_failed("commit retired column migration".to_owned(), source))
+        .map_err(|source| statement_failed("commit retired columns".to_owned(), source))
```
Caught by no slice test. Refused by probe_commit_fails. In that probe, an
event trigger on the test's own table inserts into a table that has a
deferred constraint trigger, so COMMIT fails.

m12, no source for the errors of the retired-column steps. Class (c) as
written, because it singles out the create step by its text. The plausible
form of the same mistake is building those errors without the driver's
error. It shows that no test asserts `source()` for any step after the
create.
```diff
-            Cause::TableName(_) => None,
-            Cause::Statement { source, .. } => Some(source),
+            Cause::Statement { context, source } if context.starts_with("create") => Some(source),
+            _ => None,
```
Caught by no slice test. Refused by probe_dependent_view and probe_lock_contention.

### check_table

m13, a failed catalogue read reported as the exists query (copy and paste).
Class (a). The connection can be lost after the exists query, and the
operator is then told the wrong query failed.
```diff
-            .map_err(|source| CheckTableError::CatalogueQuery {
+            .map_err(|source| CheckTableError::ExistsQuery {
```
Caught by no slice test. Refused by probe_catalogue_query_fails.

m14, catalogue error written with the driver's `Display` ("db error") and
not `cause_text`. Class (a).
```diff
-                "postgresstore: reading the catalogue of table {table_name}: {}",
-                cause_text(source)
+                "postgresstore: reading the catalogue of table {table_name}: {source}",
```
Caught by no slice test. Refused by probe_catalogue_query_fails.

m15, exists-query error written with the driver's `Display`. Class (a).
For a closed connection both forms give "connection closed", so the only
slice test on this path cannot tell them apart. A server error, for example
"terminating connection due to administrator command" during a restart,
then reads "db error".
```diff
-                "postgresstore: checking whether table {table_name} exists: {}",
-                cause_text(source)
+                "postgresstore: checking whether table {table_name} exists: {source}",
```
Caught by no slice test. Refused by probe_exists_query_server_error.

m16, `CheckTableError::source` returns nothing for `CatalogueQuery`. Class (a).
```diff
-            Self::ExistsQuery { source, .. } | Self::CatalogueQuery { source, .. } => Some(source),
-            Self::Refused(_) => None,
+            Self::ExistsQuery { source, .. } => Some(source),
+            _ => None,
```
Caught by no slice test. Refused by probe_catalogue_query_fails.

m17, the table name qualified with `public.` in every query. Class (a). It
breaks every application whose events table is in another schema through
`search_path`, a set-up that `apply_schema` supports and that
`schema_sql_tests` uses. Every `check_table` test uses the default
search_path, so none notices.
```diff
-    let row = client.query_one(TABLE_EXISTS_QUERY, &[&table_name]).await?;
+    let qualified = format!("public.{table_name}");
+    let row = client.query_one(TABLE_EXISTS_QUERY, &[&qualified]).await?;
 ...
-    let rows = client.query(&statement, &[&table_name]).await?;
+    let qualified = format!("public.{table_name}");
+    let rows = client.query(&statement, &[&qualified]).await?;
```
Caught by no slice test. Refused by probe_check_in_own_schema, and by
probe_catalogue_query_fails.

m28, the word "table" dropped from the catalogue error's text. Class (a).
```diff
-                "postgresstore: reading the catalogue of table {table_name}: {}",
+                "postgresstore: reading the catalogue of {table_name}: {}",
```
Caught by no slice test. Refused by probe_catalogue_query_fails.

m30, error from the catalogue read swallowed: the table is reported
missing. Class (a). After a lost connection the operator is told "table X
does not exist; run ApplySchema", which is false.
```diff
-        let catalogue = read_table_catalogue(client, table_name)
-            .await
-            .map_err(|source| CheckTableError::CatalogueQuery {
-                table_name: table_name.to_owned(),
-                source,
-            })?;
-        Some(catalogue)
+        read_table_catalogue(client, table_name).await.ok()
```
Caught by no slice test. Refused by probe_catalogue_query_fails.

### Equivalent: no observable difference

m23, rows that fail to scan are skipped instead of failing the read.
```diff
-    rows.iter().map(scan).collect()
+    Ok(rows.iter().filter_map(|row| scan(row).ok()).collect())
```
On PostgreSQL 16 none of the three queries can return a row that fails to
scan. `format_type`, `attidentity::text`, `pg_get_constraintdef` and the
`USING` substring of `pg_get_indexdef` are never NULL for an existing
relation, and the default is coalesced. No reachable input separates this
variant from the commit. It is listed for the founder. If it were judged a
mistake, it would be class (b), and no test could build such a row.

m27, the name lower-cased before the exists query. Every name the store
passes has been validated (`[a-z_][a-z0-9_]*`), and `to_regclass` folds case
itself. Equivalent.

## Class (c) variants that passed

- m12 (above). The test that refuses it: probe_dependent_view, which asserts
  `source()` on the drop step's error. probe_lock_contention also refuses it.

## Variants the slice's tests caught

| Variant | Caught by |
|---|---|
| m10 name validated after the create | table_name_tests::given_a_name_that_is_not_an_unquoted_identifier_... |
| m11 retired columns dropped before the create | 14 tests, among them apply_schema_tests::given_no_table_when_applied_... |
| m18 exists query read as always true | schema_check_tests::given_no_table_then_the_error_names_the_table |
| m19 identity and default read from each other's column | apply_schema_tests::given_no_table_when_applied_..., 3 more |
| m20 unique and valid read from each other's column | schema_check_tests::given_a_table_that_differs_..., 4 more |
| m21 valid read as always true | schema_check_tests::given_a_table_that_differs_... (the invalid index case) |
| m22 constraints dropped from the catalogue | apply_schema_tests::given_no_table_when_applied_..., 3 more |
| m24 `cause_text` gives DbError's Display ("ERROR: ...") | apply_schema_tests::given_a_table_of_the_old_sql_file_shape_... |
| m25 apply error written with the driver's Display | apply_schema_tests::given_a_table_of_the_old_sql_file_shape_... |
| m26 DROP COLUMN without IF EXISTS | 14 tests |
| m31 exists-query error swallowed as "missing" | schema_check_tests::given_a_closed_connection_then_the_error_says_which_query_failed |

The slice's own record also covers these, so I did not try them again:
apply_schema without the retired-column step, without the name check, or
with a rollback in place of the commit; catalogue queries without the text
parameter type; `cause_text` without the server message or without the
cause chain.

## Tests needed

Each test below passed on 1c9a8c7 in my worktree and failed on the variants
named. The code is in probe form: it does not follow the repository's
naming, Given/When/Then layout or "Go:" comments. None ports a Go test, so
each needs a "No Go test" comment.

1. Lock contention, which refuses m01, m02, m03, m06, m07 and m12. Apply a
   table. A second client opens a transaction and reads from the table, so it
   holds ACCESS SHARE. Set `lock_timeout = '100ms'` on the first client and
   call `apply_schema`. Assert the text "lock events table for retired column
   migration: canceling statement due to lock timeout", and that the source
   is a `tokio_postgres::Error`. (100 ms is the probe's choice. The slice must
   state where its number comes from.)
2. Dependent view, which refuses m04, m05 and m12. Add
   `erasure_on_newer_aggregate_event` and a view that selects it, then call
   `apply_schema`. Assert "drop retired columns: cannot drop column
   erasure_on_newer_aggregate_event of table T because other objects depend
   on it" and the source.
3. Commit failure, which refuses m09. An event trigger on `ddl_command_end`
   for `ALTER TABLE` is filtered to the test's own table by
   `pg_event_trigger_ddl_commands().object_identity`. It inserts into a guard
   table with a `DEFERRABLE INITIALLY DEFERRED` constraint trigger that
   raises. Assert "commit retired column migration: <message>". The event
   trigger applies to the whole database, so drop it at the end. Its filter
   makes it inert for other tests in any case.
4. check_table in a schema of its own, which refuses m17. Use
   `connect_in_new_schema`, apply a fresh table, and assert that `check_table`
   passes.
5. Catalogue query failure, which refuses m13, m14, m16, m17, m28 and m30. In
   a schema of its own, apply a table. Create a table named `pg_attribute`
   there and set `search_path` to `<schema>, pg_catalog`, so the columns
   query resolves to it while `to_regclass` still finds the table. Assert
   "postgresstore: reading the catalogue of table T: column a.attrelid does
   not exist", the `CatalogueQuery` variant, and the source.
6. Server error from the exists query, which refuses m15. In a schema of its
   own, create `to_regclass(text)` that raises, and set `search_path` to
   `<schema>, pg_catalog`. Assert "postgresstore: checking whether table
   quote_events exists: <message>".
7. Start-transaction failure, which refuses m08. A client over a
   `connect_raw` stream wrapper that fails the write of `BEGIN`. Not written
   for this review.

Probe source, as run (in `src/database_tests/adversary_probe_tests.rs`):

```rust
use std::error::Error;

use super::{applied_table, connect, connect_in_new_schema, fresh_table_name};
use crate::apply_schema;
use crate::schema_check::database::{CheckTableError, check_table};

#[tokio::test]
async fn probe_lock_contention() {
    let mut client = connect().await;
    let table = applied_table(&mut client, "lockp_").await;
    let mut holder = connect().await;
    let tx = holder.transaction().await.unwrap();
    tx.batch_execute(&format!("SELECT count(*) FROM {table}")).await.unwrap();
    client.batch_execute("SET lock_timeout = '100ms'").await.unwrap();
    let error = apply_schema(&mut client, &table).await.expect_err("times out");
    assert_eq!(error.to_string(), "lock events table for retired column migration: canceling statement due to lock timeout");
    assert!(error.source().and_then(|s| s.downcast_ref::<tokio_postgres::Error>()).is_some());
    drop(tx);
}

#[tokio::test]
async fn probe_dependent_view() {
    let mut client = connect().await;
    let table = applied_table(&mut client, "viewp_").await;
    client.batch_execute(&format!("ALTER TABLE {table} ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE; CREATE VIEW {table}_v AS SELECT erasure_on_newer_aggregate_event FROM {table}")).await.unwrap();
    let error = apply_schema(&mut client, &table).await.expect_err("refused");
    assert_eq!(error.to_string(), format!("drop retired columns: cannot drop column erasure_on_newer_aggregate_event of table {table} because other objects depend on it"));
    assert!(error.source().and_then(|s| s.downcast_ref::<tokio_postgres::Error>()).is_some());
}

#[tokio::test]
async fn probe_check_in_own_schema() {
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("ownschema_");
    apply_schema(&mut client, &table).await.unwrap();
    check_table(&client, &table).await.expect("passes");
}

#[tokio::test]
async fn probe_catalogue_query_fails() {
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("catfail_");
    apply_schema(&mut client, &table).await.unwrap();
    client.batch_execute("CREATE TABLE pg_attribute (x int); SELECT set_config('search_path', current_schema() || ', pg_catalog', false)").await.unwrap();
    let error = check_table(&client, &table).await.expect_err("fails");
    assert_eq!(error.to_string(), format!("postgresstore: reading the catalogue of table {table}: column a.attrelid does not exist"));
    assert!(matches!(error, CheckTableError::CatalogueQuery { .. }));
    assert!(error.source().and_then(|s| s.downcast_ref::<tokio_postgres::Error>()).is_some());
}

#[tokio::test]
async fn probe_exists_query_server_error() {
    let client = connect_in_new_schema().await;
    client.batch_execute("CREATE FUNCTION to_regclass(text) RETURNS regclass LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'quote catalogue unavailable'; END $$; SELECT set_config('search_path', current_schema() || ', pg_catalog', false)").await.unwrap();
    let error = check_table(&client, "quote_events").await.expect_err("fails");
    assert_eq!(error.to_string(), "postgresstore: checking whether table quote_events exists: quote catalogue unavailable");
}

#[tokio::test]
async fn probe_commit_fails() {
    let mut client = connect().await;
    let table = applied_table(&mut client, "commitp_").await;
    client.batch_execute(&format!("
        CREATE TABLE {table}_guard (id int);
        CREATE FUNCTION {table}_refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'quote guard refused'; END $$;
        CREATE CONSTRAINT TRIGGER {table}_deferred AFTER INSERT ON {table}_guard DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {table}_refuse();
        CREATE FUNCTION {table}_on_alter() RETURNS event_trigger LANGUAGE plpgsql AS $$
        BEGIN
          IF EXISTS (SELECT 1 FROM pg_event_trigger_ddl_commands() c WHERE c.object_identity = 'public.{table}') THEN
            INSERT INTO {table}_guard VALUES (1);
          END IF;
        END $$;
        CREATE EVENT TRIGGER {table}_et ON ddl_command_end WHEN TAG IN ('ALTER TABLE') EXECUTE FUNCTION {table}_on_alter();
    ")).await.unwrap();
    let error = apply_schema(&mut client, &table).await.expect_err("commit refused");
    client.batch_execute(&format!("DROP EVENT TRIGGER {table}_et")).await.unwrap();
    assert_eq!(error.to_string(), "commit retired column migration: quote guard refused");
}
```
