Commit: 596178ddd11e5f4e4726533228f31957cf0d7221
Verdict: pass

# Confirm pass at 596178d

Reviewed `git diff 50874b4 596178d`. The only code change is test code and the doc comment of `ReaderFailure::age`. Ran `cargo nextest run -p gotoes-postgres` at 596178d, with the PostgreSQL setup script: 439 run, 439 passed (one more than at 50874b4, the new test).

- **Note 1 is resolved.** `reader_error_log/table_tests.rs` `given_the_whole_records_with_a_watermark_below_zero_then_every_other_attribute_is_gos` builds each of the 3 records whose watermark is -3, through `GoReaderError::to_rust_with_watermark(None)`. Every other field is read from Go's input as `to_rust` reads it, the `Instant`s included. The test compares the level and the message with Go's. It compares every attribute except `watermark` by key and value, in Go's order: the same filter is applied to both sides, so their order is unchanged. It asserts the count 3. The values that only those records hold are compared with Go's again: the sub-microsecond time, attempt 9, the 90 s retry and the 120 s and 180 s overdue ages. Only the watermark, which has no Rust form, is left out. `to_rust` now calls `to_rust_with_watermark(watermark(self.watermark))`, which is the same as before.
- **Note 2 is resolved.** The intro to MAPPING "Reader errors and back-off (slice P9)" now says the 3 records are compared on every attribute but the watermark. TIDY 2026-12-04 item 2 now says the same.
- **3b511d6** changes only text. It rewrites the MAPPING row "Go's buffer driven with sequences of 0 and below" to state the replay's filter: entries at 1 or above, covered watermarks at 0 or above, 51 scripts, 1881 steps, 21 reads not made. That matches what `golden.rs` does and what I counted against the JSON in round 1. It also rewrites the doc of `ReaderFailure::age`, which states the rules of `default_log_level` (`problem_escalated` at five minutes for a recoverable read, fill or checkpoint attempt; `erasure_overdue_alerting` over an hour when the overdue age is unknown). Neither change touches a test.

In the round-1 table below, the row for the 3 "other values" records is now **ported** (every attribute but the watermark; the watermark is not applicable). Round-1 notes 1 and 2 are resolved. No Go test or table case is missing or weakened.

# Round 1, at 50874b4 (kept as written)

# Fidelity review, slice I5b

Base `ba372f0`, Go reference `/home/user/gotoes` at `d9c89c7`. Method: read the whole diff of every test file the slice changes (`git diff ba372f0 50874b4`), listed every Go test function in the named files, matched each to the Rust test that names it in a `// Go:` comment, and checked that no assertion or table case was removed except those with no Rust form. Replayed the left-out golden cases against the JSON with a script. Ran `cargo nextest run -p gotoes-postgres` at the commit, with the PostgreSQL setup script: 438 tests run, 438 passed.

## Go tests and their status

Rust paths are under `crates/gotoes-postgres/`. "Buffer's part" means the Go test runs against a database and only what it asserts about the buffer is ported (MAPPING.md, "Store buffer (slice P7)", the row for the tests of `buffer_*_test.go`; the rest is owed by slices E5 and E7).

### postgresstore/reader_error_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestReaderRetryDelay_DoublesFromOneSecondToAMinute (every case) | ported | `reader_failure/tests.rs` `given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute`; also `reader_failure/table_tests.rs` (51 generated delays) |
| TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_ThenItLogsAtWarnNamingTheFailure | ported | `reader_error_log/tests.rs` `given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure` |
| TestDefaultOnReaderError_GivenACheckpointFailure_ThenItSaysLiveReadsGoOn | ported | `given_a_checkpoint_failure_then_it_says_live_reads_go_on` |
| TestDefaultOnReaderError_GivenAReadFailure_ThenItSaysLiveReadsWait | ported | `given_a_read_failure_then_it_says_live_reads_wait` |
| TestDefaultOnReaderError_GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError | ported | `given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error` |
| TestDefaultOnReaderError_GivenAnUnrecoverableFailure_ThenItLogsAtErrorThatTheReaderStopped | ported | `given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped` |
| TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue (every case) | ported | `given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue` |
| TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge (every case) | ported | `given_a_failed_erasure_run_then_it_names_the_overdue_age` |

The slice changed these only from `ReaderError` to `ReaderFailure`, `watermark: 7` to `watermark(7)` (`Some`), and added the two `Instant`s, the same distance apart as the wall times. No case or assertion was removed.

### postgresstore/health_log_agreement_internal_test.go (the log half)

| Go test | Status | Rust test |
|---|---|---|
| TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError (every input) | ported (log half); health half not applicable, MAPPING P9 row for `healthTracker`/`evaluate` | `reader_error_log/tests.rs` `given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation`. `problem_escalated` now takes the `Instant`s; the same inputs and levels |
| TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError (every input) | ported (log half); health half not applicable, same row | `given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds`. Watermark 0 became `None`, as Go's 0 is |

### postgresstore/shared_reader_retry_test.go (the counts asserted on ReaderProblem)

| Go test | Status | Rust test |
|---|---|---|
| TestSharedReader_GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_... | not applicable: needs the reader and a database; MAPPING P9, paragraph "Go tests of this behaviour that need a database..." (owed by E5/E6) | none (no count asserted on `ReaderProblem`) |
| TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTimeAndTheBackOffBetweenThem | ported (the counts) | `reader_failure/tests.rs` `given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay` |
| TestSharedReader_GivenNoOnReaderError_WhenItsQueriesFail_ThenTheAttemptIsLoggedAtWarn... | not applicable: needs the reader; same MAPPING paragraph. The WARN level of a young problem is held by the reader_error_test.go ports | none |
| TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_ThenTheDeliveryProblemGoesOn | ported (the counts) | `given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them` |
| TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_ThenTheProblemGoesOnAndTheBackOffStartsAgain | ported (the counts) | `given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again` |
| TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_ThenTheProblemGoesOnWithThatCause | ported (the counts) | `given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them` |

The slice changed these only to pass `timestamp(...)` (wall and monotonic) and `watermark(n)`. `fields()` now also compares `age()`, so every comparison through it asserts more than before, not less.

### postgresstore/buffer_stats_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend | ported (buffer's part) | `buffer/tests/reader_buffer.rs` `given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them` (whole `BufferStats` compared, as before) |
| TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero | ported (the value; the store's part is owed by E5) | `buffer/tests/event_buffer.rs` `given_no_entries_then_every_stat_is_zero`, `buffer/tests/reader_buffer.rs` `given_a_new_buffer_then_every_stat_is_zero_and_a_read_finds_nothing`, `tests/buffer_stats_api.rs` `the_default_buffer_stats_hold_nothing_and_have_no_watermark` (Go's zeros are `None`, decision 25, MAPPING `BufferStats` row) |

### postgresstore/buffer_bound_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved | ported (buffer's part) | `event_buffer.rs` `given_three_times_the_bound_added_then_bytes_stay_at_the_bound_and_the_oldest_...` |
| TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_... | ported (buffer's part) | `event_buffer.rs` `given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_...`; `oldest > held` still asserted, on `held.start()` |
| TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt | ported | `event_buffer.rs` `given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it` |
| TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter | ported (buffer's part) | `reader_buffer.rs` `given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry`. The removed read at position -1 was a Rust-only case; Go's stream starts at 0, which is kept as `at(0)` (`None`). Not applicable for -1: MAPPING row "Go's buffer driven with sequences of 0 and below" |

### postgresstore/buffer_queued_count_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt | ported (buffer's part) | `reader_buffer.rs` `given_five_rows_when_a_stream_reads_each_in_turn_then_each_reports_the_entries_...` |
| TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted | ported (buffer's part) | `reader_buffer.rs` `given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted` |
| TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_... | ported (buffer's part) | `reader_buffer.rs` `given_one_row_taken_then_nothing_is_counted_above_it_until_the_next_row_is_taken` |

### postgresstore/buffer_prefill_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip | ported (buffer's part) | `prefill.rs` `given_the_newest_thousand_of_fifteen_hundred_rows_then_they_are_held_and_a_st...` |
| TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour | ported (buffer's part) | `prefill.rs` `given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_...` |
| TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder | ported (buffer's part) | same test as the fifteen-hundred-row one |
| TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint | ported (buffer's part) | `prefill.rs` `given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_flo...` |

### postgresstore/buffer_erase_test.go

| Go test | Status | Rust test |
|---|---|---|
| TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem | ported (buffer's part) | `erasure.rs` `given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buf...` |
| TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem | ported (buffer's part) | `prefill.rs` `given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row` |

### golden/postgres_buffer.json (generator `golden/gen/postgres_buffer_gen_test.go.txt`)

| Cases | Status | Rust test |
|---|---|---|
| 51 scripts, 1,881 steps: stats and floor after every step, and every read and drain at a position of 0 or above | ported | `buffer/tests/golden.rs` `every_script_with_a_rust_form_gives_the_stats_floor_and_reads_go_recorded_after_each_step` (counts asserted: 51, 1881, 21) |
| 2 scripts that cover a watermark below 0 ("the watermark is what cover was last given", 11 steps; "wide random from 0 with bound 1", 66 steps; 77 = 1958 - 1881, checked against the JSON) | not applicable: MAPPING row "Go's buffer driven with sequences of 0 and below"; TIDY 2026-12-04 item 2 | none |
| 21 reads or drains at a position below 0 in the kept scripts: the read's result | not applicable: same row and item. The stats and floor after each of these steps are still compared | the same test |
| Erase steps naming sequences below 1 (in kept scripts) | ported: those sequences are filtered out before `drop_erased`. Go's `eventBuffer.drop` and `erasedWhileReading` only act on sequences an entry has, and no kept script takes an entry below 1, so the filter changes no outcome; the stats and floor after each such step are still compared | the same test |

The earlier 53 scripts with entries at 1 or above lost only the two scripts and 21 read results above.

### golden/postgres_reader_error.json (generator `golden/gen/postgres_reader_error_gen_test.go.txt`)

| Cases | Status | Rust test |
|---|---|---|
| levels: 2,816 cases, level and message (all watermark 7) | ported | `reader_error_log/table_tests.rs` (count `4 * 2 * 11 * 16 * 2` asserted) |
| records: 12 of 15 whole records (watermark 7), every attribute key and value in order | ported | `reader_error_log/table_tests.rs` `given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order` (asserts `(15, 12)`); `database_tests/reader_error_tests.rs` `given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing` |
| records: the 3 "other values" records, watermark -3 | not applicable: TIDY 2026-12-04 item 2; MAPPING `postgresstore.ReaderError` row (`watermark: Option<Seq>`) | none (see note 1) |
| retry_delays: 51 | ported | `reader_failure/table_tests.rs` |
| runs: 5 runs, every recorded attempt (watermarks 0 to 37; 0 read as `None`) | ported; now also compares `age()` | `reader_failure/table_tests.rs` `given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it` (counts unchanged) |

### StoreError (no Go test; decision 4)

| Error | Status | Rust test |
|---|---|---|
| `TableNameError`, all three variants, kind `Other`, alone and inside `Error`; `is_store_closed` false | asserted | `src/error/tests.rs` `given_each_refused_table_name_then_its_kind_is_other_alone_and_in_the_crate_error`; `tests/public_api.rs` `given_only_public_items_then_each_table_name_refusal_has_the_store_error_kind_other` (through `&dyn StoreError`) |
| `ApplySchemaError`, all five variants, kind `Other`, alone and inside `Error` | asserted, on real failures from PostgreSQL | `CreateTable`: `database_tests/table_name_tests.rs` and `tests/public_api.rs` database test; `StartRetiredColumnMigration`, `LockForRetiredColumnMigration`, `DropRetiredColumns`, `CommitRetiredColumnMigration`: `database_tests/apply_schema_failure_tests.rs` via `assert_kind_other` |
| each error type implements the trait, `Send`, `Sync`, `'static` | asserted at compile time | `tests/public_api.rs` `given_the_error_types_then_each_is_a_store_error_an_application_can_send_and_box` (`StoreError` has `std::error::Error` as supertrait, so the former bound is kept) |

## Rust-only test changes (no Go test)

Each one changed or added, with what supports it:

- `event_buffer.rs` `first_above_is_the_index_of_the_first_entry_with_a_higher_sequence`: position -1 replaced by 1 (expected 0, right for entries 3, 4, 8, 9). -1 has no form (MAPPING row "sequences of 0 and below").
- `reader_buffer.rs` `given_a_floor_of_zero_then_only_a_negative_position_is_below_it`, renamed `given_no_floor_then_no_position_is_below_it`: the read at -1 is gone (no form); it now also reads at 1. Consistent with `sharedReader.read`.
- `prefill.rs` `given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`: the read at -1 is gone (no form).
- `prefill.rs` `given_an_early_stop_whose_oldest_row_is_the_first_sequence_then_there_is_no_floor` (new): supported by Go `shared_reader_buffer.go:120` (`floor = oldest - 1`, 0 for a row at 1).
- `reader_buffer.rs` `each_row_taken_raises_the_watermark_to_its_sequence`: now compares the whole stats, which asserts more.
- `reader_error_log/tests/clock_tests.rs` (3 new) and `reader_failure/tests.rs` `given_a_wall_clock_set_back_between_attempts_...`: decision 29. Go's `At.Sub(Since)` uses the monotonic readings `time.Now()` gives; no Go test sets the clock, as the comments say. `now_reads_the_wall_clock_and_the_monotonic_clock_at_once` tests Rust-only `Timestamp::now` (MAPPING `readerProblem` row). `given_no_watermark_then_the_record_writes_gos_zero`: Go logs the watermark 0 (MAPPING `ReaderError` row).
- `given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes`: the out-of-order case now uses `Instant`s ("zero when `at` is before `since`", MAPPING `problemEscalated` row).
- `tests/buffer_stats_api.rs`: tests the new public field shape (`held`, `Option<Seq>`), and asserts more than before (non-default values, `assert_ne`).

None asserts behaviour that neither Go nor a recorded founder decision supports.

## Notes (do not block)

1. **The 3 "other values" records.** Of these records only the watermark (-3) has no Rust form. They are the only whole records with a sub-microsecond time (`.0000006`), attempt 9, `RetryIn` 90 s, and overdue ages 120 s and 180 s. Leaving them out means those values are no longer compared with Go's record. TIDY item 2 lists this. The test could still compare every attribute but the watermark if the input's watermark were read as some `Seq`. That is for the lead or founder to decide; it is not a missing port.
2. **MAPPING.md is out of date in one place.** The intro of "Reader errors and back-off (slice P9)" (line 310) still says the table holds "15 whole records". It does not say that 12 are checked or point to TIDY 2026-12-04 item 2. The buffer section's intro and its row "sequences of 0 and below" are up to date.
