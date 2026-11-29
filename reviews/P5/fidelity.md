Commit: e3f7c2be60324d91d2c6589eaaa11fb4c911e3e3
Verdict: pass

# Fidelity review, slice P5 (schema check), second round

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Slice commits 1f245c9 and
e3f7c2b. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The first round reviewed 1f245c9 and
passed; this report replaces it and was made from the files at e3f7c2b, not
from the earlier report.

Go test files read: `postgresstore/start_schema_check_test.go`,
`postgresstore/schema_sql_test.go`, `postgresstore/apply_schema_test.go`.
Go source read: `schema_check.go`, `schema.go`, `retired_columns.go`,
`apply_schema.go`.
Rust test files read at e3f7c2b:
`crates/gotoes-postgres/src/schema_check/tests.rs`, `golden_tests.rs`,
`catalogue_tests.rs`.

## What changed in the tests since 1f245c9

- `tests.rs`: one comment (what `ApplySchema` leaves of the old SQL file's
  table). No assertion changed.
- `catalogue_tests.rs`: unchanged.
- `golden_tests.rs`: three counts raised to the new reference file (ten table
  names from eight, 1308 cases from 1022, 39 accepted cases from 34) and one
  module comment. No comparison changed or loosened; every case is still
  compared for the whole error text and for the `SchemaCheckError` value.
- The generator gained cases; none was removed.

## What was run

- `cargo test -p gotoes-postgres schema_check` in a worktree at e3f7c2b:
  17 tests, 17 passed, none ignored, 0.5 s. The three test modules are declared
  in `schema_check.rs`.
- The generator `golden/gen/postgres_schema_check_gen_test.go.txt` at e3f7c2b
  was run with Go 1.24.7 in a scratch copy of the Go source at 9bdd029 (made
  with `git archive`; the Go checkout was not touched by this review). Its
  output is byte for byte the committed `golden/postgres_schema_check.json`
  (2 082 018 bytes). The generator calls Go's own `checkSchema` and reads
  `eventColumnsSchema`, `eventIndexesSchema`, `eventConstraintsSchema` and
  `retiredColumns` directly, so the reference file is Go's behaviour and not a
  restatement of it.
- Read from the reference file: 1308 cases, 39 with no error, 10 table names,
  287 `%q` texts, 4 query texts; the two cases "every defined item different in
  every way, and the retired column" each carry 75 differences. These are the
  numbers the Rust tests and the commit message state.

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
| `TestStart_GivenATableThatDiffers...` / a missing column (`missing column origin_agent`) | ported | `tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference`, case 1 |
| ... / a differently typed column (`column created`, `timestamp without time zone`, `timestamp with time zone`) | ported | same test, case 2; all three substrings |
| ... / a nullable column that must be NOT NULL (`column owner`, `NOT NULL`) | ported | same test, case 3 |
| ... / a retired column (`column erasure_on_newer_aggregate_event was retired`, `outdated`) | ported | same test, case 4 (`boolean`, nullable, default `false`, as the Go ALTER makes it) |
| ... / a missing index (`missing index idx_{table}_created`) | ported | same test, case 5 |
| ... / an index on other columns (`index idx_{table}_aggregate`, `(aggregate_type, aggregate_id)`, `(owner, namespace, aggregate_type, aggregate_id)`) | ported | same test, case 6; all three substrings |
| ... / a unique index with the right name and columns (`index idx_{table}_owner is UNIQUE, want non-unique`) | ported | same test, case 7 |
| ... / an invalid index (`index idx_{table}_created is INVALID`) | ported | same test, case 8 (unique and invalid, definition `btree (created)`, which is what the failed `CREATE UNIQUE INDEX CONCURRENTLY` leaves) |
| ... / a missing unique constraint (`missing constraint {table}_unique_event`) | ported | same test, case 9 |
| ... every case: the error holds the table name | ported | `tests::refusal` asserts it for every case; the test also asserts there are nine cases |
| ... every case: "Start changed the table" (catalogue before equals catalogue after) | not applicable | N/A row |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported | `tests::given_a_column_the_operator_added_then_the_table_is_accepted` (`audit_note text`, nullable, no default); `store.Close()` is the store's, N/A row |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds`: refused without `origin_agent` (Go asserts only that there is an error), accepted once applied | ported | `tests::given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` |
| ... `requireLiveReadFails(ErrStoreNotStarted)`, the second `Start` on the same store, the `ApplySchema` call | not applicable | N/A row (the store's state after a refused start; the `ApplySchema` calls) |
| helpers `readCatalogue`, `readIndexes`, `readEntries`, `applyBreak` | not applicable | They read or alter a real table; N/A row. The query texts the store itself sends are compared with Go's in `golden_tests::the_query_texts_are_the_ones_go_sends` |

### schema_sql_test.go

| Go test | Status | Reason |
|---|---|---|
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | not applicable | N/A row names it; the row for `createTableSQL`, `columnDDL`, `schema.sql` puts them with `ApplySchema` |

### apply_schema_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | not applicable | N/A row (`ApplySchema` call). The part this slice can hold, that a table exactly as the definition states is accepted, is checked against Go for ten table names by the "an exact match" cases of `golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text` |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | not applicable | N/A row (`ApplySchema` call, real catalogue) |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_...`: "Start must refuse the outdated table" | ported | `tests::given_the_shapes_the_migrations_handle_then_the_table_is_refused`; Go asserts only that there is an error, Rust asserts the whole text (five differences, in the definition's order) |
| ... the `ApplySchema` call and the `Start` that then succeeds | not applicable | N/A row |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_...`: the six assertions on the error `Start` returns (table name, "missing column owner", "missing column origin_actor", "column seq is not an identity column", "missing constraint <table>_unique_event", "index idx_<table>_aggregate is btree (aggregate_type, aggregate_id)") | ported | `tests::given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference`; all six |
| ... the assertions on `ApplySchema`'s own error (table name, "owner") | not applicable | N/A row |

Nothing is missing. Nothing is weakened: every substring Go requires is
required, and each ported test also compares the whole text or its start.

## Rust tests with no Go test

None asserts behaviour that Go's source does not support.

- `golden_tests` (seven tests): each compares with the reference file, which is
  Go's output (see "What was run"). 1308 catalogue contents, the four query
  texts, the definition for ten table names, 287 `%q` texts and the table of
  escaped code points. The cases added in e3f7c2b (text before or after a
  wanted type or definition, spaces round a name, type, definition or default,
  identities of more than one character, a table name between spaces, a table
  name of 67 bytes, 75 differences at once) are Go's own answers; Go's
  comparison is plain string equality (`schema_check.go`), which is what they
  hold Rust to.
- `catalogue_tests::given_a_name_reported_twice_then_the_later_row_is_compared`
  and `given_the_rows_in_another_order_then_the_result_is_the_same`: from Go's
  map assignment and lookup by name in `schema_check.go`; the same situations
  are in the reference file.
- `catalogue_tests::given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing`:
  from `indexName` and `constraintName`.
- `catalogue_tests::the_refusal_is_an_error_with_no_source`: a Rust form
  (`std::error::Error::source`). Go's two errors are made by `fmt.Errorf`
  without `%w`, so they wrap nothing; the test agrees with that.

## Observations (none changes the verdict)

1. The Rust tests give `check_schema` hand-written catalogue rows where Go's
   tests alter a real table. The rows are what PostgreSQL reports for each Go
   alteration as far as the statements show, but no test in this slice holds
   them to PostgreSQL. Two rows carry spellings that come from PostgreSQL and
   not from Go: the default `nextval('quotes_seq_seq'::regclass)` of the
   `BIGSERIAL` column and the constraint name
   `quotes_namespace_aggregate_type_aggregate_id_id_key` in `old_sql_file_rows`.
   They affect only the extra `starts_with` assertion, not the six Go
   assertions. The slice that runs the queries against a database should repeat
   these Go tests against a real table; the N/A row already defers that.
2. The comment on the old SQL file's test now says `ApplySchema` "returns at
   its first step, the index on owner, and leaves the table as it was". Go's
   source supports it: `ApplySchema` returns on the error of its first `Exec`
   (`createTableSQL`), before any migration; in that text
   `CREATE TABLE IF NOT EXISTS` changes nothing on an existing table and the
   first index is the one on `owner`, so no statement of it has changed the
   table when it fails. First-round observation 2 is settled.
3. In `given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` the
   accepted rows are built from Rust's own `ExpectedSchema`. That is not
   circular in effect, because
   `golden_tests::the_expected_schema_is_go_s_definition_for_every_table_name`
   holds `ExpectedSchema` to Go's lists.
4. The MAPPING.md row for `%q` now records that Go's `go.mod` names toolchain
   go1.23.11 and the table of escaped code points was written from Go 1.24.7.
   I could check it only with 1.24.7 as well. The ported Go tests do not reach
   it: none of their texts holds a character outside ASCII.
5. Not about this commit: while this review ran, `git status` in the Go
   checkout `/home/user/gotoes` once showed an untracked
   `postgresstore/zz_gen_test.go`; seconds later it was gone and the checkout
   was clean at 9bdd029. This review did not put it there (it ran the generator
   in a scratch copy). Another session appears to be running the generator
   inside the read-only checkout, as the generator's header instructs.
