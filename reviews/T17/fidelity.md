Commit: 7ab369da35f5445ace1a4b35ad5f4a8a460bc0e5
Verdict: pass

# Slice T17: test fidelity review

Base 8f08b83713fb9b9e0f57e1220b7169d764136be8, reviewed 7ab369da35f5445ace1a4b35ad5f4a8a460bc0e5. Go reference: `/home/user/gotoes/postgresstore/*_test.go` at d9c89c7.

The slice is a tidy, so the question is whether every test of `gotoes-postgres` that existed at the base still exists at HEAD with the same inputs and assertions.

## Method

- `git grep -c '#\[tokio::test\|#\[test\]'` over `crates/gotoes-postgres`: 828 at the base, 829 at HEAD.
- Test function names compared at both commits: the only difference is the added `given_a_manual_clock_then_both_readings_are_the_clocks_own`. No test was removed or renamed.
- Every `Test...` Go name cited in `crates/gotoes-postgres`, paired with the Rust file that cites it: the two lists are identical at both commits (330 citations, 213 distinct Go tests). The `query_stream` to `store_stream` move is a 100% rename, and none of its tests changed.
- Assertion lines (`assert*!`, `expect_err`, `panic!`): 2411 at the base, 2412 at HEAD. Each changed assertion line in `git diff 8f08b83 HEAD -- crates/gotoes-postgres` was read (listed below).
- Every changed helper was read against the one it replaces (listed below).
- `cargo nextest run -p gotoes-postgres` at HEAD (CARGO_BUILD_JOBS=4): 829 run, 829 passed.

## Helper changes checked

| Change | Before | After | Effect on assertions |
|---|---|---|---|
| `database_tests::pool(config, size)` | Local `pool_of`/`pool_from` with `wait_timeout(WAIT)`, where WAIT is 5 s in append, read and watermark tests. The live, reader_step and store/tests pools had no wait timeout. | `wait_timeout(POOL_WAIT)`, where POOL_WAIT is 5 s. Every call keeps its earlier size (1, 2 or 4). | The same deadline where there was one. A 5 s deadline where there was none. No pool size changed. Not looser. |
| `core_store` | `Store::from_source(source, config, NoTls, table)` | `Store::from_connector(source, Connector::new(config, NoTls), table)`. Every call passes the same source and config. | None. |
| `HeldClock::wall_at` | `FixedClock(wall)`, used in owner_and_clock, settings and selection tests: a fixed wall time and `Instant::now()` | A fixed wall time and `Instant::now()` | Same readings. |
| `HeldClock::instant_at` | `HeldInstant(i)`, used in fill_tests: `now_utc()` and a fixed instant | `now_utc()` and a fixed instant | Same readings. |
| ULID time check (owner_and_clock_tests) | Hand-written Crockford decode of the first 10 characters | `ulid::Ulid::from_string(..).timestamp_ms()`, which also requires a valid ULID | Same comparison with the same expected millisecond value. Slightly stricter. |
| `poll_next`, `next_within` | Local copies in read_tests, live_tests and public_store_tests | One shared copy with the same body | None. |
| `live_tests::next`, `recovery_tests::next_seq` | `timeout(DELIVERY, poll_next)`, then expect in time, then expect not ended | `next_within(stream, DELIVERY)` with the same expects | None. |
| `public_store_tests::ids_of` to `stream_ids(events, DEADLINE)` | `while let Some(Some(item))`: a timeout ended the read silently | `.expect("an item in time")`: a timeout fails the test | Stricter. |
| Relay (`relay`, `serve_relay`, `relayed_config`) | Three copies: watermark_read (counting), cancel_tests (delaying, copy_bidirectional) and reader_tests (copy_bidirectional) | One relay with a delay (ZERO or 200 ms) that counts the server's bytes. Same split-copy logic as the earlier counting relay. | The byte counts in watermark_read_tests are measured the same way. The cancel test now actually goes through its relay (see finding 2). |
| Drop tests: `await_lock_wait_of(pid)` (drop_read_tests x2, drop_tests notify) | Waited for any client backend waiting on a lock whose statement named `pg_get_serial_sequence`, `pg_constraint` or `pg_notify` | Waits for the lock wait of the session that runs the append. `pid` is read from `table.client` with `pg_backend_pid()`, and `AppendTable::append` runs on that same client. | The match is narrower, and the assertions on the statement text (`assert_eq!` / `starts_with`) are unchanged. Stricter, not looser. |
| `kit_tests` `Store` alias renamed `KitStore` | | | None. |

## Findings

1. Missing: none. Weakened: none.
2. The cancel test `given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server` was weaker at the base than it claimed, and HEAD fixes this. The base appended `127.0.0.1:<relay>` to the cluster's settings after the Unix socket, and the driver tries hosts in order, so its connections never went through the relay. HEAD's `relayed_config` connects only through the relay (TIDY.md "2026-12-08, slice T17" item 3).
3. Observation, not a weakening: `relayed_config` has no `connect_timeout`. The cancel test's old settings inherited the 5 s `CONNECT_DEADLINE` from `cluster_config`, and its pool now connects through the relay with no connect deadline of its own. The 5 s pool wait does not bound connection creation. Nextest's 10 s kill still bounds the test, and the earlier `relayed_config` in reader_tests had no connect timeout either. Consider adding `.connect_timeout(CONNECT_DEADLINE)` to `relayed_config`, in line with the rule that every wait has a deadline.
4. Added test `reader_problem::tests::given_a_manual_clock_then_both_readings_are_the_clocks_own`: it is supported.
   - What it asserts: `Timestamp::read(&clock)` takes its wall reading from `clock.now()` and its monotonic reading from `clock.instant()`, on a `ManualClock` moved 90 s ahead so that neither reading can equal the system clock.
   - Go source: Go's `time.Now()` gives one value that carries both the wall and the monotonic reading, so both readings come from the same source.
   - Rust decisions: the store's clock stands in for `time.Now()` (founder decision 6), and decision 29 keeps both readings. So both readings coming from the given clock is the Rust form of Go's single source. TIDY.md "2026-12-07, slice E6" item 16 records the gap this test closes.
   - No Go test covers it, and its comment cites the decision and the TIDY item rather than claiming a Go test. It asserts nothing beyond what the Go source and the recorded decisions support.
5. No other Rust test asserts new behaviour. The only other non-test change, `Store::timestamp` calling `Timestamp::read`, keeps the same readings.

## Go tests and their status

Every Go test cited by name in `crates/gotoes-postgres`, with the Rust files that cite it at HEAD. Each Go test has the same files at the base and at HEAD, and the tests in those files are unchanged or changed only as the helper table above records. The other Go tests in `postgresstore` are cited nowhere in this crate at either commit. They are ported in other crates (for example `gotoes-testkit`) or recorded in `MAPPING.md`, and this slice changes none of them.

| Go test | Status | Rust file(s) at HEAD |
|---|---|---|
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | ported, unchanged at HEAD | src/database_tests/append_tests/notify_tests.rs, src/database_tests/append_tests/store_append_tests/notify_tests.rs, src/notification/tests.rs |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | ported, unchanged at HEAD | src/database_tests/live_tests/stream_tests.rs |
| `TestAddEventBatch_GivenPgNotifyFails_WhenTenEventsAreAppended_ThenTheAppendCommitsAndOneWarningNamesTheHighestSequenceAndTheBatchSize` | ported, unchanged at HEAD | src/database_tests/append_tests/notify_tests.rs, src/database_tests/append_tests/store_append_tests/notify_tests.rs |
| `TestAddEvent_` | ported, unchanged at HEAD | src/database_tests/listener_tests.rs |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported, unchanged at HEAD | src/database_tests/append_tests/notify_tests.rs, src/database_tests/append_tests/store_append_tests/notify_tests.rs, src/notification/tests.rs |
| `TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | ported, unchanged at HEAD | src/database_tests/append_tests/notify_tests.rs, src/database_tests/append_tests/store_append_tests/notify_tests.rs |
| `TestAdvanceWatermark_GivenAReaderWhoseCachedPersistedWatermarkIsBelowAnErasedSequence_ThenItPassesOverItWithoutAGapMarker` | ported, unchanged at HEAD | src/database_tests/read_tests/fill_tests.rs |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/notify_tests.rs, src/notification/tests.rs |
| `TestAppendEventFromSnapshot_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/notify_tests.rs |
| `TestAppendRetry_GivenABatchWhoseSecondSequenceIsTaken_WhenAppended_ThenTheWholeBatchRetriesAndReferencesResolve` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestAppendRetry_GivenAConcurrentAppendOfTheSameEventKey_WhenItCommitsFirst_ThenTheDuplicateIsReportedAndNotRetried` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestAppendRetry_GivenAPoolOfOneConnection_WhenASequenceIsTaken_ThenTheRetrySucceedsWithoutWaitingForASecondConnection` | ported, unchanged at HEAD | src/database_tests/append_tests/store_tests.rs |
| `TestAppendRetry_GivenFiveSequencesTakenByGapMarkers_WhenAppending_ThenItFailsNamingEachLostSequence` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestAppendRetry_GivenFourSequencesTakenByGapMarkers_WhenAppending_ThenTheFifthAttemptSucceeds` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestAppendStatementCache_GivenAShapeSeenBefore_WhenAsked_ThenItIsNotPreparedAgain` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs, src/statement_cache/tests.rs |
| `TestAppendStatementCache_GivenMaxShapesCached_WhenANewShapeIsAsked_ThenItIsNotPreparedAndTheCacheStaysAtTheBound` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs, src/statement_cache/tests.rs |
| `TestAppendStatementCache_GivenPreparingFails_` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs |
| `TestAppendStatementCache_GivenPreparingFails_WhenAsked_ThenTheErrorIsReturnedAndNothingIsCached` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs |
| `TestAppendStatementCache_GivenTheCacheFillsWhileAShapeIsBeingPrepared_WhenPrepared_ThenTheShapeIsNotKeptAndRunsUnprepared` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs |
| `TestAppendStatement_GivenAKeyRepeatedInTheBatchAndAlreadyStored_WhenAppended_ThenTheStoredSequenceIsReported` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs |
| `TestAppendStatement_GivenAKeyRepeatedInTheBatchAndAnEarlierPositionAlreadyStored_WhenAppended_ThenTheEarlierPositionIsReported` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs |
| `TestAppendStatement_GivenAKeyRepeatedInTheBatchAndNothingStored_WhenAppended_ThenTheRepeatIsReportedWithNoSequence` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs |
| `TestAppendStatement_GivenALargeBatchWhereEachEventReferencesThePrevious_WhenAppended_ThenEveryReferenceNamesThePreviousSequence` | ported, unchanged at HEAD | src/database_tests/append_tests/order_tests.rs |
| `TestAppendStatement_GivenALargeBatch_WhenAppended_ThenStoredSequencesIncreaseWithBatchPosition` | ported, unchanged at HEAD | src/database_tests/append_tests/order_tests.rs |
| `TestAppendStatement_GivenGapFillersRacingForTheNextSequence_WhenBatchesAppend_ThenEveryAppendSucceedsOrFailsLoudlyAndReferencesResolve` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_WhenAppended_ThenEveryBatchAppendsAndTheCacheStaysAtTheBound` | ported, unchanged at HEAD | src/database_tests/append_tests/statement_cache_tests.rs |
| `TestApplySchema_GivenACreatedTimeIndex_WhenATimeComparisonIsExplained_ThenTheIndexIsUsable` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenANewTable_WhenInspected_ThenHasNoEraseOnNewerColumn` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenANewTable_WhenInspected_ThenTimeColumnsStoreInstants` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenARealisticScopeWhenTheBoundaryLookupIsExplainedThenTheOwnerSchemaSequenceIndexIsUsed` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs, src/schema_check/tests.rs |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenTheEraseOnNewerColumnAndItsIndex_WhenRunTwice_ThenBothAreDropped` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds` | ported, unchanged at HEAD | src/database_tests/apply_schema_tests.rs, src/schema_check/tests.rs |
| `TestAtLeastSequence` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestBatchedHistoricalQueries` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestBehindConsumerContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter` | ported, unchanged at HEAD | src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/stream_tests.rs |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_` | ported, unchanged at HEAD | src/database_tests/live_tests/ordering_tests.rs |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_ThenNothingAboveTheHeldSequenceIsBufferedUntilItCommitsAndTheBoundHolds` | ported, unchanged at HEAD | src/buffer/tests/event_buffer.rs |
| `TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved` | ported, unchanged at HEAD | src/buffer/tests/event_buffer.rs, src/database_tests/live_tests/stream_tests.rs |
| `TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt` | ported, unchanged at HEAD | src/buffer/tests/event_buffer.rs |
| `TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound` | ported, unchanged at HEAD | src/buffer/tests/event_buffer.rs |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint` | ported, unchanged at HEAD | src/buffer/tests/prefill.rs, src/database_tests/live_tests/lifecycle_tests.rs, src/database_tests/reader_step_tests.rs |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder` | ported, unchanged at HEAD | src/buffer/tests/prefill.rs |
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip` | ported, unchanged at HEAD | src/buffer/tests/prefill.rs, src/database_tests/reader_step_tests.rs |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour` | ported, unchanged at HEAD | src/buffer/tests/prefill.rs, src/database_tests/live_tests/stream_tests.rs, src/database_tests/reader_step_tests.rs |
| `TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend` | ported, unchanged at HEAD | src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/lifecycle_tests.rs |
| `TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero` | ported, unchanged at HEAD | src/buffer/tests/event_buffer.rs, src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/lifecycle_tests.rs, tests/buffer_stats_api.rs |
| `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments` | ported, unchanged at HEAD | src/append_statement_sql/tests.rs, src/database_tests/append_tests/order_tests.rs |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | ported, unchanged at HEAD | src/query_sql/tests.rs |
| `TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr` | ported, unchanged at HEAD | src/query_sql/tests.rs |
| `TestCheckpointDue` | ported, unchanged at HEAD | src/persisted_watermark/tests.rs |
| `TestCheckpointDue_GivenAnotherStoresCheckpointSeen_ThenTheMinuteCountsFromIt` | ported, unchanged at HEAD | src/persisted_watermark/tests.rs |
| `TestCheckpointDue_GivenTheFirstCheck_ThenTheMinuteCountsFromIt` | ported, unchanged at HEAD | src/persisted_watermark/tests.rs |
| `TestCheckpointsNotAdvancing_GivenARiseOfThePersistedWatermark_ThenTheTimeStartsAgainFromIt` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestCheckpointsNotAdvancing_GivenAWritableStoreWhoseCheckpointsAreRefused_ThenItIsReportedFiveMinutesAfterRowsPassTheCheckpoint` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestCheckpointsNotAdvancing_GivenRowsPastTheCheckpointWithNoRise_ThenItIsReportedAfterFiveMinutes` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestCheckpointsNotAdvancing_GivenTheCheckpointCatchesUp_ThenItClears` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestCheckpointsNotAdvancing_GivenTheWatermarkOnlyOnePastTheCheckpoint_ThenNothingIsTracked` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestClassifyReaderError` | ported, unchanged at HEAD | src/error_class/tests.rs |
| `TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures` | ported, unchanged at HEAD | src/error_class/tests.rs |
| `TestClock` | ported, unchanged at HEAD | src/database_tests/watermark_tests.rs, src/database_tests/watermark_tests/cadence_tests.rs, src/database_tests/watermark_tests/load_tests.rs, src/persisted_watermark/tests.rs |
| `TestConstructors_ValidateInputOnce` | ported, unchanged at HEAD | src/default_owner/tests.rs, src/store/tests.rs |
| `TestDefaultOnReaderError_GivenACheckpointFailure_ThenItSaysLiveReadsGoOn` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_ThenItLogsAtWarnNamingTheFailure` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAReadFailure_ThenItSaysLiveReadsWait` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDefaultOnReaderError_GivenAnUnrecoverableFailure_ThenItLogsAtErrorThatTheReaderStopped` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames` | ported, unchanged at HEAD | src/table_name/tests.rs |
| `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` | ported, unchanged at HEAD | src/erasure/aggregate_tests.rs |
| `TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem` | ported, unchanged at HEAD | src/buffer/tests/prefill.rs |
| `TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem` | ported, unchanged at HEAD | src/buffer/tests/erasure.rs |
| `TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt` | ported, unchanged at HEAD | src/erasure/expired_tests.rs |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | ported, unchanged at HEAD | src/erasure/expiry_tests.rs |
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported, unchanged at HEAD | src/erasure/expiry_tests.rs |
| `TestEvent` | ported, unchanged at HEAD | src/database_tests/append_tests.rs, src/database_tests/append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests.rs, src/database_tests/append_tests/store_append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests/notify_tests.rs |
| `TestFillOrStop_GivenAFillThatDoesNotWaitAndFails_ThenTheSequenceIsRecorded` | ported, unchanged at HEAD | src/database_tests/reader_step_tests.rs |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents` | ported, unchanged at HEAD | src/database_tests/read_tests/filter_contract_tests.rs |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel` | ported, unchanged at HEAD | src/database_tests/read_tests/filter_contract_tests.rs |
| `TestFromLatestSchemaTypeContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs, src/database_tests/read_tests/basic_tests.rs |
| `TestFromNow_GivenARecoverableFillFailure_ThenOpeningDuringRetryPreservesContiguousDelivery` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs |
| `TestGapFill_GivenANoWaitFill_ThenItIsOneMessageHoldingSetLocalAndTheInsertWithNoBindParameters` | ported, unchanged at HEAD | src/database_tests/read_tests/fill_tests.rs, src/gap_marker/tests.rs |
| `TestGapFill_GivenAReaderFrozenAfterItsNoWaitFillReachedTheServer_ThenAnotherReadersFillAtThatSequenceDoesNotWait` | ported, unchanged at HEAD | src/database_tests/read_tests/fill_tests.rs |
| `TestGapFilledCheckpoint` | ported, unchanged at HEAD | src/system/tests.rs |
| `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError` | ported, unchanged at HEAD | src/reader_error_log/tests.rs |
| `TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError` | ported, unchanged at HEAD | src/health/tests/input_tests.rs, src/reader_error_log/tests.rs |
| `TestHealthTracker_GivenAProblemThatReachesItsThresholdWithNoFurtherAttempt_ThenTheTimerPublishesReaderFailing` | ported, unchanged at HEAD | src/health/tests/tracker_tests.rs |
| `TestHealthTracker_GivenCloseBeforeStart_WhenStartFollows_ThenHealthStaysClosedAndASecondCloseDoesNothing` | ported, unchanged at HEAD | src/health/tests/tracker_tests.rs |
| `TestHealth_GivenAFillRefusedOnAReadOnlyConnection_ThenWritesRefusedNamesTheFillAtOnceAndClearsAtTheAdvanceAfterTheHoleCloses` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestHealth_GivenAStartedStore_WhenItIsClosed_ThenItIsFailedWithConditionClosedAndOnHealthChangeIsNotCalled` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestHealth_GivenAStoreClosedBeforeStart_ThenItIsFailedWithConditionClosed` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestHealth_GivenAStoreNotStarted_ThenItIsFailedWithConditionNotStartedSinceTheStoreWasBuilt` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestHealth_GivenCheckpointsRefusedForWantOfInsert_ThenWritesRefusedHoldsBetweenAttemptsAndOneChangeIsPublishedUntilACheckFindsNoneDue` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestHealth_GivenTheReaderStopsOnADroppedTable_ThenItIsFailedWithReaderStoppedNamingTheFailure` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestHealth_GivenTheReadersCheckpointRefusedForWantOfInsert_WhenAnotherStoreRecordsOne_ThenTheReadersNextCheckClearsIt` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestHealth_WhenACallerChangesTheReasonsItWasGiven_ThenTheStoresHealthIsUnchanged` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestHistoricalRead_GivenARoleWithoutInsert_WhenItsFillAtARolledBackHoleIsRefused_ThenItRetriesTheFillAndGoesOnOnceInsertIsGranted` | ported, unchanged at HEAD | src/database_tests/read_tests/refusal_tests.rs |
| `TestHistoricalRead_GivenAWritableStoreOnAReadOnlyConnection_WhenItsFillAtAHoleIsRefused_ThenItWaitsWarnsOnceAndGoesOnOnceTheAppendCommits` | ported, unchanged at HEAD | src/database_tests/read_tests/refusal_tests.rs |
| `TestHoleOpen_GivenAHoleRecorded_ThenItIsReportedOnceHeldForHoleOpenAfter` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestHoleOpen_GivenAWritableStoresReaderWaitingInFillGap_ThenTheHoleIsTrackedWhileItWaitsAndReportedAfterThirtySeconds` | ported, unchanged at HEAD | src/database_tests/live_tests/health_tests.rs |
| `TestHoleOpen_GivenAnotherSequenceRecorded_ThenItsTimeStartsAgain` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestHoleOpen_GivenTheSameSequenceRecordedAgain_ThenItKeepsItsFirstTime` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestHoleOpen_GivenTheWatermarkPassesTheHole_ThenTheRecordClears` | ported, unchanged at HEAD | src/health/tests/condition_tests.rs |
| `TestListenerDialer_GivenATCPConnection_SetsTheUserTimeoutAndKeepalive` | ported, unchanged at HEAD | src/listener/tests.rs |
| `TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_WhenTheStreamOpens_ThenItsBranchStartsFromTheBeginning` | ported, unchanged at HEAD | src/database_tests/live_tests/start_rule_tests.rs |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_WhenAFromLatestSchemaTypeStreamOpens_ThenItDeliversTheHeldEventOnceItCommits` | ported, unchanged at HEAD | src/database_tests/live_tests/start_rule_tests.rs |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_ThenItDeliversTheHeldEventOnceItCommits` | ported, unchanged at HEAD | src/database_tests/live_tests/start_rule_tests.rs |
| `TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex` | ported, unchanged at HEAD | src/table_name/tests.rs |
| `TestNewWithConfig_GivenAZeroConfig_ThenItUsesTheDefaultTableOwnerAndBound` | ported, unchanged at HEAD | src/store/tests.rs |
| `TestNewWithConfig_GivenEveryFieldSet_ThenTheStoreUsesThem` | ported, unchanged at HEAD | src/store/tests.rs |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen` | ported, unchanged at HEAD | src/database_tests/listener_tests.rs |
| `TestOnHealthChange_GivenACallbackThatBlocks_ThenHealthAndCloseDoNotWaitForIt` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestOnHealthChange_GivenSeveralChangesDuringACall_ThenTheNextCallCarriesTheLatestHealth` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestOnHealthChange_WhenTheCallbackClosesTheStore_ThenCloseReturnsAndNoFurtherCallIsMade` | ported, unchanged at HEAD | src/database_tests/live_tests/health_change_tests.rs |
| `TestPostgresAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs |
| `TestPostgresAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenWritesNothing` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence` | ported, unchanged at HEAD | src/database_tests/append_tests/retry_tests.rs |
| `TestPostgresAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences` | ported, unchanged at HEAD | src/database_tests/append_tests/order_tests.rs |
| `TestPostgresAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs |
| `TestPostgresAppend_GivenAnIdenticalEventKeyAndContent_WhenRetried_ThenReturnsTheOriginalSequenceAndKeepsOneEvent` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_WhenRetried_ThenKeepsTheOriginalOrigin` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal` | ported, unchanged at HEAD | src/database_tests/append_tests/duplicate_tests.rs, src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_ThenStoresEquivalentEvents` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` | ported, unchanged at HEAD | src/erasure/aggregate_tests.rs |
| `TestPostgresGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestPostgresGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestPostgresOrigin_GivenTheSameEventKeyWithDifferentOrigins_WhenAppended_ThenIdempotencyKeepsTheFirstOrigin` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/duplicate_tests.rs |
| `TestPostgresSnapshotAppend_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_WhenFastLoaded_ThenMatchesAFullReplay` | ported, unchanged at HEAD | src/database_tests/read_tests/snapshot_tests.rs |
| `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` | ported, unchanged at HEAD | src/append/tests/prepare_tests.rs |
| `TestQueryBuilder_MultipleAggregateIDs` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestQueryBuilder_SingleFilter` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_WhenReadLiveAndHistorically_ThenBothDeliverTheRowAtItsMicrosecond` | ported, unchanged at HEAD | src/database_tests/live_tests/stream_tests.rs |
| `TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows` | ported, unchanged at HEAD | src/database_tests/read_tests/query_match_tests.rs |
| `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes` | ported, unchanged at HEAD | src/internal_row/tests.rs, src/query_match/tests.rs |
| `TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted` | ported, unchanged at HEAD | src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/stream_tests.rs |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds` | ported, unchanged at HEAD | src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/ordering_tests.rs |
| `TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt` | ported, unchanged at HEAD | src/buffer/tests/reader_buffer.rs, src/database_tests/live_tests/stream_tests.rs |
| `TestReaderRetryDelay_DoublesFromOneSecondToAMinute` | ported, unchanged at HEAD | src/reader_problem/tests.rs |
| `TestReaderStep_IsFillForAGapFillAndReadOtherwise` | ported, unchanged at HEAD | src/error/reader_step_tests.rs |
| `TestReservedKeyContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestResult` | ported, unchanged at HEAD | tests/append_api.rs, tests/health_api.rs, tests/live_api.rs, tests/read_api.rs, tests/store_api.rs |
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | ported, unchanged at HEAD | src/database_tests/schema_sql_tests.rs |
| `TestSeqRefEncodingContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount` | ported, unchanged at HEAD | src/error_class/tests.rs |
| `TestSharedReaderFail_WhenAStreamWakesOnTheFailure_ThenHealthIsAlreadyFailed` | ported, unchanged at HEAD | src/shared_reader/tests.rs |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_WhenTheReaderLoadsIt_ThenEveryLiveNextAndEveryLaterLiveQueryReturnItNamingTheRow` | ported, unchanged at HEAD | src/database_tests/live_tests/reader_tests.rs |
| `TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs, src/database_tests/watermark_tests/refusal_tests.rs |
| `TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_ThenTheProblemGoesOnAndTheBackOffStartsAgain` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs, src/reader_problem/tests.rs |
| `TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_ThenTheProblemGoesOnWithThatCause` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs, src/reader_problem/tests.rs |
| `TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_ThenTheDeliveryProblemGoesOn` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs, src/reader_problem/tests.rs |
| `TestSharedReader_GivenALatestNStreamNotYetRead_WhenTheReaderFails_ThenItsFirstNextReturnsTheReadersError` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalReachesOnReaderError` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs |
| `TestSharedReader_GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_ThenTheStreamWaitsAndDeliversOnceItCommits` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs |
| `TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOff` | ported, unchanged at HEAD | src/database_tests/live_tests/reader_tests.rs |
| `TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOffWhileStreamsDeliverAtThePoll` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs, src/database_tests/watermark_tests/refusal_tests.rs |
| `TestSharedReader_GivenASlowOnReaderError_ThenTheReaderWaitsForEachCallBeforeItsBackOff` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_GivenAStreamWithATablePageQueued_WhenTheReaderFails_ThenNextReturnsTheErrorBeforeThePagesNextEvent` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTimeAndTheBackOffBetweenThem` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs, src/reader_problem/tests.rs |
| `TestSharedReader_GivenItsTableIsDropped_ThenEveryLiveNextAndEveryLaterLiveQueryReturnTheReadersError` | ported, unchanged at HEAD | src/database_tests/live_tests/failure_tests.rs |
| `TestSharedReader_GivenMoreNotificationsThanLibPQBuffers_WhenClosed_ThenCloseReturns` | ported, unchanged at HEAD | src/database_tests/live_tests/close_tests.rs |
| `TestSharedReader_GivenNoOnReaderError_WhenItsQueriesFail_ThenTheAttemptIsLoggedAtWarnAndTheStreamDeliversOnceTheyWork` | ported, unchanged at HEAD | src/database_tests/live_tests/retry_tests.rs |
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver` | ported, unchanged at HEAD | src/database_tests/live_tests/failure_tests.rs |
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorReceivesTheFailureMarkedUnrecoverable` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorRunsAfterLiveQueriesReturnTheFailure` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection` | ported, unchanged at HEAD | src/database_tests/live_tests/failure_tests.rs, src/database_tests/live_tests/reports_tests.rs |
| `TestSharedReader_WhenOnReaderErrorClosesTheStore_ThenCloseReturns` | ported, unchanged at HEAD | src/database_tests/live_tests/reports_tests.rs |
| `TestSnapshotAppendContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_WhenAppended_ThenItRebuildsAndSucceeds` | ported, unchanged at HEAD | src/database_tests/read_tests/snapshot_tests.rs |
| `TestStartPositionContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs, src/database_tests/read_tests/basic_tests.rs |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported, unchanged at HEAD | src/database_tests/schema_check_tests.rs, src/schema_check/tests.rs |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds` | ported, unchanged at HEAD | src/database_tests/live_tests/lifecycle_tests.rs, src/database_tests/schema_check_tests.rs, src/schema_check/tests.rs |
| `TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt` | ported, unchanged at HEAD | src/database_tests/live_tests/lifecycle_tests.rs |
| `TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_ThenStartSucceeds` | ported, unchanged at HEAD | src/database_tests/live_tests/reader_tests.rs |
| `TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_ThenStartSucceedsAndTheStreamDeliversOnceItCommits` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs |
| `TestStart_GivenARecoverableProofFailure_WhenCloseRacesStart_ThenAFailedStartReportsNothing` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs |
| `TestStart_GivenARoleWithoutInsertAndACheckpointDue_ThenStartSucceedsAndTheReaderRetriesTheCheckpoint` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs |
| `TestStart_GivenATableThatDiffersFromApplySchema_` | ported, unchanged at HEAD | src/database_tests/live_tests/lifecycle_tests.rs |
| `TestStart_GivenATableThatDiffersFromApplySchema_ThenTheErrorNamesTheTableAndEveryDifference` | ported, unchanged at HEAD | src/database_tests/schema_check_tests.rs, src/schema_check/tests.rs |
| `TestStart_GivenNoTable_ThenTheErrorNamesTheTable` | ported, unchanged at HEAD | src/database_tests/schema_check_tests.rs, src/schema_check/tests.rs |
| `TestStart_GivenTheListenerIsRefused_ThenStartReturnsNilAtOnceAndAWarningNamesTheTableAndTheError` | ported, unchanged at HEAD | src/database_tests/live_tests/lifecycle_tests.rs |
| `TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError` | ported, unchanged at HEAD | src/database_tests/append_tests/store_append_tests/cancel_tests.rs, src/database_tests/read_tests/drop_tests.rs |
| `TestStoreLifecycleContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestStore_ConcurrentOperations` | ported, unchanged at HEAD | src/database_tests/read_tests/extended_tests.rs |
| `TestStore_QueryEvents_ComplexFilters` | ported, unchanged at HEAD | src/database_tests/read_tests/extended_tests.rs |
| `TestStore_QueryEvents_Pagination` | ported, unchanged at HEAD | src/database_tests/read_tests/extended_tests.rs |
| `TestStore_StreamPosition` | ported, unchanged at HEAD | src/database_tests/read_tests/extended_tests.rs |
| `TestStore_WaitForSequence` | ported, unchanged at HEAD | src/database_tests/read_tests/basic_tests.rs |
| `TestStreamOrderingContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestTable` | ported, unchanged at HEAD | src/database_tests/append_tests.rs |
| `TestTableName` | ported, unchanged at HEAD | src/database_tests.rs |
| `TestTableName_` | ported, unchanged at HEAD | src/database_tests/table_name_tests.rs |
| `TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_IsRefusedByTheConstructorAndApplySchema` | ported, unchanged at HEAD | src/database_tests/table_name_tests.rs, src/table_name/tests.rs |
| `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted` | ported, unchanged at HEAD | src/store/tests.rs, src/table_name/tests.rs |
| `TestTimeErasureContract` | ported, unchanged at HEAD | src/database_tests/kit_tests.rs |
| `TestWatermark_GivenACheckpointWhoseIdAndPayloadDisagree_WhenRead_ThenTheReadFailsNamingTheRow` | ported, unchanged at HEAD | src/checkpoint/tests.rs |
| `TestWatermark_GivenAGapFillerTookTheCheckpointsSequence_WhenACheckpointIsRecorded_ThenItRetriesWithANewSequence` | ported, unchanged at HEAD | src/database_tests/watermark_tests/record_tests.rs |
| `TestWatermark_GivenAPersistedWatermark_WhenANewStoreReads_ThenItStartsFromTheWatermark` | ported, unchanged at HEAD | src/database_tests/read_tests/watermark_read_tests.rs |
| `TestWatermark_GivenAReadOnlyConnection_WhenAReadWouldRecordACheckpoint_ThenTheReadSucceedsAndAWarningNamesTheTable` | ported, unchanged at HEAD | src/database_tests/read_tests/refusal_tests.rs, src/database_tests/watermark_tests/refusal_tests.rs |
| `TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_ThenTheStoreWarnsOnceAndEachReadTriesAgain` | ported, unchanged at HEAD | src/database_tests/read_tests/refusal_tests.rs, src/database_tests/watermark_tests/refusal_tests.rs |
| `TestWatermark_GivenAReaderStartingAboveAnUnprovenSequence_WhenItReadsFar_ThenItRecordsNoCheckpoint` | ported, unchanged at HEAD | src/database_tests/read_tests/watermark_read_tests.rs |
| `TestWatermark_GivenARoleWithoutInsert_WhenAHistoricalReadPassesACheckpointInterval_ThenItReturnsEveryEventAndAWarningNamesTheTable` | ported, unchanged at HEAD | src/database_tests/read_tests/refusal_tests.rs, src/database_tests/watermark_tests/refusal_tests.rs |
| `TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_WhenAHistoricalReadsCheckpointIsRefused_ThenHealthReportsItUntilAHistoricalReadRecordsOne` | ported, unchanged at HEAD | src/database_tests/live_tests/checkpoint_report_tests.rs |
| `TestWatermark_GivenAnEventErasedBelowTheWatermark_WhenHistoryIsRead_ThenTheHoleIsNotCheckedAgain` | ported, unchanged at HEAD | src/database_tests/read_tests/watermark_read_tests.rs |
| `TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_WhenRead_ThenTheReadFailsNamingTheRow` | ported, unchanged at HEAD | src/checkpoint/tests.rs, src/database_tests/watermark_tests/load_tests.rs |
| `TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest` | ported, unchanged at HEAD | src/checkpoint/tests.rs, src/database_tests/read_tests/watermark_read_tests.rs, src/database_tests/watermark_tests/load_tests.rs |
| `TestWatermark_GivenConcurrentReaders_WhenTheyPersistTheWatermark_ThenItNeverMovesDownAndEveryCheckpointIsContiguous` | ported, unchanged at HEAD | src/database_tests/watermark_tests/cadence_tests.rs |
| `TestWatermark_GivenPersistedCheckpoints_WhenReadHistoricallyOrBySequence_ThenNoCheckpointIsReturned` | ported, unchanged at HEAD | src/database_tests/read_tests/watermark_read_tests.rs |
| `TestWatermark_GivenTheFirstLoadIsBlocked_WhenAnotherReaderStartsWithAShortDeadline_ThenItReturnsAtItsDeadline` | ported, unchanged at HEAD | src/database_tests/watermark_tests/load_tests.rs, src/persisted_watermark/tests.rs |
