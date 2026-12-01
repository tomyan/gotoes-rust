Commit: 0fa8321a820dbc18782389eb2e0be981d8dcf0e8
Verdict: pass

# Fidelity review, slice P5 (schema check)

Reviewed commit 0fa8321a820dbc18782389eb2e0be981d8dcf0e8 against base
192333c71ee4972a53120ecc3b39bac579641974. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE`). This report
replaces the rounds on c6f52bb and f616dd2, which both passed. The worktree
HEAD 00bffdb adds only files under `reviews/` on top of 0fa8321
(`git diff --stat 0fa8321 HEAD -- crates golden MAPPING.md` is empty).

Go test files read: `postgresstore/start_schema_check_test.go`,
`postgresstore/apply_schema_test.go`, `postgresstore/schema_sql_test.go`.
Go source read: `schema_check.go`, `schema.go`, `retired_columns.go`,
`apply_schema.go`. Rust tests read: `crates/gotoes-postgres/src/schema_check/`
`tests.rs`, `golden_tests.rs`, `catalogue_tests.rs`.

## What changed since f616dd2

- `golden/gen/postgres_schema_check_gen_test.go.txt`: adds `genSpaceInsertions`
  and `genSpaceEdits`. These insert one space into a compared text (a
  column's type or default, an index's or a constraint's definition) at each
  gap between two characters that are not spaces, and put one space before
  each non-empty default. The new cases are run after all earlier ones; no
  case or edit was removed.
- `golden/postgres_schema_check.json`: regenerated; 3291 cases from 2585.
- `golden_tests.rs`: the count in `every_catalogue_gets_go_s_result_or_go_s_error_text`
  is 3291 from 2585, and the module comment says so. The accepted count stays
  61. No comparison was changed.
- No library code and no `MAPPING.md` change
  (`git diff --stat f616dd2 0fa8321 -- crates/gotoes-postgres/src MAPPING.md`
  lists only `golden_tests.rs`). `tests.rs` and `catalogue_tests.rs` did not change.

Earlier, between c6f52bb and f616dd2: the generator gained the
space-removed, space-doubled, suffix and cast-removed cases (2039 to 2585),
and the first 2039 cases stayed unchanged, which the previous round
confirmed. `MAPPING.md` lost "The crate exports nothing yet" and the
`schema.sql` mention in the row for the table definition that P1 and P5
both hold. `TestSchemaSQL_...` is still deferred by the last row of the P5
section.

## What was run

- `cargo test -p gotoes-postgres schema_check` (timeout 600 s): 17 tests,
  17 passed, none ignored, 0.65 s.
- I ran the generator as it is at 0fa8321, as its header says, in a
  `git archive` copy of Go 9bdd029 in the scratchpad, with Go 1.24.7,
  `DATABASE_URL` unset and a 300 s timeout. The Go checkout was not touched.
  `cmp` finds no difference between its output and the committed
  `golden/postgres_schema_check.json` at 0fa8321 (5 559 930 bytes).
- I compared the JSON at f616dd2 with the JSON at 0fa8321: the first 2585
  cases are equal, element for element. `go_version`, `queries`, `expected`,
  `quotes` and `not_printable` are also equal. All 706 new cases are refused,
  each with the "does not match the schema" error; the 61 accepted cases
  are all among the first 2585.

## Go tests and their status

"N/A row" is the last row of MAPPING.md section "Schema check (slice P5)":
"Start changed the table", the store's state after a refused start,
`TestSchemaSQL_...` and the `ApplySchema` calls of `apply_schema_test.go`,
deferred because they need a database or the store.

### start_schema_check_test.go

| Go test or case | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenNoTable_ThenTheErrorNamesTheTable` (table name, "does not exist", "ApplySchema") | ported | `tests::given_no_table_then_the_error_names_the_table`: the three substrings, plus the whole text and the variant |
| `TestStart_GivenATableThatDiffers...` / a missing column | ported | `tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference`, case "a missing column"; substring and whole text |
| ... / a differently typed column (three substrings) | ported | same test; all three substrings and whole text |
| ... / a nullable column that must be NOT NULL | ported | same test |
| ... / a retired column (`was retired`, `outdated`) | ported | same test; the row is `boolean`, nullable, default `false`, as `ADD COLUMN ... BOOLEAN DEFAULT FALSE` leaves it |
| ... / a missing index | ported | same test |
| ... / an index on other columns (three substrings) | ported | same test |
| ... / a unique index with the right name and columns | ported | same test |
| ... / an invalid index | ported | same test; unique and invalid, as a failed `CREATE UNIQUE INDEX CONCURRENTLY` leaves it |
| ... / a missing unique constraint | ported | same test |
| ... every case: error holds the table name | ported | `tests::refusal`; the test also asserts there are nine cases |
| ... every case: "Start changed the table" | not applicable | N/A row |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported | `tests::given_a_column_the_operator_added_then_the_table_is_accepted` (`audit_note text`, nullable, no default). `store.Close()`: store, see observation 1 |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds`: refused without `origin_agent` (Go: `require.Error`), accepted once fixed | ported | `tests::given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` (same strength: `is_err`) |
| ... `requireLiveReadFails(ErrStoreNotStarted)`, the `ApplySchema` call, `Close` | not applicable | N/A row |
| helpers `applyBreak`, `readCatalogue`, `readIndexes`, `readEntries` | not applicable | They alter or read a real table; N/A row. The query texts the check sends are compared with Go's in `golden_tests::the_query_texts_are_the_ones_go_sends` |

### apply_schema_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | not applicable (accepting the applied table is ported) | `ApplySchema` and the store: N/A row. That the table `ApplySchema` leaves is accepted is asserted by `tests::given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` and by the 61 accepted golden cases from Go |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | not applicable | Only `ApplySchema` calls and catalogue reads: N/A row |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds`: Start refuses the outdated table (Go: `require.Error`) | ported, stronger | `tests::given_the_shapes_the_migrations_handle_then_the_table_is_refused` asserts the whole text |
| ... `ApplySchema`, then Start succeeds | not applicable | N/A row |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_...`: Start's error holds the table, `missing column owner`, `missing column origin_actor`, `column seq is not an identity column`, `missing constraint <t>_unique_event`, `index idx_<t>_aggregate is btree (aggregate_type, aggregate_id)` | ported | `tests::given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference`: all six, and the start of the whole text. The rows are the old file's table unchanged; this is right because `ApplySchema`'s first Exec (`createTableSQL`, one multi-statement simple query) fails at `CREATE INDEX ... (owner)` and rolls back as a whole, before any migration step runs |
| ... `ApplySchema`'s error holds the table and `owner` | not applicable | N/A row |

### schema_sql_test.go

| Go test | Status | Reason |
|---|---|---|
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchema...` | not applicable | N/A row (needs a database), which names `TestSchemaSQL_...` |

### Behaviour with no Go test, held to Go by the reference file

`golden_tests.rs` compares, for all 3291 Go-generated catalogues, the whole
error text and the `SchemaCheckError` value; the expected definition for 11
table names; the four query texts; and `%q` for 287 texts and the
not-printable table. Each is Go's output, regenerated above.

## Rust tests with no Go test

All in `catalogue_tests.rs`; each follows from Go's source, none asserts
behaviour Go does not have:

- `given_a_name_reported_twice_then_the_later_row_is_compared`: Go's map
  assignment in `readColumns` keeps the later row.
- `given_the_rows_in_another_order_then_the_result_is_the_same`: Go looks up
  by name and lists differences in the definition's order.
- `the_refusal_is_an_error_with_no_source`: Go's `fmt.Errorf` calls in
  `checkSchema` have no `%w` for these two errors.
- `given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing`:
  `indexName`/`constraintName` derive from the table name being checked.

`every_boundary_of_the_table_is_quoted_as_the_table_says` checks the Rust
quoting against the Go-written table at range edges; the table itself is
compared with Go's output.

## Observations (not failures)

1. The MAPPING N/A row names deferred assertions by kind ("the store's state
   after a refused start", "the `ApplySchema` calls of
   `apply_schema_test.go`") rather than by test name, and does not mention
   `store.Close()` after a successful start. Every deferred assertion falls
   under the row's stated reason (needs a database or the store), so none is
   counted missing; naming `TestApplySchema_GivenNoTable_...` and
   `TestApplySchema_GivenAnAppliedTable_...` explicitly would make the debt
   easier to trace.
2. The endpoint tests in `start_endpoints_test.go` that show the schema error
   on one endpoint (`TestStart_GivenAStoreOnOneDatabaseWithNoTable_...`,
   `TestStart_GivenAReplicaOnWhichTheTableDoesNotResolve_...`) test
   `endpointError`, which MAPPING defers to the store's start. They are
   outside this slice.

Nothing is missing or weakened.
