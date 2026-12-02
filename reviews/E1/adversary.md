Commit: 1bbe6250a3df46dd21bbab188258865bd024fdc2
Verdict: pass

# Test adversary, slice E1, round 2 (the last), confirm

Reviewed: the two tests 1bbe625 adds to
`crates/gotoes-postgres/src/database_tests/check_table_failure_tests.rs`
(`given_the_indexes_query_fails_then_the_error_names_the_catalogue_read` and
`given_the_constraints_query_fails_then_the_error_names_the_catalogue_read`),
against `check_table` and `read_table_catalogue` in
`crates/gotoes-postgres/src/schema_check/database.rs`. The rest of
`git diff f5fa306..1bbe625 -- . ':!reviews'` is comments, MAPPING.md,
TIDY.md, FACTORY.md, the setup script's comments and nextest.toml comments.
No library code changed.

Method: each wrong implementation was applied in a throwaway worktree at
1bbe625, and `cargo nextest run -p gotoes-postgres --no-fail-fast` was run
under a timeout (341 tests, the run's PostgreSQL cluster). Unmodified, the
suite passes (341 of 341).

## Summary

n05 and n06, the two survivors of the round-2 report at f5fa306, are now
refused, each by one of the new tests. All other round-1 and round-2 variants
were run again and give the same result as before. 10 new variants of the
catalogue read were tried. 8 were refused. 2 passed, and both are class (c).
No variant of class (a) or (b) passes.

## n05 and n06, re-run

| Variant | Round 2 | Now refused by |
|---|---|---|
| n05 indexes query's error discarded (`.unwrap_or_default()`) | passed (b) | `check_table_failure_tests::given_the_indexes_query_fails_then_the_error_names_the_catalogue_read` |
| n06 constraints query's error discarded (`.unwrap_or_default()`) | passed (a) | `check_table_failure_tests::given_the_constraints_query_fails_then_the_error_names_the_catalogue_read` |

## Other earlier variants, re-run

| Variants | Result |
|---|---|
| m01 to m22, m24 to m26, m28, m30, m31 | refused, by the same tests as at f5fa306. m13, m14, m16, m17, m28 and m30 are now also refused by the two new tests |
| n01 to n04, n07, n08, n10, n11, n19 to n26 | refused, by the same tests as at f5fa306 |
| m23 rows that fail to scan skipped | passes; still equivalent (no reachable row fails to scan) |
| m27 name lower-cased in the exists query | passes; still equivalent |
| m29 `if exists \|\| table_name.is_empty()` | passes; class (c). It is now in TIDY.md. Listed again below |

## New variants of the catalogue read

| Variant | Result |
|---|---|
| p01 constraints query: a server error gives no rows, other errors are returned | refused by the constraints test |
| p02 indexes query: the same | refused by the indexes test |
| p03 `read_rows`: a prepare error gives no rows | refused by the indexes test and the first catalogue test |
| p04 `read_rows`: an execution error gives no rows | refused by the constraints test |
| p05 the indexes and the constraints errors both discarded | refused by both new tests |
| p06 constraints error given as `ExistsQuery` (per-query `map_err`, copy-pasted) | refused by the constraints test |
| p07 indexes error given as `ExistsQuery` | refused by the indexes test |
| p11 `read_rows`: only a closed connection is returned, other errors give no rows | refused by the constraints test |
| p09 constraints query: `UNDEFINED_FUNCTION` gives no rows | passes; class (c), below |
| p10 indexes query: `UNDEFINED_TABLE` gives no rows | passes; class (c), below |

p01 diff (p02 is the same edit on the indexes query):

```diff
@@ read_table_catalogue
             definition: row.try_get(1)?,
         })
     })
-    .await?;
+    .await
+    .or_else(|error| if error.as_db_error().is_some() { Ok(Vec::new()) } else { Err(error) })?;
```

p03 diff:

```diff
@@ read_rows
-    let statement = client.prepare_typed(query, &[Type::TEXT]).await?;
+    let Ok(statement) = client.prepare_typed(query, &[Type::TEXT]).await else {
+        return Ok(Vec::new());
+    };
```

p04 diff:

```diff
@@ read_rows
-    let rows = client.query(&statement, &[&table_name]).await?;
+    let rows = client.query(&statement, &[&table_name]).await.unwrap_or_default();
```

p11 diff:

```diff
@@ read_rows
-    let rows = client.query(&statement, &[&table_name]).await?;
+    let rows = match client.query(&statement, &[&table_name]).await {
+        Ok(rows) => rows,
+        Err(error) if error.is_closed() => return Err(error),
+        Err(_) => Vec::new(),
+    };
```

p06 changes `read_table_catalogue` to return `(bool, tokio_postgres::Error)`,
with `true` for the constraints query, and `check_table` maps `true` to
`CheckTableError::ExistsQuery`. p07 does the same with `true` for the
indexes query.

## Do the new tests pass for the right reason

- Each new test isolates one query. Under n05 the indexes test got the
  refusal "... missing index idx_..._owner; missing index ..." and nothing
  else. That means the shadowing `pg_index` table left the exists, columns
  and constraints queries working, and failed only the indexes query. Under
  n06 the constraints test got only "missing constraint ..._pkey; missing
  constraint ..._unique_event". The raising `pg_get_constraintdef` failed
  only the constraints query.
- The asserted message is specific to the failing query: only the indexes
  query reads `i.indexrelid`, and only the constraints query calls
  `pg_get_constraintdef` (`schema_check/queries.rs`). So a failure in some
  other query cannot produce the asserted text.
- The two tests fail at different phases. The indexes query fails when it is
  prepared (column does not exist). The constraints query fails when it is
  executed (the function raises). p03 and p04 show that each phase is
  covered.
- Each test checks the full `Display` text, the `CatalogueQuery` variant, and
  that the source is the driver's error with a server error inside. Discarding
  the error, using the wrong variant, using the wrong context text, or
  dropping the source is each refused.

## Class (c) variants that passed

- p09: the constraints query treats SQLSTATE `UNDEFINED_FUNCTION` as "no
  constraints".

  ```diff
  -    .await?;
  +    .await
  +    .or_else(|error| if error.code() == Some(&tokio_postgres::error::SqlState::UNDEFINED_FUNCTION) { Ok(Vec::new()) } else { Err(error) })?;
  ```

  Writing it means choosing one SQLSTATE that no supported server returns for
  this query, so it hides behind a check no test reaches. A test that would
  refuse it: the constraints test with a `pg_get_constraintdef(oid)` that
  raises `USING ERRCODE = 'undefined_function'`.
- p10: the indexes query treats SQLSTATE `UNDEFINED_TABLE` as "no indexes".
  The same edit as p09, on the indexes query with `UNDEFINED_TABLE`. The only
  input that reaches it is the table being dropped between the columns query
  and the indexes query. A test that would refuse it: a `pg_get_indexdef(oid)`
  in the session's own schema that raises `USING ERRCODE = 'undefined_table'`.
  Then assert the catalogue-read error.
- m29: `if exists || table_name.is_empty()` reads the catalogue for an empty
  name. This singles out one input. TIDY.md (2026-12-02, slice E1, note 2)
  now holds it: the test is added with `check_table`'s first caller, the
  store's start.
