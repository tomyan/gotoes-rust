Commit: 67590438ed5bab08a4128918b481d655b387cd75
Verdict: fail

Fidelity review of slice I5a (crate `gotoes-postgres`), base `6fbc6a026766dc5a8c6a51bdcf4f0d18c2e95f9c`, Go reference `/home/user/gotoes` at `d9c89c7`.

`timeout 300 cargo nextest run -p gotoes-postgres`: 433 tests, 433 passed. The base has 416. I compared the list of test names at both commits. I diffed every moved or rewritten test file against its base version, and counted the reference-file cases each rewritten golden test now skips.

## Summary

Two findings make the verdict fail. Both come from the same rewrite: a reference case whose table name `TableName` refuses is now skipped as a whole, even where the case's other inputs are checked nowhere else.

1. **Weakened: `golden/postgres_schema_check.json`.** 1,792 of the 4,910 cases are now skipped. 881 of their catalogue inputs (distinct case names) appear only with a refused table name, so `check_schema` is no longer compared with Go on them at all. 18 of these are catalogues Go accepts. Whole families of cases are gone: for example, every "… named with public. in front" case (23), and many whitespace variants of column types and defaults.
2. **Weakened: `golden/postgres_append.json`.** 2 of the 58 cases are skipped. They are the only reference cases with a sequence name that is not plain: `"Delivery"."Quote_Events_seq_seq"` and ` sequence's {table} {sequence_name} `. Go's recorded text for these sequence names is no longer compared. The hand test that remains checks the Rust builder only against itself.

A third, minor finding:

3. **Weakened: the `ReaderProblem` record tests.** They no longer assert that a cause's SQLSTATE comes through `record`. At the base they compared the whole cause, text and SQLSTATE. Now they compare the text only.

Nothing is missing. Every other Go test and table case is ported, or owed to a later slice by a `MAPPING.md` row.

## `postgresstore/table_name_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted`: all 4 cases (events, `_events`, `events_2026_v1`, 32 × `t`) | ported (`TableName` half) | `table_name::tests::an_unquoted_identifier_that_fits_is_accepted`. The constructor half, a store per name, is owed: `MAPPING.md` row "`New`, `NewWithTable`, `validateConfig`" (not yet mapped). |
| `TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_…`: upper case, upper case after first, hyphen, space, double quote, semicolon, dot | ported | `table_name::tests::a_name_that_is_not_an_unquoted_identifier_is_refused`; also `database_tests::table_name_tests::given_a_name_that_is_not_an_unquoted_identifier_then_no_table_name_is_made_for_apply_schema` |
| same: leading digit, empty, non-ASCII (two cases), literal U+FFFD | ported | `table_name::tests::a_name_with_a_leading_digit_or_no_bytes_or_a_byte_outside_ascii_is_refused`; also the database test above |
| same: 33, 63 and 64 bytes | ported | `table_name::tests::a_name_whose_longest_index_name_is_over_63_bytes_is_refused`; also the database test above |
| same: "not UTF-8" | not applicable | `MAPPING.md` row "a table name that is not UTF-8" (left out) |
| same: constructor and `ApplySchema` refuse with the same text; `store` is nil | not applicable / owed | One check here: making a `TableName`, which `apply_schema` takes (`MAPPING.md` row "`ApplySchema`, the migrations, …", slice I5a). The constructor half is owed (row "`New`, `NewWithTable`, …"). |

## `postgresstore/table_name_internal_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames` | ported | `table_name::tests::the_derived_identifiers_are_the_schema_index_and_constraint_names` |
| `TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex` | ported | `table_name::tests::the_longest_derived_identifier_is_the_owner_schema_type_seq_desc_index` |

## `postgresstore/apply_schema_test.go`

The bodies are unchanged from the base apart from types. The slice adds matches on the `ApplySchemaError` variant in `apply_schema_failure_tests`, which strengthens them.

| Go test | Status | Rust |
|---|---|---|
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | ported | `database_tests::apply_schema_tests` (line 16) |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | ported | `database_tests::apply_schema_tests` (line 33) |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds` | ported for the retired column; the timestamp and origin migrations are not applicable | `database_tests::apply_schema_tests` (lines 54, 84), `schema_check::tests` (line 334). `MAPPING.md` row "`migrateTimestamps` … `migrateOrigin` …" (left out). |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_…` | ported | `database_tests::apply_schema_tests` (line 128), `schema_check::tests` (line 402) |

## `postgresstore/reader_error_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestReaderRetryDelay_DoublesFromOneSecondToAMinute`, 7 cases | ported | `reader_failure::tests::given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute`; also `reader_failure::table_tests::given_every_attempt_of_the_table_then_the_delay_is_gos` |
| `TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_…` (WARN, table, watermark, attempt, retry_in, since, error) | ported | `reader_error_log::tests::given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure` |
| `TestDefaultOnReaderError_GivenACheckpointFailure_ThenItSaysLiveReadsGoOn` | ported | `reader_error_log::tests::given_a_checkpoint_failure_then_it_says_live_reads_go_on` |
| `TestDefaultOnReaderError_GivenAReadFailure_ThenItSaysLiveReadsWait` | ported | `reader_error_log::tests::given_a_read_failure_then_it_says_live_reads_wait` |
| `TestDefaultOnReaderError_GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError` | ported | `reader_error_log::tests::given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error`. There is one record, so its level being Error covers Go's "no WARN". |
| `TestDefaultOnReaderError_GivenAnUnrecoverableFailure_…` | ported | `reader_error_log::tests::given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped` |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhen…`, all 8 cases | ported | `reader_error_log::tests::given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue`. Each case has the same inputs and level, and the message, table, step, attempt and retry_in are checked. |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge` | ported | `reader_error_log::tests::given_a_failed_erasure_run_then_it_names_the_overdue_age` |

## `postgresstore/shared_reader_retry_test.go` (the counts asserted on `ReaderProblem`)

`MAPPING.md` line 303 owes the database halves of these tests to the reader slices.

| Go test | Status | Rust |
|---|---|---|
| `…GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_…` | owed (database) | `MAPPING.md` line 303 |
| `…GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTime…` (attempts 1, 2; one Since; RetryIn 1 s, 2 s) | ported (the counts) | `reader_failure::tests::given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay`. It now also asserts `next` on each record. |
| `…GivenNoOnReaderError_WhenItsQueriesFail_…` | owed (database) | `MAPPING.md` line 303 |
| `…GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_…` (attempt 2, same Since, own step, watermark) | ported (the counts) | `reader_failure::tests::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them` |
| `…GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_…` (attempt 2, same Since, RetryIn 1 s) | ported (the counts) | `reader_failure::tests::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again` |
| `…GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_…` (attempt 2, same Since, its own cause: code 42501) | **weakened (minor)**, finding 3 | `reader_failure::tests::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them` |

## `postgresstore/health_log_agreement_internal_test.go` (the logging half)

| Go test / case | Status | Rust |
|---|---|---|
| `TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_…`: 3 steps × 4 durations | ported (log against the shared rule; health is not ported yet) | `reader_error_log::tests::given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation` |
| `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_…`: all 6 cases | ported (as above) | `reader_error_log::tests::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds` |

## `postgresstore/notification_channel_test.go` (the parts with no database)

| Go test | Status | Rust |
|---|---|---|
| `TestAddEvent_GivenAStoreOnItsOwnTable_…Notified` and `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_…Notified` | ported (statement); the database half is in `database_tests::append_tests::notify_tests` | `notification::tests::given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence` |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_…HighestSequence` | ported (statement); database half as above | `notification::tests::given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence` |
| `TestAddEventBatch_GivenALiveStream_…` | owed | `MAPPING.md` rows at lines 246 and 419 (with slice E5) |
| `awaitListenOn`'s `LISTEN` text | ported | `notification::tests` (listen statement) |

## `postgresstore/buffer_stats_test.go`

Not changed by the slice beyond the public type. `buffer::tests::reader_buffer` (lines 57, 67) and `buffer::tests::event_buffer` (line 42) still cover both Go tests. `tests/buffer_stats_api.rs::the_default_buffer_stats_are_all_zero` still checks every field of the default.

| Go test | Status | Rust |
|---|---|---|
| `TestBufferStats_GivenAStartedStoreWithAppends_…` | ported | `buffer::tests::reader_buffer` (line 67) |
| `TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero` | ported | `buffer::tests::reader_buffer` (line 57), `buffer::tests::event_buffer` (line 42), `tests/buffer_stats_api.rs::the_default_buffer_stats_are_all_zero` |

## Reference files

| File, cases | Status | Rust |
|---|---|---|
| `postgres_names.json`: validation, all 417 | ported | `table_name::golden_tests::validation_accepts_what_go_accepts_and_refuses_with_gos_text` |
| same: derived, longest, `%q`, 256 byte descriptions, all cases | ported | `table_name::golden_tests` |
| same: channel and `createTableSQL` for the 87 accepted names (25 with SQL) | ported | `the_notification_channel_is_gos`, `the_schema_text_is_gos_byte_for_byte` |
| same: channel and SQL for the 330 refused names (138 with SQL) | not applicable | These cases differ only in the table name, and a `TableName` cannot hold a refused name. `MAPPING.md` section intro (decision 21), rows "`createTableSQL`" and "`Store.notificationChannel`" (line 239). |
| `postgres_erasure.json`: erase_expired, erasure_overdue, erase_aggregate, notify (15 refused names each), listen | ported for accepted names; not applicable for the refused ones | `erasure::golden_tests`, `notification::tests`. Each refused case has the same other inputs as an accepted case, so no input is lost. `MAPPING.md` "Erasure SQL and notifications" intro. |
| `postgres_append.json`: 56 accepted | ported | `append_statement_sql::tests` |
| same: `Quote_Events` / `"Delivery"."Quote_Events_seq_seq"` and ` quote's {data} {values} ` / ` sequence's {table} {sequence_name} ` | **weakened**, finding 2 | skipped by `accepted_cases()` |
| `postgres_records.json`: checkpoint loads (68 with a refused table) | ported, with `quote_events` substituted and Go's text rewritten to match | `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it` and `the_four_times_go_accepts_outside_rfc_3339_are_refused_as_not_decoding` |
| same: gap-marker messages (`"Quote Events"`, `delivery.quote_events`) | ported, substituted as above | `gap_marker::tests::every_golden_message_is_the_text_go_builds` |
| `postgres_schema_check.json`: 3,118 cases with accepted names | ported | `schema_check::golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order` |
| same: 1,792 cases with the six refused names | **weakened**, finding 1 | skipped (`refused == 1792`) |
| `postgres_reader_error.json`: steps, retry_delays, runs (101 failures, 4 successes), levels (4·2·11·16·2), 15 records, constants | ported | `reader_error::tests`, `reader_failure::table_tests`, `reader_error_log::table_tests`, `database_tests::reader_error_tests::given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing` (moved from `tests/internals/log_table.rs`) |

## Findings

### 1. Schema-check reference cases with a refused table name are dropped, together with catalogues checked nowhere else (weakened)

`crates/gotoes-postgres/src/schema_check/golden_tests.rs`, `Case::table_name` / `rust_error`: a case whose table is one of `""`, `Quotes`, ` quotes `, `delivery.events` or the two names too long to derive from is skipped, and only the count is asserted (`assert_eq!(refused, 1792, …)`). At the base, all 4,910 cases were compared.

The generator gives each catalogue variant to one or two tables. Grouping the cases by `name` shows 881 variants that appear only with a refused table, so this commit compares none of them with Go. They include 18 cases where Go's `checkSchema` accepts the catalogue. Two examples are `the retired column named with public. in front` and `column seq of the type with "\v" at the end`. Whole families appear only with refused names, such as every `… named with public. in front` case (23) and every `column <c> named with <quote> at the start/end` case.

These catalogues reach `check_schema` with any accepted name. Only the name is a Go construct with no Rust form. So `MAPPING.md` row 322, which says these cases are "checked as refused", accounts for the table name but not for the catalogues dropped with it.

Fix: do what the slice already does for checkpoint loads and gap markers. Run each refused-name case with an accepted name in its place, and rewrite the table name in Go's expected text (the prefix and the derived `idx_<table>_…` / `<table>_…` names). Or have the generator give those catalogues an accepted name.

### 2. The two append reference cases with sequence names that are not plain are no longer compared with Go (weakened)

`crates/gotoes-postgres/src/append_statement_sql/tests.rs`, `accepted_cases()`: the cases for `Quote_Events` and ` quote's {data} {values} ` are skipped. These are the only cases in `postgres_append.json` whose sequence name is not plain: `"Delivery"."Quote_Events_seq_seq"` and ` sequence's {table} {sequence_name} `. The 56 accepted cases have just two sequence names, both plain.

The sequence name is not checked in either language, so it is reachable in Rust. Go's byte-for-byte text for these sequence names (for example `nextval('"Delivery"."Quote_Events_seq_seq"')`) is no longer compared. `given_a_sequence_name_that_is_not_a_plain_identifier_when_built_then_it_is_written_as_given` uses other names and compares the builder only with its own placeholder output, not with Go. `MAPPING.md` row 189 records the table half ("checked as refused"); the sequence half is lost.

Fix: substitute an accepted table name and rewrite the two occurrences in Go's text, as is done for gap markers.

### 3. `record` tests no longer show that a cause's SQLSTATE comes through (weakened, minor)

`crates/gotoes-postgres/src/reader_failure/tests.rs`:
- At the base, `given_a_first_failure_…` expected `sqlstate: Some("08006")`, and `given_a_second_failure_with_another_step_and_cause_…` asserted `recorded.err == fill.err` with `Some("25006")`. That was the port of the Go assertion that the second attempt carries its own cause, code 42501.
- Now both use `cause()`, which has no SQLSTATE. The second test compares `recorded.cause.to_string()` only.

The text still tells the two causes apart, so the "own cause" count holds. But no test now shows that `record` keeps the cause's error values. A database-free check is possible: build the attempt's cause around a distinct error value and assert that `recorded.cause.source()` is that value (`std::ptr::addr_eq`), as `given_a_cause_when_cloned_then_the_clone_shares_its_error_values` does.

## Rust tests with no Go support

None found. The new tests are of two kinds:
- **Idiom of the approved public surface:** `TableName` constructors, traits and `Display` padding; the `Error` enum and `?` conversion; `ApplySchemaError` variants; `Next` / `ErasureReport` matching; `public_api.rs`.
- **Backed by Go source:**
  - `given_a_stopped_erase_step_then_it_is_logged_as_the_reader_stopped`: `logReaderError` checks `Unrecoverable` first.
  - `given_a_failed_erasure_run_then_the_previous_age_is_written_as_go_writes_its_field`: `lastOverdue = overdue`, and `erasureOverdue` returns 0 on error.
  - `given_a_step_other_than_erase_then_the_overdue_rule_does_not_hold`: Go's erasure fields are zero off the erase step.
  - `given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order`: `errors.Join` with `errors.As`.

## Observations (not findings)

- `MAPPING.md` row 361 (gap marker) says the refused-name cases "are checked as refused". The test does more: it substitutes `quote_events` and still checks the sequence, time and id. Row 365 (`watermark_of_checkpoint`) does not mention the 68 substituted checkpoint cases. The rows could say what the tests do.
- `append_statement_sql::keyword_and_shape_tests`: key-word variants that are not lower case are no longer built as the table. They are still built as the sequence, and the table dimension is not applicable by type.
- Moved files: `tests/internals/*` became `src/reader_error/golden_tests.rs`, `src/reader_failure/{tests,table_tests}.rs`, `src/reader_error_log/{tests,table_tests}.rs` and `src/reader_error/tests.rs`. `tests/names_and_schema/*` became `src/table_name/{tests,golden_tests}.rs`, `src/schema/tests.rs` and `src/go_quote/tests.rs`. Apart from findings 1–3, each keeps every assertion of its base version, adapted to the new types. The SQLSTATE log check moved to `database_tests::reader_error_tests`, where it now uses a real server error.
