Commit: 1f245c9fb5448fc6f71d1c2677ba7bea45d0848b
Verdict: pass

# Fidelity review, slice P5 (schema check)

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

Go test files read: `postgresstore/start_schema_check_test.go`,
`postgresstore/schema_sql_test.go`, `postgresstore/apply_schema_test.go`.
Rust test files read: `crates/gotoes-postgres/src/schema_check/tests.rs`,
`golden_tests.rs`, `catalogue_tests.rs`.

## What was run

- `cargo test -p gotoes-postgres schema_check` at the reviewed commit: 17 tests,
  17 passed, none ignored. The three test modules are declared in
  `schema_check.rs`.
- The generator `golden/gen/postgres_schema_check_gen_test.go.txt` was run with
  Go 1.24.7 in a scratch copy of the Go source at 9bdd029 (made with
  `git archive`; the Go checkout was not touched). Its output is byte for byte
  the committed `golden/postgres_schema_check.json`. The generator calls Go's
  own `checkSchema` and reads `eventColumnsSchema`, `eventIndexesSchema`,
  `eventConstraintsSchema` and `retiredColumns` directly, so the reference file
  is Go's behaviour and not a restatement of it.

## Go tests and their status

"N/A row" is the last row of MAPPING.md, "Schema check (slice P5)": the
"Start changed the table" assertion, the store's state after a refused start,
`TestSchemaSQL_...` and the `ApplySchema` calls of `apply_schema_test.go` are
not yet mapped because they need a database or the store. The rows for
`createTableSQL`/`schema.sql` and for running the queries say the same.

### start_schema_check_test.go

| Go test or case | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenNoTable_ThenTheErrorNamesTheTable` (table name, "does not exist", "ApplySchema") | ported | `tests::given_no_table_then_the_error_names_the_table`; the three substrings, and the whole text and the variant as well |
| `TestStart_GivenATableThatDiffers...` / a missing column | ported | `tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference`, case 1 |
| ... / a differently typed column | ported | same test, case 2 (`created` as `timestamp without time zone`; all three substrings) |
| ... / a nullable column that must be NOT NULL | ported | same test, case 3 |
| ... / a retired column | ported | same test, case 4 (`boolean`, nullable, default `false`, as the Go ALTER makes it) |
| ... / a missing index | ported | same test, case 5 |
| ... / an index on other columns | ported | same test, case 6 (all three substrings) |
| ... / a unique index with the right name and columns | ported | same test, case 7 |
| ... / an invalid index | ported | same test, case 8 (unique and invalid, which is what the failed `CREATE UNIQUE INDEX CONCURRENTLY` leaves) |
| ... / a missing unique constraint | ported | same test, case 9 |
| ... every case: the error holds the table name | ported | `tests::refusal` asserts it for every case; the test also asserts there are nine cases |
| ... every case: "Start changed the table" (catalogue before equals catalogue after) | not applicable | N/A row |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported | `tests::given_a_column_the_operator_added_then_the_table_is_accepted` (`audit_note text`, nullable, no default); `store.Close()` is the store's, N/A row |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds`: refused without `origin_agent`, accepted once applied | ported | `tests::given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` |
| ... `requireLiveReadFails(ErrStoreNotStarted)`, the second `Start` on the same store, the `ApplySchema` call | not applicable | N/A row (the store's state after a refused start; the `ApplySchema` calls) |
| helpers `readCatalogue`, `readIndexes`, `readEntries`, `applyBreak` | not applicable | They read or alter a real table; N/A row. The query texts the store itself sends are compared with Go's in `golden_tests::the_query_texts_are_the_ones_go_sends` |

### schema_sql_test.go

| Go test | Status | Reason |
|---|---|---|
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | not applicable | N/A row names it; the row for `createTableSQL`, `columnDDL`, `schema.sql` puts them with `ApplySchema` |

### apply_schema_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | not applicable | N/A row (`ApplySchema` call). The part this slice can hold, that a table exactly as the definition states is accepted, is checked against Go for eight table names by the "an exact match" cases of `golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text` |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | not applicable | N/A row (`ApplySchema` call, real catalogue) |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_...`: "Start must refuse the outdated table" | ported | `tests::given_the_shapes_the_migrations_handle_then_the_table_is_refused`; Go asserts only that there is an error, Rust asserts the whole text |
| ... the `ApplySchema` call and the `Start` that then succeeds | not applicable | N/A row |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_...`: the six assertions on the error `Start` returns (table name, "missing column owner", "missing column origin_actor", "column seq is not an identity column", "missing constraint <table>_unique_event", "index idx_<table>_aggregate is btree (aggregate_type, aggregate_id)") | ported | `tests::given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference`; all six |
| ... the assertions on `ApplySchema`'s own error (table name, "owner") | not applicable | N/A row |

Nothing is missing. Nothing is weakened: every substring Go requires is
required, and each ported test also compares the whole text.

## Rust tests with no Go test

None asserts behaviour that Go's source does not support.

- `golden_tests` (seven tests): each compares with the reference file, which is
  Go's output (see "What was run"). 1022 catalogue contents, the four query
  texts, the definition for eight table names, 287 `%q` texts and the table of
  escaped code points.
- `catalogue_tests::given_a_name_reported_twice_then_the_later_row_is_compared`
  and `given_the_rows_in_another_order_then_the_result_is_the_same`: from Go's
  map assignment and lookup by name in `schema_check.go`; the same situations
  are in the reference file ("a column reported twice ...", "every row in
  reverse order").
- `catalogue_tests::given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing`:
  from `indexName` and `constraintName`; the same situation is in the reference
  file ("the catalogue of a table named with a suffix").
- `catalogue_tests::the_refusal_is_an_error_with_no_source`: a Rust form
  (`std::error::Error::source`). Go's two errors are made by `fmt.Errorf`
  without `%w`, so they wrap nothing; the test agrees with that.

## Observations (none changes the verdict)

1. The Rust tests give `check_schema` hand-written catalogue rows where Go's
   tests alter a real table. The rows are what PostgreSQL reports for each Go
   alteration as far as I can tell from the statements, but no test in this
   slice holds them to PostgreSQL. Two rows carry spellings that come from
   PostgreSQL and not from Go: the default `nextval('quotes_seq_seq'::regclass)`
   of the `BIGSERIAL` column and the constraint name
   `quotes_namespace_aggregate_type_aggregate_id_id_key` in `old_sql_file_rows`.
   They affect only the extra `starts_with` assertion, not the six Go
   assertions. The slice that runs the queries against a database should repeat
   these Go tests against a real table; the N/A row already defers that.
2. `old_sql_file_rows` is the table before Go's `ApplySchema` call; Go's test
   checks `Start` after that call has failed. Go's source supports the Rust
   fixture: `ApplySchema` returns at its first step (`create table`), before
   the migrations, and the first index it creates is the one on `owner`, so
   nothing of that step is left on the table. The comment on the Rust test says
   Go does not state this; it follows from `apply_schema.go` and `schema.go`.
3. In `given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` the
   accepted rows are built from Rust's own `ExpectedSchema`. That is not
   circular in effect, because
   `golden_tests::the_expected_schema_is_go_s_definition_for_every_table_name`
   holds `ExpectedSchema` to Go's lists.
