Commit: 9b3d695e854b12bc83207baa859371fc92a5bf43
Verdict: pass

## Confirm pass at 9b3d695

I read `git diff 481b935 9b3d695 -- . ':!reviews'`. It replaces `Timestamp::now()`, which read `OffsetDateTime::now_utc()` and `Instant::now()`, with `Timestamp::read(clock)`, which reads `clock.now()` and `clock.instant()`. `gotoes::SystemClock` implements those two methods as `OffsetDateTime::now_utc()` and `Instant::now()` (`crates/gotoes/src/clock.rs`). So `Timestamp::read(&gotoes::SystemClock)` gives the same readings that `Timestamp::now()` gave. The store's private `read_clock` helper is removed, and `Timestamp::read::<C>` is used in its place; the body is the same. The `dead_code` expectation on `reader_problem` is removed, and MAPPING.md's `readerProblem` row now names `Timestamp::read`.

Tests affected:
- `reader_problem/tests.rs` `now_reads_the_wall_clock_and_the_monotonic_clock_at_once` (decision 29): only the call changed, from `Timestamp::now()` to `Timestamp::read(&gotoes::SystemClock)`. All three assertions are unchanged: the wall reading and the monotonic reading each lie between readings taken before and after, and the offset is UTC. It still checks that both clocks are read at once.
- `database_tests/watermark_tests.rs` `real_now`: the body changed, and its readings are the same as before. Its callers in `record_tests.rs` and `refusal_tests.rs` are unchanged, with the same inputs and the same assertions.

No other test file changed. I ran the decision-29 test and the `watermark_tests::record_tests` and `watermark_tests::refusal_tests` tests with `cargo nextest run -p gotoes-postgres --all-targets` and a filter, under `timeout 120` with `CARGO_BUILD_JOBS=4`: 11 tests ran and all 11 passed. No ported test is missing or weakened, and no new assertion was added that Go does not support. The verdict for 481b935 stands.


## Confirm pass at 481b935

I read `git diff 5ab1790 481b935 -- . ':!reviews'`, TIDY.md section "2026-12-07, slice E6" (items 7, 14 and 15) and the Go reference at d9c89c7 (`/home/user/gotoes`). I ran only the changed and added tests, with `cargo nextest run -p gotoes-postgres --all-targets` and a filter: 12 tests ran and all 12 passed. R1 and R2 are answered. No test is missing or weakened.

### R1: answered

The check `first.at <= started_at` has been removed from `given_a_read_only_connection_and_an_append_in_flight_below_a_committed_one_...`. In its place is a new test, `checkpoint_report_tests.rs` `given_a_fill_refused_at_start_then_its_report_is_the_starts_own`, which ports Go's `refused.At.Before(returned)` (`shared_reader_start_test.go:98`). It uses `reader_tests.rs` `counted_store`, whose source counts the connections it hands out. Read-only connections and a held append below a committed one make the proof's fill fail. The handler records the attempt and the connection count at the moment it is called. The test requires `(1, count when start returned)`.

This check can fail:
- `#[tokio::test]` runs on one thread, and `start` returns straight after `Live::install` spawns the reader, without an `await` in between. So the count is read before the reader task can run.
- If `start_reader` dropped the proof's failure (`run` given `None`), the reader's first advance would have to take a connection from the source before it could meet the held sequence and report attempt 1. The handler would then record a count above the count at start.
- With the failure kept, `run` reports it before any read. The reader then sleeps the 1 s back-off on the system clock, so no connection is taken before the handler runs.

The listener's connection comes from `connector`, not from the counted source, so it does not change the count.

### R2: answered

Go's `awaitConditions` calls `requireOneAnswer` (`health_test_helpers_test.go:99-108`). I went through every `awaitConditions` and `requireOneAnswer` call in the Go tests concerned and found the matching Rust check:

| Go test, step | Rust check |
|---|---|
| `TestHealth_GivenAFillRefusedOnAReadOnlyConnection_...`, `start :=` (line 63) | `one_answer` after `at_start` |
| same, fill named (line 75) | `one_answer` after the fill is named |
| same, fill cleared (line 89) | `one_answer` in the second half (from before) |
| `TestHealth_GivenTheReadersCheckpointRefused..._WhenAnotherStoreRecordsOne_...`, line 110 | `one_answer` after `WritesRefused` |
| same, `ok :=` (line 120) | `one_answer` at the end (from before) |
| `TestHealth_GivenCheckpointsRefusedForWantOfInsert_...`, `requireOneAnswer` after start | `one_answer` straight after `started_select_only` |
| same, line 146 | `one_answer` after `WritesRefused` |
| same, the end | `ends_degraded_then_ok` (from before) |
| `TestHealth_GivenTheReaderStopsOnADroppedTable_...`, line 197 | `one_answer` (from before) |
| `TestWatermark_..._WhenAHistoricalReadsCheckpointIsRefused_...`, line 192 | `polled` until `reporting.changes.all().last() == Some(&refused)` |
| same, line 205 | `handed_on_degraded_then` (from before) |

`one_answer` is Go's `requireOneAnswer`: it waits for the last call to equal the current `Health` in full, or for `Ok` when no call has been made. The historical test compares the calls with the `Health` read by `await_conditions`, because the store has been moved out of `reporting`. That is at least as strict as Go's comparison with a fresh read.

### Other changes at a661e0b and 481b935

- `advance_back_off` replaces `clock.advance(ONE_S)` and `advance(2 * ONE_S)` in the retry, health and health change tests. It advances the clock once the reader has asked for the back-off, by the length asked for. Nothing that is asserted changes. Two tests in `health_tests.rs` still call `reporting.clock.advance(Duration::from_secs(1))` directly (the checkpoint-cleared and checkpoints-refused tests). That timing could fail a test but cannot let one pass falsely, so it does not affect fidelity.
- `REPORTED` (2 s) replaces `BACK_OFF_ASKED` (5 s) as the deadline for a handler call or a `Health` (TIDY item 15). Go waits 5 s (`requireOneAnswer`, `awaitConditions`). A shorter wait can only make a test fail, not pass, so no test is weaker.
- `health_change_tests.rs` closed test: `health.since >= before` is now `assert_eq!(health.since, before)`. This is stronger. On a manual clock it is the port's form of `health.close(time.Now())` (`lifecycle.go:142`).
- New test `given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock`. Go reads `time.Now()`. The port reads the store's clock wherever Go reads `time.Now()` (the approved `Health` row in `MAPPING.md`: "Each reason's `since` is read from the clock's `now`"), and `close` now does so before `start` as well (TIDY item 7). `Health.since` staying at the building time follows `publishLocked`, because the state stays `Failed`. Supported.
- New test `tracker_tests.rs` `given_a_tracker_then_its_debug_shows_the_health_last_published`, marked "No Go test". It covers a Rust `Debug`, a construct Go does not have. Supported.
- New test `error/reader_step_tests.rs` `given_a_fill_whose_connection_failed_then_its_source_is_the_sources_error`: the message is Go's `gapFillError.Error` format and the source is `Unwrap` (`gap_fill.go:141-144`). Supported.
- The tracker tests now pass `start` a `Timestamp` in place of a clock reader. The assertions are the same.

Outside fidelity: `lib.rs` adds a module-wide `#[cfg_attr(not(test), expect(dead_code, ...))]` on `reader_problem`. I note it for the code review; it changes no test.

Nothing was checked out and no file other than this one was changed in this round.

# Slice E6: fidelity review

## Confirm pass at 5ab1790

I read `git diff a72dc68 5ab1790` and the files at 5ab1790 with `git show`, without checking anything out. Of the first round's findings, W1, W2, W3, W5, W6 and W11 and observations O1 and O3 are answered. W4 is only partly answered, and W7 to W10 are answered at the end of each test but not at the earlier steps. The verdict is fail on R1 and R2 below.

### Answered

- **W1.** `is_reader_failure` now also requires `sqlstate(error) == Some(UNDEFINED_TABLE)`, using `failure_tests::sqlstate`. The RunsAfterLiveQueries port records the variant, the SQLSTATE and the text, and asserts all three.
- **W2.** The 1,001 rows are checked by id in order (`row-1` to `row-1001`, the ids `append_rows` writes).
- **W3.** The port of `TestStart_GivenARoleWithoutInsertAndACheckpointDue` now opens a `Start::Now` stream, appends "after-start" and requires it delivered.
- **W5.** The read-only checkpoint test asserts `second.since == first.since` and `second.at - first.at == 1 s`.
- **W6.** The health handler records only after `block_on(store.close())` has returned.
- **W7 to W10, the end of each test.**
  - The historical-refusal test now ends with `handed_on_degraded_then`: the last call equals the Ok `Health`, and the states are exactly `[Degraded, Ok]`.
  - The refused-fill test (second half) ends with `one_answer` and exactly 3 calls.
  - The checkpoints-refused test ends with `ends_degraded_then_ok`: `one_answer`, the first call Degraded and the last Ok. Exactly `[Degraded, Ok]` cannot hold here, because `reader_failing_from` moves the clock past five minutes, which publishes a change. The Go test does not publish at that step, since it uses `EvaluateHealth`. The intermediate `changes.len() == 1` after the second attempt is kept.
  - The checkpoint-cleared and dropped-table tests end with `one_answer`.
- **W11.** The `checkpoints_not_advancing` port checks the condition is absent at five minutes less a nanosecond, then present.
- **O1.** The close-race port counts any `Err` from `start` as a failed start.
- **O3.** Not changed, but it is only a comment; the extra test added (`given_the_delivery_problem_first_...`) also names no Go test. This does not affect the verdict.
- **W4, two of its three parts.** `attempt == 1` and `fill gap at sequence <held>` are now asserted.

### Remaining

- **R1 (W4, third part): the "dated before start returned" check cannot fail.** `checkpoint_report_tests.rs` `given_a_read_only_connection_and_an_append_in_flight_below_a_committed_one_...` asserts `first.at <= started_at`, where `started_at` is read from the store's `ManualClock` after `start` returns. Nothing moves that clock before the report arrives, so every report carries `at == started_at`, including one from a first attempt by the running reader. Go's `refused.At.Before(returned)` is the check that the reported first attempt is Start's own proof failure. The Rust test does not tell the two apart: if Start dropped its failure and the reader retried at once, the report would still be attempt 1, at the same clock reading, with the same text. Some check would have to separate them. One option is the connection-counting source of `reader_tests.rs` (`counted_store`): require that the report has arrived while the reader has taken no connection since `start` returned. Another is to require exactly one report and `back_offs(&clock, 1) == [1 s]` before any connection is taken after the start.
- **R2 (W7 to W10, intermediate steps): Go's `awaitConditions` does its one-answer check at every step; the ports check it only at the end.** At each step below, the test checks the `Health` but not that the handler's last call equals it. At most the states of the calls are checked afterwards, never their reasons:
  - `checkpoint_report_tests.rs`, historical refusal: at the `WritesRefused` step.
  - `health_tests.rs` `given_a_fill_refused_on_a_read_only_connection_..._beside_start`: at the start's `WritesRefused` and at the step where the fill is named. This half has no handler check at all; the second half's "exactly 3 calls" does not check what the fill call carried.
  - `health_tests.rs`, checkpoint cleared by another store: at the `WritesRefused` step.
  - `health_tests.rs`, checkpoints refused: at the start (no call, `Health` Ok) and at the `WritesRefused` step.

  The fix is a `super::one_answer(&reporting).await` after each of those `await_conditions` calls. In the historical test the store has been moved out of `reporting`, so it needs the equivalent comparison against `reporting.changes`.

### New Rust tests at 5ab1790

Each checks behaviour that Go's source supports:
- `reports_tests.rs` `given_a_refused_fill_then_the_health_names_it_when_the_handler_is_called`: `problemFailed` before `report`, in `shared_reader_failure.go`.
- `health_change_tests.rs` `given_a_change_undone_during_a_call_then_no_further_call_is_made`: `deliverChanges` and `undelivered`'s `sameHealth`, in `health_callback.go`.
- `retry_tests.rs`: no `writes_refused` for a refused read (`refusedSource`).
- `health_tests.rs` `given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears`: `writeAccepted(writeSourceFill)` in `gap_fill.go`.
- `checkpoint_report_tests.rs` `given_a_server_role_query_that_fails_then_start_fails_naming_it` and `error/start_tests.rs`: the `readServerRole` error text in `server_role.go`.
- `given_a_fill_refused_at_start_then_the_first_health_handed_on_already_names_it`: `health.start` before `reader.begin`, in `lifecycle.go`; TIDY item 13.
- `store/start/tests.rs`: `serverRole.mismatch`'s order.
- `error/reader_step_tests.rs`: a `gapFillError` is the fill step, and a `newGapMarkerRow` error is returned unwrapped, so it is the read step. The step for no random bits is the port's choice, recorded as TIDY item 12.
- `tracker_tests.rs` and `input_tests.rs` additions: `nextThresholdCrossing` and `readerFailing`'s since.
- `handler/tests.rs`: a Rust-only slot, marked "No Go test".
- The rewritten `reader_tests.rs` back-off test follows the same rule as before, now asserted through the reports.

The `TestReaderStep` port's fill case is now a connection failure wrapped as Go wraps it (`GapFillError::Connection`), which is closer to Go's case.

Process note: during the first round, before the instruction not to, I ran `git checkout -q a72dc68` in `/home/user/gotoes-rust`. At that moment it was the tip of `slice-E6`, so it detached HEAD without changing any file. The tree is now on `slice-E6` at 5ab1790 and clean. Nothing was checked out in this round.

# First round at a72dc681a69cda4975ac084dc6eb591404730f06 (fail)

Base 043d866; only `crates/gotoes-postgres`, `MAPPING.md` and `TIDY.md` were considered. Go reference `/home/user/gotoes` at d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9. The owed tests are those that `MAPPING.md` assigns to Area E, "Reader failure, the reader failure handler and health (slice E6)", and the rows that point to that section.

Paths below are relative to `crates/gotoes-postgres/src/database_tests/live_tests/` unless written in full.

Go's `awaitConditions` (`health_test_helpers_test.go`) also calls `requireOneAnswer`. That check requires the last `OnHealthChange` call to equal `Health()` in full, or `Health()` to be OK when no call has been made. The Rust `await_conditions` leaves this check out; its doc says "the tests make themselves". Several tests do not make it (findings W7 to W10).

## Table

| Go test (file) | Status | Rust test / note |
|---|---|---|
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorReceivesTheFailureMarkedUnrecoverable` (callback) | ported | `reports_tests.rs` `given_the_reader_fails_unrecoverably_then_the_handler_receives_it_once_marked_stopped` |
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorRunsAfterLiveQueriesReturnTheFailure` (callback) | weakened | `given_the_reader_fails_unrecoverably_then_the_handler_runs_after_live_queries_yield_the_failure`: W1 |
| `TestSharedReader_WhenOnReaderErrorClosesTheStore_ThenCloseReturns` (callback) | ported | `given_a_handler_that_closes_the_store_then_close_returns` |
| `TestSharedReader_GivenASlowOnReaderError_ThenTheReaderWaitsForEachCallBeforeItsBackOff` (callback) | ported | `given_a_slow_handler_then_the_reader_waits_for_each_call_before_its_back_off` (manual clock: no back-off asked for during the call, 1 s after it) |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_...` (failure) | ported | `reader_tests.rs` `given_a_checkpoint_that_does_not_decode_when_the_reader_loads_it_then_every_live_read_yields_it`. It asserts the id, not Go's `watermark checkpoint %q`. Rust's message prints the id without quotes; that message came before E6. |
| `TestSharedReader_GivenALatestNStreamNotYetRead_...` (failure) | weakened | `given_a_latest_n_stream_not_yet_read_when_the_reader_fails_then_its_first_poll_yields_the_readers_error`: W1 |
| `TestSharedReader_GivenAStreamWithATablePageQueued_...` (failure) | weakened | `given_a_stream_with_a_table_page_queued_when_the_reader_fails_then_it_yields_the_failure_before_the_pages_next_event`: W1 |
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection`, the log half (failure) | ported / n.a. | `log_level() == Error` and `log_message()` are asserted in the first `reports_tests.rs` test. There is no default log (TIDY E6 item 1, decision 72; MAPPING row). The table and the cause are asserted on the failure's fields. |
| `TestSharedReader_GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_...` (retry) | ported | `retry_tests.rs` `given_a_read_only_connection_when_a_lower_sequence_is_an_append_in_flight_...` |
| `TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttempt...` (retry) | ported | split: `given_its_queries_fail_then_the_handler_sees_each_attempt_...` and `given_its_queries_failed_when_they_work_again_then_the_stream_delivers_and_a_later_failure_is_a_new_problem` |
| `TestSharedReader_GivenNoOnReaderError_WhenItsQueriesFail_ThenTheAttemptIsLoggedAtWarn...` (retry) | ported / n.a. | `given_no_handler_when_its_queries_fail_then_the_stream_delivers_once_they_work`. The Warn and the cause text are asserted in the previous test (MAPPING row, decision 72). |
| `TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_...` (retry) | ported | `given_a_failed_read_when_the_retry_takes_rows_then_fails_at_a_fill_...`. `requireRetryNotYetRun` is a guard on Go's timing; the manual clock makes it hold by construction. |
| `TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_...` (retry) | ported | `given_a_failed_fill_when_the_retry_takes_rows_then_fails_at_another_fill_...` |
| `TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_...` (retry) | ported | `given_a_failed_read_when_the_next_read_fails_with_another_cause_...` |
| `TestFromNow_GivenARecoverableFillFailure_ThenOpeningDuringRetryPreservesContiguousDelivery` | ported | `retry_tests.rs` `given_a_recoverable_fill_failure_then_opening_during_the_retry_preserves_contiguous_delivery` |
| `TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_...WhileStreamsDeliverAtThePoll` (checkpoint) | weakened (minor) | `checkpoint_report_tests.rs` `given_a_role_without_insert_when_a_checkpoint_is_due_...`: W2 |
| `TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem` (checkpoint) | ported | `given_a_checkpoint_write_failed_then_succeeded_when_a_later_one_fails_then_it_is_a_new_problem` |
| `TestStart_GivenARoleWithoutInsertAndACheckpointDue_...` (start) | weakened | `given_a_role_without_insert_and_a_checkpoint_due_then_start_succeeds_and_the_reader_retries_the_checkpoint`: W3 |
| `TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_...` (start) | weakened | `given_a_read_only_connection_and_an_append_in_flight_below_a_committed_one_...`: W4 |
| `TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt` (start) | not owed | excluded by the MAPPING row |
| `TestStart_GivenARecoverableProofFailure_WhenCloseRacesStart_...` (start) | ported | `given_a_recoverable_proof_failure_when_close_races_start_then_a_failed_start_reports_nothing`. It counts only `Err(StartError::Closed)` as a failed start, where Go counts any error (observation O1). |
| `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalReachesOnReaderError` (refusal) | ported | `given_a_read_only_connection_when_a_checkpoint_is_due_then_the_refusal_is_reported_and_retried_after_the_back_off` |
| `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalIsRetriedAfterTheBackOff` (refusal) | weakened | the same Rust test: W5 |
| `TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_..._ThenHealthReportsItUntilAHistoricalReadRecordsOne` (refusal) | weakened | `given_a_started_store_on_a_role_without_insert_when_a_historical_reads_checkpoint_is_refused_...`: W7 |
| `TestHealth_GivenAStoreNotStarted_...` (lifecycle) | ported | `health_change_tests.rs` `given_a_store_not_started_then_it_is_failed_with_not_started_since_it_was_built` |
| `TestHealth_GivenAStartedStore_WhenItIsClosed_...` (lifecycle) | ported | `given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called` |
| `TestHealth_GivenAStoreClosedBeforeStart_...` (lifecycle) | ported | `given_a_store_closed_before_start_then_it_is_failed_with_closed` |
| `TestHealth_WhenACallerChangesTheReasonsItWasGiven_...` (lifecycle) | ported | `when_a_caller_changes_the_reasons_it_was_given_then_the_stores_health_is_unchanged` |
| `TestOnHealthChange_WhenTheCallbackClosesTheStore_ThenCloseReturnsAndNoFurtherCallIsMade` (callback) | weakened | `when_the_handler_closes_the_store_then_close_returns_and_no_further_call_is_made`: W6 |
| `TestOnHealthChange_GivenACallbackThatBlocks_ThenHealthAndCloseDoNotWaitForIt` (callback) | ported | `given_a_handler_that_blocks_then_health_and_close_do_not_wait_for_it` (the store on read-only connections stands in for a replica: TIDY item 11) |
| `TestOnHealthChange_GivenSeveralChangesDuringACall_ThenTheNextCallCarriesTheLatestHealth` (callback) | ported | `given_several_changes_during_a_call_then_the_next_call_carries_the_latest_health` (a refused fill and a hole stand in for erasure runs: TIDY item 11) |
| `TestHealth_GivenAFillRefusedOnAReadOnlyConnection_...` (reader) | weakened | split into `health_tests.rs` `given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start` and `given_a_refused_fill_when_the_hole_closes_and_the_reader_advances_then_the_fill_and_the_problem_clear`: W8 |
| `TestHealth_GivenTheReadersCheckpointRefusedForWantOfInsert_WhenAnotherStoreRecordsOne_...` (reader) | ported | `given_the_readers_checkpoint_refused_for_want_of_insert_when_another_store_records_one_...`. The one-answer check is reduced to the list of states (W10, minor). |
| `TestHealth_GivenCheckpointsRefusedForWantOfInsert_ThenWritesRefusedHoldsBetweenAttempts...` (reader) | weakened | `given_checkpoints_refused_for_want_of_insert_then_writes_refused_holds_between_attempts_...`: W9 |
| `TestHealth_GivenTheReaderStopsOnADroppedTable_...` (reader) | ported | `given_the_reader_stops_on_a_dropped_table_then_it_is_failed_with_reader_stopped_naming_the_failure` (one-answer reduced to states, W10) |
| `TestHoleOpen_GivenAWritableStoresReaderWaitingInFillGap_...` (conditions) | ported | `given_a_writable_stores_reader_waiting_in_its_fill_then_the_hole_is_tracked_...` |
| `TestCheckpointsNotAdvancing_GivenAWritableStoreWhoseCheckpointsAreRefused_...` (conditions) | weakened | `given_a_writable_store_whose_checkpoints_are_refused_then_checkpoints_not_advancing_is_reported_...`: W11 |
| other four of `health_reader_conditions_test.go` (declared replica) | n.a. | phase G (MAPPING row) |
| `TestCheckpointsNotAdvancing_GivenRowsPastTheCheckpointWithNoRise_...` (lag) | ported | `src/health/tests/condition_tests.rs` `given_rows_past_the_checkpoint_with_no_rise_then_it_is_reported_after_five_minutes` |
| `TestCheckpointsNotAdvancing_GivenTheWatermarkOnlyOnePastTheCheckpoint_...` (lag) | ported | `given_the_watermark_only_one_past_the_checkpoint_then_nothing_is_tracked` |
| `TestCheckpointsNotAdvancing_GivenARiseOfThePersistedWatermark_...` (lag) | ported | `given_a_rise_of_the_persisted_watermark_then_the_time_starts_again_from_it` |
| `TestCheckpointsNotAdvancing_GivenTheCheckpointCatchesUp_ThenItClears` (lag) | ported | `given_the_checkpoint_catches_up_then_it_clears` |
| `TestHoleOpen_GivenAHoleRecorded_...` (hole) | ported | `condition_tests.rs` `given_a_hole_recorded_then_it_is_reported_once_held_for_hole_open_after` |
| `TestHoleOpen_GivenTheSameSequenceRecordedAgain_...` (hole) | ported | `given_the_same_sequence_recorded_again_then_it_keeps_its_first_time` |
| `TestHoleOpen_GivenAnotherSequenceRecorded_...` (hole) | ported | `given_another_sequence_recorded_then_its_time_starts_again` |
| `TestHoleOpen_GivenTheWatermarkPassesTheHole_...` (hole) | ported | `given_the_watermark_passes_the_hole_then_the_record_clears` |
| `TestFillOrStop_GivenADeclaredReplicaStoppingAtASequenceItDidNotWaitFor_...` (hole) | n.a. | phase G (MAPPING row) |
| `TestFillOrStop_GivenAFillThatDoesNotWaitAndFails_ThenTheSequenceIsRecorded` (hole) | ported, substitution recorded | `src/database_tests/reader_step_tests.rs` `given_a_hole_and_a_held_sequence_when_advanced_then_each_is_recorded_where_the_advance_meets_it` (TIDY item 9, MAPPING row). The `Err` arm of `!matches!(filled, Ok(true))` is not exercised (observation O2). |
| `TestHealthTracker_GivenAProblemThatReachesItsThresholdWithNoFurtherAttempt_...` (tracker) | ported | `src/health/tests/tracker_tests.rs` `given_a_problem_that_reaches_its_threshold_with_no_further_attempt_then_the_crossing_publishes_reader_failing`. Publication by the store's timer task is exercised by `reader_failing_from` in `health_tests.rs` and by the hole crossing in the several-changes test. |
| `TestHealthTracker_GivenCloseBeforeStart_...` (tracker) | ported | `given_close_before_start_when_start_follows_then_health_stays_closed_and_a_second_close_does_nothing` |
| `TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_...` (tracker) | ported (reader part) / n.a. (erasure part, slice E7) | `src/health/tests/input_tests.rs` `given_both_reader_problems_then_reader_failing_names_each_since_the_earlier`. Its comment does not name the Go test (O3). |
| `TestSharedReaderFail_WhenAStreamWakesOnTheFailure_ThenHealthIsAlreadyFailed` (tracker) | ported | `src/shared_reader/tests.rs` `given_the_reader_fails_then_its_failure_is_kept_and_recorded_before_the_streams_are_woken`, with the end-to-end "already Failed" assertion in `health_tests.rs` |
| `TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_...`, health half (log agreement) | ported | `input_tests.rs` `given_the_same_reader_problem_attempt_then_reader_failing_holds_exactly_when_it_is_logged_at_error` (all 3 steps x 4 durations) |
| `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_...` (log agreement) | n.a. | slice E7 (MAPPING row) |
| `TestReaderStep_IsFillForAGapFillAndReadOtherwise` (reader_error_class), 2 cases | ported | `src/error/reader_step_tests.rs` `given_a_failed_advance_then_its_step_is_fill_for_a_gap_fill_and_read_otherwise`. The fill case's cause is a `getrandom` error, not 25006, because a driver error cannot be built without a server. The 25006 fill being `ReaderStep::Fill` is asserted in `retry_tests.rs`. |
| `TestClassifyReaderError_...` | not owed by E6 | |

## Findings: weakened

- **W1. `requireReaderFailure` loses its SQLSTATE check.** Go's helper requires `errors.As(err, *pq.Error)` with code 42P01, as well as the "stopped at sequence N" text. `reports_tests.rs` `is_reader_failure` checks only `Error::Read(_)` and the text. The RunsAfterLiveQueries test records only `error.to_string()` and checks only the text, not even the variant. This affects three tests: RunsAfterLiveQueries, LatestN and TablePageQueued. `failure_tests.rs` already has a `sqlstate(&Error)` helper that walks the error chain; reusing it would restore the check.
- **W2. Checkpoint refusals while streams deliver.** Go checks each of the 1,001 batch events by id, in order (`requireNextEvent(t, live, batch[i].ID)`). Rust only takes 1,001 items with `expect("a row")`. A skipped or repeated event would go undetected as long as the count matched.
- **W3. `TestStart_GivenARoleWithoutInsertAndACheckpointDue`.** Go ends by opening a `FromNow` live stream, appending "after-start" and requiring it delivered. Rust leaves this assertion out.
- **W4. `TestStart_GivenAReadOnlyConnectionAndAnAppendInFlight...`.** Go requires `refused.Attempt == 1`. It also requires the cause to contain `fill gap at sequence <held>` and the report to be dated before `Start` returned, so that the report is Start's own proof failure. Rust asserts step, watermark and `next` only: it checks neither the attempt number nor the fill-gap text, and has nothing standing in for the at-before-return check.
- **W5. `..._ThenTheRefusalIsRetriedAfterTheBackOff`.** Go requires `attempts[1].Since == attempts[0].Since` and `attempts[1].At - attempts[0].At >= RetryIn`. The combined Rust test asserts only that the second report is a checkpoint refusal, attempt 2, SQLSTATE 25006. Compare the 42501 test in the same file, which does assert `since` and `at - at == 1 s`.
- **W6. `TestOnHealthChange_WhenTheCallbackClosesTheStore_ThenCloseReturns...`.** The Rust handler calls `record(health.state)` *before* `block_on(store.close())`, so nothing shows that `close` returned from inside the handler. `close` marks the health closed (`store/lifecycle.rs`, `self.health().close(..)`) before it awaits its tasks. A `close` that deadlocked on the handler's own task would still pass the `await_conditions(Closed)` check. Go waits for `Close`'s return value from the callback. The reader-handler analogue in `reports_tests.rs` records after `close` and is correct.
- **W7. Historical-read checkpoint refusal and Health.** Go's two `awaitConditions` calls each require that the last `OnHealthChange` call equals `Health()`. The Rust test builds the store with a health change handler (`reporting`) but never looks at `reporting.changes`.
- **W8. Refused fill and `writes_refused`.** Go requires `len(changes.all()) == 3` at the end (start Degraded, fill named, fill cleared), plus one-answer at each `awaitConditions`. The Rust second half checks no handler call at all, and the first half checks none either.
- **W9. Checkpoints refused, one change until a check finds none due.** At the end Go requires one-answer and `changes.states() == [Degraded, OK]`. Rust checks only that `current_health()` has no conditions and is Ok. No handler call is checked after the second attempt. The OK publication to the handler is never asserted, and neither is one-answer at the start (no call, Health OK). Go's check that `writes_refused` holds at every poll of the back-off is replaced by `changes.len() == 1` after the second attempt; that substitute is acceptable on its own.
- **W10. One-answer reduced to states (minor).** The CheckpointRefused-cleared-by-another-store and DroppedTable tests compare only the `state` of each handler call. Go compares the last call's whole `Health` with `Health()`.
- **W11. `checkpoints_not_advancing` on a writable store.** Go's `requireHeldFrom` requires the condition to be absent at `since + 5 min - 1 ns` and present at `since + 5 min`. Rust advances the clock by 5 min and checks presence, `since` and detail only. It never checks absence one nanosecond earlier. The writable `hole_open` test beside it does make that check.

## Rust assertions with no Go support

None found. The extra assertions (return values of `record_hole`, `observe_checkpoint_lag`, `watermark_reached(None/8)` and `end_problem`; Health `since` moving only with state; `writes_refused` source order; `with_clock` re-dating `not_started`) follow Go source (`health_reader_conditions.go`, `health_inputs.go`, `health.go` `publishLocked`) or TIDY E6 item 8.

## Observations (not counted)

- O1. The close-race test counts only `StartError::Closed` failures, where Go counts any failed `Start`. A failed start with another error that did report would go uncounted.
- O2. The `TestFillOrStop` substitution exercises the not-filled branch only. A fill that returns `Err` and records its sequence is not tested, so mutating `!matches!(filled, Ok(true))` to `matches!(filled, Ok(false))` would survive.
- O3. `input_tests.rs` `given_both_reader_problems_then_reader_failing_names_each_since_the_earlier` ports the reader half of `TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_...` but its comment says only "Go: readerFailing". CLAUDE.md asks ported tests to name their Go test.
- O4. The E5 test `store/run/tests.rs` `given_failed_attempts_then_the_wait_doubles_until_one_progressed` was removed. Its behaviour is still covered by `reader_problem/tests.rs` (doubling, and a restart after progress).
