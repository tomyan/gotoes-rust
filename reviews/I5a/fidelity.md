Commit: 90e1e754e3670bf951ac8b1cc286fc2febaba201
Verdict: pass

Fidelity review of slice I5a (crate `gotoes-postgres`) after it was brought up to main. The base is `f3bf678` (main after slice I1). `9921f3a` merges main into the slice, and `90e1e754e3670bf951ac8b1cc286fc2febaba201` removes `handover/I5a.md`. The Go reference is `/home/user/gotoes` at `d9c89c7`. This pass checks that every test the confirm pass on `eee506c` accounted for is still present and asserts as much. Slice I1's own buffer test changes were reviewed in slice I1 and are not reviewed again here.

`timeout 300 cargo nextest run -p gotoes-postgres`: 430 tests, 430 passed.

## What the merge changed in this slice's tests

Nothing.

- **Same changes as before the merge.** The slice changes the crate in exactly the same way on both sides of the merge:
  - `git diff 6fbc6a0 eee506c -- crates` (the slice against its old base): 78 files, +2,427 −987.
  - `git diff f3bf678 90e1e754 -- crates` (the slice against the new base): 78 files, +2,427 −987.
  - Comparing the added and removed lines of the two diffs finds no difference.
- **No file overlap.** No file that slice I1 changed between `6fbc6a0` and `f3bf678` (eight files under `src/buffer/` and `src/internal_row/tests.rs`) is changed by this slice. No reference file this slice reads changed: `postgres_names`, `postgres_erasure`, `postgres_append`, `postgres_records`, `postgres_schema_check` and `postgres_reader_error`.
- **Test names.** I compared the test list at `90e1e754` with the list at `67590438`; `eee506c` added and removed no tests. 4 names are gone and 1 is new, all in `buffer::tests` and all from slice I1:
  - gone: `golden::every_script_gives_the_stats_floor_and_reads_go_recorded_after_each_step`, `prefill::given_a_floor_wrapped_to_the_highest_…`, `prefill::given_an_early_stop_at_the_lowest_sequence_…` and `reader_buffer::given_sequences_below_zero_…`;
  - new: `golden::every_script_with_entries_from_one_gives_the_stats_floor_and_reads_go_recorded_after_each_step`.

  None of them is a test this slice's review accounted for.
- **The `buffer_stats_test.go` ports.** The tests in `buffer::tests::reader_buffer` (lines 57 and 67) and `buffer::tests::event_buffer` (line 42) are still present. Slice I1 changed them only by reading `metadata.seq.get()`. `tests/buffer_stats_api.rs` is unchanged.

Nothing is missing or weakened. The tables below are the `eee506c` pass's, and they still hold.

## The findings of the first pass (on `67590438`)

All three stay resolved, with the same code as at `eee506c`:
1. The schema-check cases with a refused table name are checked for `quotes_in_place`, and all 4,910 cases are compared.
2. The append cases with a refused table name are built for `quote_events_in_place`, and all 58 are compared.
3. The cause's error value through `record` is checked with `std::ptr::addr_eq`.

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
| `…GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_…` (attempt 2, same Since, its own cause: code 42501) | ported (the counts; the cause is the attempt's own error value, checked with `std::ptr::addr_eq`) | `reader_failure::tests::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them` |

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
| `postgres_append.json`: 56 with accepted names | ported | `append_statement_sql::tests` |
| same: `Quote_Events` / `"Delivery"."Quote_Events_seq_seq"` and ` quote's {data} {values} ` / ` sequence's {table} {sequence_name} ` | ported, with `quote_events_in_place` substituted in Go's text | `append_statement_sql::tests` via `accepted_cases()` |
| `postgres_records.json`: checkpoint loads (68 with a refused table) | ported, with `quote_events` substituted and Go's text rewritten to match | `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it` and `the_four_times_go_accepts_outside_rfc_3339_are_refused_as_not_decoding` |
| same: gap-marker messages (`"Quote Events"`, `delivery.quote_events`) | ported, substituted as above | `gap_marker::tests::every_golden_message_is_the_text_go_builds` |
| `postgres_schema_check.json`: 3,118 cases with accepted names | ported | `schema_check::golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order` |
| same: 1,792 cases with the six refused names | ported, with `quotes_in_place` substituted in the catalogue's index and constraint names and in Go's text | the same two tests (`in_place == 1792`) |
| `postgres_reader_error.json`: steps, retry_delays, runs (101 failures, 4 successes), levels (4·2·11·16·2), 15 records, constants | ported | `reader_error::tests`, `reader_failure::table_tests`, `reader_error_log::table_tests`, `database_tests::reader_error_tests::given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing` (moved from `tests/internals/log_table.rs`) |

## Rust tests with no Go support

None found. The new tests are of two kinds:
- **Idiom of the approved public surface:** `TableName` constructors, traits and `Display` padding; the `Error` enum and `?` conversion; `ApplySchemaError` variants; `Next` / `ErasureReport` matching; `public_api.rs`.
- **Backed by Go source:**
  - `given_a_stopped_erase_step_then_it_is_logged_as_the_reader_stopped`: `logReaderError` checks `Unrecoverable` first.
  - `given_a_failed_erasure_run_then_the_previous_age_is_written_as_go_writes_its_field`: `lastOverdue = overdue`, and `erasureOverdue` returns 0 on error.
  - `given_a_step_other_than_erase_then_the_overdue_rule_does_not_hold`: Go's erasure fields are zero off the erase step.
  - `given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order`: `errors.Join` with `errors.As`.
