Commit: a7bc1700b6054d0796b8aac27e0c2be6fe1fbab0
Verdict: pass

# Fidelity review, slice E4 (persisted watermark)

Re-confirmed on the merge `a7bc170`, which brings origin/main `e162f16` (slice A8) into slice-E4. Between `38e23a1` and `a7bc170`, `crates/gotoes-postgres` is unchanged. `MAPPING.md` changes only outside the section "Persisted watermark (slice E4)", which is byte for byte the same (slice A8's traits and clock rows). The phase E slice 7 row for `Store.EraseAggregateEvents`, cited below, is still there. The earlier confirm pass was on `38e23a1`, base `9dfc22e`; the first pass was on `b8c26fa`, base `ea462d8`. Go reference `/home/user/gotoes` at `d9c89c7`.
`timeout 580 cargo nextest run -p gotoes-postgres` (CARGO_BUILD_JOBS=4): 513 tests run, 513 passed, database tests included.

Paths below are shortened: `pw/tests.rs` is `crates/gotoes-postgres/src/persisted_watermark/tests.rs`, and `wt/` is `crates/gotoes-postgres/src/database_tests/watermark_tests/`.

## Go tests and their status

### `checkpoint_due_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestCheckpointDue` / "a checkpoint interval past, first check" | ported | `pw/tests.rs::checkpoint_due` (`None`, 1100, 0 s, true) |
| `TestCheckpointDue` / "moved, first check" | ported | same (`None`, 102, 0 s, false) |
| `TestCheckpointDue` / "moved, under a minute since the last" | ported | same (`Some(0)`, 102, 59 s, false) |
| `TestCheckpointDue` / "moved, a minute since the last" | ported | same (`Some(0)`, 102, 60 s, true) |
| `TestCheckpointDue` / "moved by the checkpoint row alone, a minute since the last" | ported | same (`Some(0)`, 101, 60 s, false) |
| `TestCheckpointDue` / "not moved, a minute since the last" | ported | same (`Some(0)`, 100, 60 s, false) |
| `TestCheckpointDue_GivenTheFirstCheck_ThenTheMinuteCountsFromIt` | ported | `pw/tests.rs::given_the_first_check_then_the_minute_counts_from_it` |
| `TestCheckpointDue_GivenAnotherStoresCheckpointSeen_ThenTheMinuteCountsFromIt` | ported | `pw/tests.rs::given_another_stores_checkpoint_seen_then_the_minute_counts_from_it`. Go sets value 100 and checkedAt start directly; Rust raises from `None` to 100 at start, which sets the same state. |

### `watermark_persistence_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestWatermark_GivenAPersistedWatermarkNearTheTip_WhenAFilteredHistoryIsRead_ThenOnlyRowsAboveItAreRead` | not applicable | MAPPING E4 test table, row "`watermark_persistence_test.go`: the reads from the watermark ... with slices E3 and E2c": reads through `QueryEvents`. |
| `TestWatermark_GivenAPersistedWatermark_WhenANewStoreReads_ThenItStartsFromTheWatermark` | not applicable | Same row. Its load half (a new store loads the persisted value) is covered by `wt/load_tests.rs::given_checkpoints_with_different_digit_counts_when_a_new_store_loads_then_it_has_the_highest`. |
| `TestWatermark_GivenAnEventErasedBelowTheWatermark_WhenHistoryIsRead_ThenTheHoleIsNotCheckedAgain` | not applicable | MAPPING E4 test table, the deferred row, now "with slices E3, E2c and E7": it names this test's `EraseAggregateEvents` (E7) and the reader passing the hole (E3; PLAN.md phase E step 4). (First pass: the row omitted E7; fixed in `4e53f89`.) |
| `TestWatermark_GivenConcurrentReaders_WhenTheyPersistTheWatermark_ThenItNeverMovesDownAndEveryCheckpointIsContiguous` | ported (insert half); contiguity half not applicable | `wt/cadence_tests.rs::given_concurrent_stores_when_they_record_then_the_watermark_never_moves_down`. Go checks that the polled highest checkpoint never moves down: ported, and each store's cache is also checked. Go checks that at least one checkpoint exists: covered by the load returning 8000. Go checks that every checkpoint is contiguous (`count(seq <= w) == w`): this depends on the reader's proof, and the E4 ported row's note gives it to slice E3. |

### `watermark_robustness_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestWatermark_GivenOneThousandHolesInOneHundredThousandRows_WhenReadFromTheStart_ThenEachSequenceIsReadAboutOnce` | not applicable | MAPPING E4 test table, the row deferring it to E3/E2c: a read through `QueryEvents`. |
| `TestWatermark_GivenTheFirstLoadIsBlocked_WhenAnotherReaderStartsWithAShortDeadline_ThenItReturnsAtItsDeadline` | ported | `wt/load_tests.rs::given_the_first_load_is_blocked_when_another_caller_has_a_short_deadline_then_it_returns_at_its_deadline`, with the table locked and the same 200 ms deadline and 1 s bound. The first caller's success after the rollback is asserted. Also on the cache: `pw/tests.rs::a_caller_waiting_for_a_blocked_load_returns_at_its_own_deadline`. |
| `TestWatermark_GivenAGapFillerTookTheCheckpointsSequence_WhenACheckpointIsRecorded_ThenItRetriesWithANewSequence` | ported | `wt/record_tests.rs::given_a_gap_filler_took_the_checkpoints_sequence_when_recorded_then_it_retries_with_a_new_sequence`. This asserts more than Go: the row's sequence is taken + 1, and the payload time and `created` come from the expected readings. |

### `watermark_guard_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestWatermark_GivenAReaderStartingAboveAnUnprovenSequence_WhenItReadsFar_ThenItRecordsNoCheckpoint` | not applicable | MAPPING E4 test table, the row deferring it to E3/E2c: the reader's anchoring. |
| `TestWatermark_GivenPersistedCheckpoints_WhenReadHistoricallyOrBySequence_ThenNoCheckpointIsReturned` | not applicable | Same row: `QueryEvents` and `GetEventBySeq`. |
| `TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest` | ported (load half) | `wt/load_tests.rs::given_checkpoints_with_different_digit_counts_when_a_new_store_loads_then_it_has_the_highest`. It records 5000 and 20000, as Go does, plus 999. The read from the watermark is deferred to E3 by the ported row. The id ordering is also tested in `checkpoint/tests.rs::ids_order_as_their_watermarks_do`. |

### `checkpoint_refusal_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalReachesOnReaderError` | not applicable | MAPPING row "the rest of `checkpoint_refusal_test.go` and `shared_reader_checkpoint_test.go`", slices E3, E5 and E6: `OnReaderError`. |
| `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalIsRetriedAfterTheBackOff` | not applicable | Same row: the back-off. |
| `TestWatermark_GivenAReadOnlyConnection_WhenAReadWouldRecordACheckpoint_ThenTheReadSucceedsAndAWarningNamesTheTable` | ported (checkpoint half) | `wt/refusal_tests.rs::given_a_read_only_connection_when_a_checkpoint_is_due_then_each_call_is_refused_and_tries_again`: 25006, no checkpoint stored (Go's `require.Empty`). The Warn log is deferred to E3 by the "rest" row. |
| `TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_ThenTheStoreWarnsOnceAndEachReadTriesAgain` | ported (checkpoint half) | Same Rust test: the second call is refused again, so a second insert was sent. The single Warn is deferred to E3. |
| `TestWatermark_GivenARoleWithoutInsert_WhenAHistoricalReadPassesACheckpointInterval_ThenItReturnsEveryEventAndAWarningNamesTheTable` | ported (checkpoint half) | `wt/refusal_tests.rs::given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_refused_until_insert_is_granted`: 42501, cache not raised, and since `4e53f89` `stored_after_refusal` (read before the `GRANT`) is asserted empty, as Go's `require.Zero(checkpointRows)`. The Warn and the events returned are deferred to E3 by the "rest" row. (First pass: weakened; fixed.) |
| `TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_WhenAHistoricalReadsCheckpointIsRefused_ThenHealthReportsItUntilAHistoricalReadRecordsOne` | not applicable | The "rest" row (`Health`, a started store, E5/E6). Its checkpoint content (refused, then stored once INSERT is granted) is also exercised by the role test above. |

### `shared_reader_checkpoint_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOffWhileStreamsDeliverAtThePoll` | ported (checkpoint half) | `wt/refusal_tests.rs::given_a_role_without_insert_...`: 42501 returned with the driver's error, and the next call tries again. The stream, `Step`, `Attempt`, `RetryIn` and `Unrecoverable` checks are deferred to E5/E6 by the "rest" row. |
| `TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem` | ported (checkpoint half) | Same Rust test: refused, then stored once granted (one row), then refused again once revoked, with `[1000]` as the only row. Counting it as a new problem is deferred to E5/E6. |

### `health_checkpoint_lag_internal_test.go`

| Go test | Status | Rust / reason |
|---|---|---|
| `TestCheckpointsNotAdvancing_GivenRowsPastTheCheckpointWithNoRise_ThenItIsReportedAfterFiveMinutes` | not applicable | MAPPING row "`health_checkpoint_lag_internal_test.go` (4) ... with slice E6": these test `observeCheckpointLag`, `evaluateHealth` and `nextThresholdCrossing`, the health tracker. The claim is correct: none of them calls the persisted watermark's code. |
| `TestCheckpointsNotAdvancing_GivenTheWatermarkOnlyOnePastTheCheckpoint_ThenNothingIsTracked` | not applicable | Same row. |
| `TestCheckpointsNotAdvancing_GivenARiseOfThePersistedWatermark_ThenTheTimeStartsAgainFromIt` | not applicable | Same row. |
| `TestCheckpointsNotAdvancing_GivenTheCheckpointCatchesUp_ThenItClears` | not applicable | Same row. |

### Golden tests changed by decision 36

PLAN.md decision 36 and the MAPPING paragraph under the E4 table list the golden cases that were removed. The counts are asserted in the tests, and the tests pass:

| Golden set | Status | Rust |
|---|---|---|
| `postgres_records.json` gap markers (110) | ported for 72; 38 below 1 not applicable (decision 36) | `gap_marker/tests.rs::golden_markers` asserts 72; `system/tests.rs::every_golden_gap_marker_encodes_as_go_encodes_it` asserts 72 |
| gap marker messages (68 with processor "reader") | ported for 45; 23 below 1 not applicable (decision 36) | `gap_marker/tests.rs::every_golden_message_is_the_text_go_builds` asserts 45 |
| checkpoints (38): id and payload | ported for 24; 14 below 1 not applicable (decision 36) | `checkpoint/tests.rs::golden_checkpoints` asserts 24; `system/tests.rs::every_golden_checkpoint_encodes_as_go_encodes_it` still covers all 38, since `checkpoint_seq` stays `i64` |
| stored checkpoint loads (142) | ported; 41 read as Go reads them, 9 at 0 read as `None`, 2 below 0 refused (decision 36), plus 21 mismatched, 65 undecodable and 68 with a refused table name | `checkpoint/tests.rs::every_golden_stored_checkpoint_is_read_as_go_reads_it`; 41 + 9 + 2 = 52, the earlier "read" count |
| `postgres_erasure.json` `EraseExpiredEvents` (57) | ported; 12 below 0 not applicable (decision 36); 0 compared as `None` | `erasure/golden_tests.rs`, asserts `(15, 12)` |
| `erasureOverdue` (40) | ported; 2 below 0 not applicable (decision 36) | `erasure/golden_tests.rs`, asserts `(15, 2)` |
| removed `a_negative_watermark_has_its_sign_inside_the_twenty_characters` | not applicable (decision 36) | A `Seq` cannot be negative. The negative ids are now tested on the load side in `checkpoint/tests.rs::a_stored_checkpoint_below_zero_with_its_own_id_is_refused_naming_the_row`. |

## Rust tests with no Go test

Added in `38e23a1` (the adversary's round), each checked against Go source:

- `wt/cadence_tests.rs`: `given_a_checkpoint_near_the_largest_sequence_when_due_then_the_sums_wrap_as_gos_do` (Go `proven >= current+checkpointInterval` wraps negative, so it is due by the interval and does not reload); `given_a_checkpoint_at_the_largest_sequence_when_observed_then_the_sum_wraps_as_gos_does` (`cached+1` wraps, so it reads through the cache); `given_a_fresh_cache_when_observed_then_it_reads_through_the_cache` (`persistedWatermarkValue` within `watermarkRefresh`); `given_a_source_that_gives_no_connection_when_due_then_the_loads_error_is_returned` and `given_a_reload_that_fails_when_due_by_time_then_its_error_is_returned_and_nothing_recorded` (Go lines 90-92 and 103-105 return the error before `recordWatermark`).
- `wt/load_tests.rs`: `given_an_undecodable_checkpoint_when_loaded_then_the_source_is_the_decoders_error` (`malformedCheckpoint` wraps the `json.Unmarshal` error); `given_a_table_that_is_gone_when_loaded_then_the_text_is_gos` (`load the persisted watermark: %w`, with the driver text written by the crate's existing `cause_text`).
- `wt/record_tests.rs::given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_both_errors_are_written`: `errors.Join(err, classifyErr)`, where `primaryKeyName` fails with `read primary key name of %s: sql: no rows in result set`.
- `pw/tests.rs::a_check_due_by_the_interval_does_not_start_the_minute` (`checkpointDue` returns before it sets `checkedAt`); `the_second_counts_from_the_end_of_the_load` (`loadAndCache` sets `loadedAt` after the load).

Each of these is supported by Go source (`persisted_watermark.go`, `watermark_checkpoint.go`, `sequence_taken.go`) or by PLAN.md decision 36:

- `pw/tests.rs`: the interval edge, no persisted watermark, wrapping sums (Go `int64`), `raiseLocked` only rising, the refresh second, a lower load leaving the higher value, a failed load not cached, one loader with waiters, and a dropped load releasing. All follow `persistedWatermarkValue`, `loadAndCache`, `raiseLocked` and `checkpointDue`.
- `wt/cadence_tests.rs`: `recordWatermarkIfDue` with both rules, the reload only when due by time, its two ways out, and `observePersistedWatermark`'s `cached + 1` rule. Checked step by step against Go lines 88-133.
- `wt/load_tests.rs`: no checkpoint gives `None` (Go 0); a row of another schema type is passed over (Go's `schema_type = $1`); the refresh second and the reload; the reload returns the higher value; a failed connection uses Go's text. Checkpoints of 0 and below 0 follow decision 36. The undecodable checkpoint test names `TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_...` (`reserved_key_test.go`), which exists in Go.
- `wt/record_tests.rs`: Go's row values; the event-key conflict does nothing; 5 lost attempts with Go's text (`sequence N`, as `errSequenceTaken` writes it); 4 lost then success; failures with no connection and with no table.
- `erasure/expired_tests.rs::given_no_watermark_then_the_statements_are_bound_at_zero`: decision 36 (Go binds 0).

None asserts behaviour that Go or decision 36 does not support.

## Findings

First pass (`b8c26fa`), both fixed in `4e53f89` and checked here:

1. Weakened: the 42501 checkpoint half did not assert that the refusal stored nothing. Fixed: `assert!(stored_after_refusal.is_empty())`, read before the `GRANT`.
2. MAPPING claim incomplete: the deferred row omitted E7 for `TestWatermark_GivenAnEventErasedBelowTheWatermark_*`. Fixed: the row now says "with slices E3, E2c and E7" and names `EraseAggregateEvents`.

Confirm pass: nothing missing or weakened. The merge `ed23381` changes no file of this slice's tests except through `4e53f89` and `38e23a1`. The new tests assert only behaviour that Go source supports.
