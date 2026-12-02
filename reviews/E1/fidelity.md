Commit: 1bbe6250a3df46dd21bbab188258865bd024fdc2
Verdict: pass

# Fidelity review, slice E1 (third round, confirm)

Go reference: gotoesdev/gotoes at `d9c89c7`. Rust: branch `slice-E1-main`, commit `1bbe625` (with factory commit `f4cf2c8`), compared with the second review's commit `f5fa306` (`git diff f5fa306..1bbe625 -- . ':!reviews'`).

Test run: `timeout 500 cargo nextest run -p gotoes-postgres -E 'test(/database_tests|driver_error/)'`, exit 0, 29 passed (the 27 of the second round and the 2 new `check_table` failure tests). `golden/postgres_schema.sql` is still byte for byte Go's `postgresstore/schema.sql` (`cmp`).

Nothing is missing or weakened.

## Findings

1. **No ported test weakened.** The diff touches Rust code in two files only. In `apply_schema_failure_tests.rs` one comment changes its citation (PLAN.md section 4 to FACTORY.md, "Tests that need PostgreSQL"); no code changes. `check_table_failure_tests.rs` only gains lines (a helper, an assertion function and two tests); no line is removed. `schema_check_tests.rs`, `schema_sql_tests.rs`, `table_name_tests.rs`, `apply_schema_tests.rs`, `tests/` and the golden file are unchanged.
2. **The new tests say they have no Go test, and their texts follow Go's format strings.** `given_the_indexes_query_fails_then_the_error_names_the_catalogue_read` and `given_the_constraints_query_fails_then_the_error_names_the_catalogue_read` each begin with a "No Go test" comment. Both assert the whole text `postgresstore: reading the catalogue of table <t>: <server message>`, which is `schema_check.go:29` (`"postgresstore: reading the catalogue of table %s: %w"`) with the cause written as the MAPPING `cause_text` row records (server message without `pq: `). They also assert the `CatalogueQuery` variant and that `source()` is a `tokio_postgres::Error` holding a database error, which follows Go's `%w`. The way each test makes a query fail fits Go's queries. A `pg_index` table in the session schema breaks only the indexes query, which uses `pg_index i` and `i.indexrelid` (`schema_check.go:97-100`). A raising `pg_get_constraintdef` breaks only the constraints query (`schema_check.go:64`). Go's `readTableCatalogue` runs columns, then indexes, then constraints, so each failure comes after the earlier queries have passed, as the comments say. Nothing they assert goes against Go's source.
3. **Note 1 of the second review (stale MAPPING sentence) is addressed.** The `dropRetiredColumns` row now says that a test tells the lock from no lock, and names `apply_schema_failure_tests.rs`. That matches `given_another_session_reading_the_table_when_applied_then_the_lock_step_times_out`. The new `lock_timeout` comment cites FACTORY.md, which now records the E0 measurement (1 ms timeout, refused after 1.97 ms).
4. **Note 2 of the second review (testutil fixture test with no row) is addressed, by tracking.** `TIDY.md`, "2026-12-02, slice E1", note 1, says that `TestPostgresTableFromEnv_GivenALongTestName_CreatesEveryIndexOfApplySchema` tests Go's fixture, has no MAPPING row yet, and goes with the `gotoes-testkit` port (with A8). There is still no MAPPING row. It stays outside this slice and is not counted against it, but the testkit slice must add the row or port the test.
5. Factory changes (`FACTORY.md`, `scripts/test-postgres`, `.config/nextest.toml`) change only comments and citations: the deadlines stated in `nextest.toml` now match the script (10 s initdb, 5 s start or stop). Test behaviour does not change.
6. TIDY note 2 (no test of `check_table` with an empty table name, to come with the store's start) is not a Go test: Go has no test of `checkSchema` with an empty name. It is not a fidelity gap.

## Go tests and their status

### `postgresstore/apply_schema_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | ported | `apply_schema_tests::given_no_table_when_applied_then_the_schema_check_passes`. Asserted through `check_table`, not `Store.Start`, as the review brief allows (MAPPING, section "slice E1"). |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | ported (stronger) | `given_an_applied_table_when_applied_again_then_the_catalogue_is_unchanged`. It uses the same catalogue queries as Go's `readCatalogue`, and also asserts the number of columns, indexes and constraints (12/8/2). |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds` | ported in part; rest not applicable | Retired-column shape: `given_a_retired_column_when_applied_then_the_schema_check_passes`, which asserts refused before and passes after. The naive-timestamp and origin shapes: MAPPING row `migrateTimestamps ... migrateOrigin` (left out, PLAN.md section 2). |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference` | ported (stronger) | `given_a_table_of_the_old_sql_file_shape_when_applied_then_it_fails_naming_owner_and_the_check_names_every_difference`. Uses the same DDL. Go asserts that the error contains the table name and "owner"; Rust asserts the whole text, `create table <t>: column "owner" does not exist`, and that the source is SQLSTATE 42703. All five of Go's check substrings are asserted, through `check_table`. |

### `postgresstore/erase_on_newer_migration_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenANewTable_WhenInspected_ThenHasNoEraseOnNewerColumn` | ported | `given_a_new_table_when_inspected_then_it_has_no_erase_on_newer_column`. It also asserts that `owner` exists, which shows the helper query works. |
| `TestApplySchema_GivenTheEraseOnNewerColumnAndItsIndex_WhenRunTwice_ThenBothAreDropped` | ported | `given_the_erase_on_newer_column_and_its_index_when_run_twice_then_both_are_dropped`. The column, the partial index and the row are the same, with the values renamed to the quote domain. It applies twice and asserts that the column is gone, the index is gone and the row count is 1. |

### `postgresstore/timezone_migration_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenANewTable_WhenInspected_ThenTimeColumnsStoreInstants` | ported | `given_a_new_table_when_inspected_then_time_columns_store_instants`. Exact equality on both `data_type` values. |
| `TestApplySchema_GivenLegacyNaiveUTCValues_WhenRunTwice_ThenItMigratesThemToTheSameInstants` | not applicable | MAPPING row `migrateTimestamps` (`timestamp_migration.go`) ..., status left out, which names this test. PLAN.md section 2. |
| `TestApplySchema_GivenACreatedTimeIndex_WhenATimeComparisonIsExplained_ThenTheIndexIsUsable` | ported | `given_a_created_time_index_when_a_time_comparison_is_explained_then_the_index_is_usable`. Same transaction, `SET LOCAL enable_seqscan = off`, a time parameter an hour ago, and the same two plan assertions. |

### `postgresstore/start_schema_check_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenNoTable_ThenTheErrorNamesTheTable` | ported (stronger) | `schema_check_tests::given_no_table_then_the_error_names_the_table`. It asserts the whole text (which holds the table name, "does not exist" and "ApplySchema"), the variant, and that the error has no source. |
| `TestStart_GivenATableThatDiffersFromApplySchema_ThenTheErrorNamesTheTableAndEveryDifference` | ported | `given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference`. All 9 `schemaBreaks` cases are present, with the same names, statements, `alterFails` and wanted substrings; Rust uses quote-domain values in the invalid-index rows. For each case it asserts the table name, every wanted substring, and that the catalogue is unchanged ("Start changed the table", asserted of `check_table`). The cases run in a loop in one test instead of as subtests, and each assertion message names its case. |
| `  case: a missing column` | ported | same test |
| `  case: a differently typed column` | ported | same test |
| `  case: a nullable column that must be NOT NULL` | ported | same test |
| `  case: a retired column` | ported | same test |
| `  case: a missing index` | ported | same test |
| `  case: an index on other columns` | ported | same test |
| `  case: a unique index with the right name and columns` | ported | same test |
| `  case: an invalid index` | ported | same test. Go matches `alterFails` against `pq: <message>`; Rust matches it against the server message. Equivalent. |
| `  case: a missing unique constraint` | ported | same test |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported | `given_a_column_the_operator_added_then_the_check_passes` |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds` | ported, with a different input; part not applicable | `given_a_failed_check_when_the_schema_is_fixed_then_the_check_passes`. Go drops the column `origin_agent`, which only Go's origin migration (left out) puts back. Rust drops `idx_<t>_created`, which `apply_schema` puts back. The behaviour, refused and then passing after apply, is the same. The `requireLiveReadFails(ErrStoreNotStarted)` assertion is deferred to the store slice by the MAPPING row "`TestStart_GivenATableThatDiffersFromApplySchema_...` ... the store's state after a refused start, which comes with the store". The store slice must carry this assertion. |

### `postgresstore/schema_sql_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | ported | `schema_sql_tests::given_a_fresh_schema_when_applied_then_go_schema_sql_matches_apply_schema_column_by_column_and_index_by_index`. Two new schemas, `events` in each, the same catalogue queries as Go's `readCatalogue`, the two non-empty assertions, and full equality. The golden file is identical to Go's. |

### `postgresstore/table_name_test.go` (ApplySchema half)

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_IsRefusedByTheConstructorAndApplySchema`, ApplySchema half | ported | `table_name_tests::given_a_name_that_is_not_an_unquoted_identifier_then_apply_schema_refuses_it_with_the_validation_error`. For each case it asserts that `apply_schema`'s text equals `validate_table_name`'s, plus one substring. All of Go's substrings for each case are asserted on `validate_table_name` in `tests/names_and_schema/table_name_tests.rs` (from an earlier slice). Together these assert what Go asserts. Go's unconnected DB is replaced by a closed client, with the control `given_a_valid_name_and_a_closed_connection_then_apply_schema_fails_creating_the_table`. The case count is 15 of Go's 16. |
| `  case: not UTF-8` | not applicable | MAPPING row "a table name that is not UTF-8" (left out). |
| constructor half; `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted` (constructor) | not applicable here | MAPPING row "`New`, `NewWithTable`, `validateConfig`": deferred to the store slice. |

### Other Go tests that exercise ApplySchema or the check's queries

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestApplySchema_GivenARealisticScopeWhenTheBoundaryLookupIsExplainedThenTheOwnerSchemaSequenceIndexIsUsed` (`from_latest_schema_type_test.go`) | ported (at `f5fa306`) | `apply_schema_tests::given_a_realistic_scope_when_the_boundary_lookup_is_explained_then_the_owner_schema_sequence_index_is_used`. Unchanged since the second round. |
| `TestFromLatestSchemaTypeContract` (`from_latest_schema_type_test.go`) | not in this slice | A store contract test (reads with `FromLatestSchemaType`), not ApplySchema; it comes with the slice that ports that read. |
| `TestPostgresOriginMigration_GivenALegacyRow_WhenMigrated_ThenOnlyTheLegacyRowGetsTheSentinel` (`origin_integration_test.go`) | not applicable | MAPPING row `migrateTimestamps ... migrateOrigin` (left out), which names it. |
| `TestPostgresTableFromEnv_GivenALongTestName_CreatesEveryIndexOfApplySchema` (`internal/testutil/postgres_env_test.go`) | outside the slice | Tracked in TIDY.md (finding 4). |
| ApplySchema used only as set-up (`store_extended_test.go`, `notify_failure_test.go`, `origin_integration_test.go` round-trip and idempotency, `unreachable_recovery_test.go`, `replica_job_topology_test.go`, `at_least_sequence_internal_test.go`, `buffer_cost_test.go`, `append_statement_shapes_test.go`, `append_statement_bench_test.go`) | not in this slice | They test other behaviour and come with the slices that port it. |

## Rust tests with no Go test

| Rust test | Supported by |
|---|---|
| `given_a_table_with_naive_timestamps_and_no_origin_when_applied_then_the_check_still_refuses_it` | Go's behaviour is different here (Go migrates such a table). The Rust behaviour comes from PLAN.md section 2 and the MAPPING row (left out). The expected texts match Go's `columnDifferences` and "missing column" sentences, which P5 ported. |
| `given_a_closed_connection_then_the_error_says_which_query_failed` | Go source `schema_check.go:22` (`postgresstore: checking whether table %s exists: %w`). "connection closed" is tokio-postgres's text, recorded in MAPPING (`cause_text` row). |
| `given_a_valid_name_and_a_closed_connection_then_apply_schema_fails_creating_the_table` | Go source `apply_schema.go` (`create table %s: %w`). It is the control for the table-name test. |
| `driver_error::tests::given_an_error_with_causes_then_the_text_holds_each_cause` | Go's `%w` chain format. MAPPING `cause_text` row. |
| `public_api` `ApplySchemaError` traits and the database test | MAPPING row for `ApplySchemaError` (`Send`, `Sync`, `Error`). |
| `apply_schema_failure_tests::given_another_session_reading_the_table_when_applied_then_the_lock_step_times_out` | Go source `retired_columns.go:33` (`lock events table for retired column migration: %w`). Comment says "No Go test". Asserts the whole text and SQLSTATE 55P03. |
| `apply_schema_failure_tests::given_a_view_on_the_retired_column_when_applied_then_the_drop_step_fails` | Go source `retired_columns.go:42` (`drop retired columns: %w`). "No Go test". |
| `apply_schema_failure_tests::given_a_commit_the_database_refuses_when_applied_then_the_commit_step_fails` | Go source `retired_columns.go:45` (`commit retired column migration: %w`). "No Go test". |
| `apply_schema_failure_tests::given_a_connection_lost_before_the_migration_begins_when_applied_then_the_start_step_fails` | Go source `retired_columns.go:26` (`start retired column migration: %w`). "No Go test". "connection closed" is tokio-postgres's text (MAPPING `cause_text` row). |
| `check_table_failure_tests::given_a_table_in_a_schema_of_its_own_then_the_check_passes` | Go source `schema_check.go`: the queries take the unqualified name, so the table is found through `search_path`. "No Go test". |
| `check_table_failure_tests::given_a_catalogue_query_that_fails_then_the_error_names_the_catalogue_read` | Go source `schema_check.go:29` (`postgresstore: reading the catalogue of table %s: %w`). "No Go test". |
| `check_table_failure_tests::given_an_exists_query_that_fails_on_the_server_then_the_error_holds_the_server_message` | Go source `schema_check.go:22`. "No Go test". |
| `check_table_failure_tests::given_the_indexes_query_fails_then_the_error_names_the_catalogue_read` | Go source `schema_check.go:29` and the indexes query `schema_check.go:97-100`. "No Go test". New at `1bbe625`. |
| `check_table_failure_tests::given_the_constraints_query_fails_then_the_error_names_the_catalogue_read` | Go source `schema_check.go:29` and the constraints query `schema_check.go:64`. "No Go test". New at `1bbe625`. |

The assertions that `source()` is the driver's error, or is none for a refusal, follow Go's `%w` wrapping and Go's unwrapped refusals, as MAPPING records.
