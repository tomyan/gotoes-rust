Commit: d6a64479ac1f834736e671af6927b6d86438f469
Verdict: pass

## Confirm pass at the merge (d6a6447)

`d6a6447` merges origin/main (`cac7642`) into slice-E7 at `5cb6e52`. I compared it with `d3441d7`, the commit my last pass covered.

`git diff --stat d3441d7 d6a6447 -- crates` is empty, so no code or test in any crate has changed since that pass. Outside the crates, the changes are:
- `PLAN.md` gains founder decision 73 (store-generic tests and `next_within` in the kit).
- `TIDY.md`'s factoring entry 6 is marked decided.
- `TIDY.md` "2026-12-08, slice E7" gains item 10, the adversary's capped survivors.
- `reviews/E7/` changes.

Item 10 names the error texts of the expired erasure and of the overdue measurement, and the commit task's discard. None of the Go test files of this slice asserts any of those texts. I searched them for `failed to erase`, `erase expired events: `, `read the oldest expiry`, `measure the oldest`, `start erase transaction` and `commit erase` and found none. So item 10 records no lost or weakened Go test.

`MAPPING.md` is unchanged since `d3441d7`.

I ran `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-postgres` at `d6a6447`: 888 tests ran and all 888 passed. The verdict for `d3441d7` stands.


## Confirm pass at d3441d7

I read `git diff e7ae6a7 d3441d7 -- . ':!reviews'`, which covers the changed tests, MAPPING.md's E7 rows and TIDY.md "2026-12-08, slice E7" items 5 and 9. I ran `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-postgres`: 888 tests ran and all 888 passed in 13.0 s. Each round-1 finding is answered. No Go test of the slice is now missing or weakened.

### Finding 1 (missing `historicalNoWaitFill`): answered

`erasure_tests/health_tests.rs::given_a_store_read_only_at_start_when_a_historical_reads_fill_that_does_not_wait_is_accepted_then_the_store_is_ok` has Go's setup:
- a role read-only by default, then lifted;
- an append held at S1, then S1+1 committed, then S1+2 rolled back, then S1+3 committed;
- a historical read after S1.

It asserts everything Go asserts, and in one place more:
- The read returns exactly `["above-the-held", "above-the-hole"]`. Go checks only that the count is 2.
- The shared reader's watermark is below the held sequence. `None < Some(since)` matches Go's zero watermark.
- The store ends with no condition.
- The health change handler's calls are `[Degraded, Ok]`.

One difference in setup: `read_after` repeats the read while it fails. Go's `lift` sets `SetMaxIdleConns(0)`, so Go never reuses a connection whose session has ended. Rust's `lift` ends the role's sessions instead, so the pool can hand out a dead connection once. The read only has to succeed in the end, and the watermark and states checks still show that a historical read's fill, not the reader's, cleared the start source. I do not count this as a weakening.

### Finding 2 (gap-fill case does not check the handler's calls): answered

`live_tests/health_tests.rs::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears` now follows Go's order: it holds an append, commits one above it, then rolls the held one back. It now ends with `degraded_then_ok`, which waits for the handler's last call and asserts the calls are `[Degraded, Ok]`, as Go's `changes.states()` check does. The gap-marker assertion is kept.

### Finding 3 (count case weakened): answered

`expired_tests.rs::given_expired_and_unexpired_events_of_an_aggregate_type_then_a_filtered_read_returns_the_unexpired_two` has Go's inputs: three expired and two unexpired events of aggregate type `count-test`, read through a filter on namespace and aggregate type. It expects 2, as Go does.

One small leftover remains. The comment above `given_expired_unexpired_and_permanent_events_then_a_historical_read_returns_all_but_the_expired` still names "count queries exclude expired events" as well. That case now has its own test, so the comment could name only the first case. This does not change any status.

### Finding 4 (comment): answered

The comment in `erasure/aggregate_tests.rs` no longer claims a store-side check. It now says there is no call a store could delete anything in, which matches the MAPPING row.

### TIDY item 5

It now names only `erased_below_persisted_test.go`'s read-only-reader test, which MAPPING gives to slices E5 and E6. Its reason no longer claims that a held append is lacking. It now says the test runs in Go's full sweep only, and that the crate has what it needs to port it. The MAPPING tests row now lists `health_erasure_test.go`'s fourth test as ported in its checkpoint and no-wait fill cases, with the gap-fill case in slice E6's test.

### Other changed tests

Two tests now repeat what Go does once, because Rust's `lift` ends sessions where Go's lets the pool drop idle connections:
- `erasure_tests/health_tests.rs::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears` makes runs until the store holds no condition (`runs_until_ok`, bounded by `REPORTED`), where Go makes one run after the lift.
- `read_after`, above, repeats the historical read.

Both tests still assert Go's handler states (`[Degraded, Degraded, Ok]` and `[Degraded, Ok]`), so a failed run or read that changed the health would fail them.

The new tests have no Go test of their own. Each names the Go source or MAPPING row it rests on:
- `buffer_tests`: the dropped erasure before the `DELETE`'s reply, which rests on decision 7.
- `failure_tests`: the refused commit; the refused `DELETE` on a pool of one (Go's deferred `Rollback`); a pool that cannot connect (Go's `BeginTx`, MAPPING's `start erase transaction` text).
- `loop_tests`: one run a minute (`RunExpiredErasure`'s ticker).
- `overdue_tests`: `lastOverdue` (`eraseExpiredAndReport`).
- `error/erase/tests.rs`: the unwrapped watermark load error (`erasureOverdue`).
- `handler/tests.rs`: calls one at a time and in order (`deliverReports`; TIDY item 9).
- `health/tests/erasure_tests.rs`: `describeErasureOverdue`'s order of the two ages, and `time.RFC3339` written in the time's own offset.

None of them asserts behaviour that Go or an approved row does not support.

## Round 1, at e7ae6a7 (verdict then: fail)
### Scope

Slice E7 at `e7ae6a7` (branch `slice-E7`, base `ee37aa2`), against Go at `d9c89c7` (`/home/user/gotoes`). I read the Go test files listed in `MAPPING.md` area E, section "Erasure: the erasure loop, `EraseAggregateEvents` and removal from the buffer (slice E7)", last row. I compared each one with the Rust tests in `src/database_tests/live_tests/erasure_tests/`, `src/health/tests/erasure_tests.rs`, `src/erasure/*_tests.rs`, `src/store/lifecycle/tests.rs`, `src/store/erase/tests.rs` and `tests/erase_api.rs`, and with every changed test in `git diff ee37aa2 e7ae6a7`.

I ran `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-postgres`: 876 tests ran and all 876 passed in 14.6 s.

### Findings

1. **Missing: `health_erasure_test.go`, `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart`, case "a historical read's gap fill that does not wait" (`historicalNoWaitFill`).** No Rust test checks it. The MAPPING row and `TIDY.md` "2026-12-08, slice E7" item 5 record it as not ported because "each needs a held append and a read-only reader; a test slice can add them". That is a deferral. It is not an item left out, and it is not a Go construct with no Rust form. The stated obstacle also does not hold. The crate already has a held append: `database_tests::read_tests::hold` / `Held`, which is `pub(super)` in `database_tests` and is used by `public_store_tests.rs`. This slice adds `read_only_by_default_role` and `lift` in `erasure_tests/health_tests.rs`. The behaviour under test is built: `store/contiguity.rs`'s `fill` calls `write_accepted(WriteSource::Fill)` after a no-wait fill, as Go's `fillGapWithoutWaiting` does (`gap_fill.go:86`). Go asserts that the handler's states are `[Degraded, OK]` and that the shared reader's watermark is still below the held sequence, so that the historical read's fill is what cleared the start source.

2. **Weakened: the same Go test, case "a gap fill".** `TIDY.md` item 5 and the E7 test's comment give this case to slice E6's `health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears`. Go asserts `require.Equal(t, []gotoes.HealthState{gotoes.HealthDegraded, gotoes.HealthOK}, changes.states())`. The Rust test checks only that the current health has no reasons and that one gap marker exists. It never checks the health change handler's calls, so it would still pass with an extra change or a missing one. The input also differs. In Go, the append above the hole commits while the held append is still open, and the reader waits on the hole until the rollback. In Rust, the sequence is rolled back before the append above it. Compare `src/database_tests/live_tests/erasure_tests/health_tests.rs`'s checkpoint case: it does assert `states(&reporting) == [Degraded, Ok]`.

3. **Weakened: `erasure_filtering_test.go`, `TestQueryTimeErasureFiltering`, case "count queries exclude expired events".** `expired_tests.rs::given_expired_unexpired_and_permanent_events_then_a_historical_read_returns_all_but_the_expired` names both this case and "expired events are excluded from queries", but it has only the inputs of the first case: one expired, one active and one permanent event, read with a namespace filter. Go's count case has its own table with three expired and two unexpired events of aggregate type `count-test`, read with a filter on both namespace and aggregate type, and expects 2. No Rust test reads expired rows through a filter that has an aggregate type, so the expiry condition combined with an aggregate-type filter goes unchecked.

4. **Comment that is not true (not a status change).** `src/erasure/aggregate_tests.rs`, above `given_one_parameter_empty_then_no_scope_is_made_and_there_is_no_statement`, says: "That nothing is deleted is checked against the store in `database_tests::erasure_tests`." No test there or anywhere else does this. The MAPPING row's reason is a different one: no empty scope can be made, so there is no call and nothing can be deleted. That reason covers the Go test's "nothing is deleted" half. The comment should say the same.

### Go tests and their status

#### `buffer_erase_test.go`

| Go test | Status |
|---|---|
| `TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem` | ported: `buffer_tests::given_the_readers_read_of_the_rows_has_run_when_the_erasure_commits_before_the_reader_takes_them_then_no_stream_receives_them` (same count, next sequence and entry count; the pausing proxy is `PausingRelay`) |
| `TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem` | ported: `buffer_tests::given_the_prefill_has_run_when_the_erasure_commits_before_start_takes_the_rows_then_the_buffer_never_holds_them` (`held == kept..=kept` covers Go's `Entries` and `OldestSeq`) |

#### `erase_aggregate_test.go`

| Go test | Status |
|---|---|
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` | ported: `tests/erase_api.rs::given_the_store_then_it_is_an_eraser_store_whose_error_holds_an_erase_error` |
| `TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate` | ported: `aggregate_tests::given_one_aggregate_of_two_schema_types_and_its_neighbours_when_erased_then_only_its_events_go` (count 3, 0 left, 1 for each of the four neighbours); also `erase_api.rs::given_a_quote_when_its_aggregate_is_erased_through_the_trait_then_it_is_deleted_and_counted` |
| `TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` (4 cases) | not applicable, MAPPING row: no empty `EraseScope` can be made (decision 48); the four refusals are `erasure/aggregate_tests.rs::given_one_parameter_empty_then_no_scope_is_made_and_there_is_no_statement`. See finding 4 for its comment |
| `TestPostgresEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | ported: `aggregate_tests::given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_stored` |
| `TestPostgresEraseAggregateEventsReturnsZeroWhenNothingMatches` | ported: `aggregate_tests::given_no_event_of_the_aggregate_when_erased_then_none_is_deleted_and_the_count_is_zero` |
| `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_ThenTheErasedEventsAreNotDeliveredFromTheBuffer` | ported: `aggregate_tests::given_a_live_stream_behind_the_erasure_then_the_erased_events_are_not_delivered_from_the_buffer` |

#### `erasure_test.go`

| Go test | Status |
|---|---|
| `TestEraseExpiredEvents` / "erases only expired events below watermark" | ported: `expired_tests::given_expired_and_unexpired_events_about_a_watermark_then_only_the_expired_one_at_or_below_it_is_erased` |
| `TestEraseExpiredEvents` / "respects batch size" | ported: `expired_tests::given_five_expired_events_when_erased_in_batches_of_two_then_each_call_erases_two` |
| `TestEraseExpiredEvents` / "returns zero when no expired events" | ported: `expired_tests::given_only_an_unexpired_event_then_none_is_erased` |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | ported: `expired_tests::given_an_expiry_written_nine_hours_from_utc_then_the_read_hides_it_and_the_erasure_deletes_it` |

#### `erasure_run_test.go`

| Go test | Status |
|---|---|
| `TestErasureRun_GivenExpiredEventsBelowAndAboveThePersistedWatermark_ThenOnlyThoseBelowAreDeleted` | ported: `expired_tests::given_expired_events_below_and_above_the_persisted_watermark_then_a_run_deletes_only_those_below` (the checkpoint is recorded directly, not by the reader; the assertions are the same or stronger) |
| `TestErasureRun_GivenMoreExpiredEventsThanABatch_ThenItErasesBatchesUntilOneIsShort` | ported: `expired_tests::given_five_expired_events_when_erased_in_batches_of_two_then_three_batches_delete_all_five` |
| `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_ThenItIsDroppedFromTheBuffer` | ported: `expired_tests::given_an_expired_event_in_the_buffer_when_it_is_erased_then_it_is_dropped_from_the_buffer` |
| `TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt` | ported: `expired_tests::given_a_batch_size_below_one_then_the_erasure_is_refused_naming_it_and_nothing_is_erased` (0 and -1; Go's zero count is the `Err`) |

#### `erasure_run_failure_test.go`

| Go test | Status |
|---|---|
| `TestErasureRun_GivenARoleWithoutDelete_ThenEachFailedRunIsPassedToOnReaderErrorAsOneProblemUntilARunSucceeds` | ported: `run_failure_tests::given_a_role_without_delete_then_each_failed_run_is_one_attempt_of_one_problem_until_a_run_succeeds` (step, `RetryIn(1 min)` for Go's `Unrecoverable == false` and `RetryIn`, table, 42501, attempts 1 and 2, same `since`, new problem, three reports) |
| `TestErasureRun_GivenTheReaderStoppedUnrecoverably_WhenARunFails_ThenItIsStillReported` | ported: `run_failure_tests::given_the_reader_stopped_on_a_dropped_table_when_a_run_fails_then_it_is_still_reported` |
| `TestErasureRun_GivenARunCutShortByItsContext_ThenNothingIsReported` | ported: `run_failure_tests::given_runs_waiting_on_a_locked_row_when_they_are_dropped_then_nothing_is_reported`. Go repeats 10 times and Rust 3 times. Go repeats only because a report can race the context's cancellation; a dropped Rust future cannot report, so I do not count the lower number as a weakening |

#### `erasure_overdue_test.go`

The log level is read from `ReaderFailure::log_level`, as the MAPPING row records (decision 3).

| Go test | Status |
|---|---|
| `TestErasureRun_GivenAFailedRunThenASuccessfulOne_ThenNothingIsLoggedAtError` | ported: `overdue_tests::given_a_failed_run_then_a_successful_one_then_the_failure_is_at_warn_and_the_event_is_erased` |
| `TestErasureRun_GivenErasureFailsAndTheOldestDueRowExpiredTwoHoursAgo_ThenTheSecondFailedRunIsLoggedAtError` | ported: `overdue_tests::given_the_oldest_due_row_expired_two_hours_ago_then_the_second_failed_run_is_at_error` (exactly 115 min on a `ManualClock`, where Go allows ±30 s) |
| `TestErasureRun_GivenABackfilledRowOverAnHourOverdueThatAWritableStoreErasesBetweenTwoFailedRuns_ThenNothingIsLoggedAtError` | ported: `overdue_tests::given_a_row_over_an_hour_overdue_that_another_store_erases_between_two_failed_runs_then_neither_is_at_error` |
| `TestErasureRun_GivenAReadOnlyStoreWhoseRowsAWritableStoreErases_ThenNoRowIsOverdueAndNothingIsLoggedAtError` | ported: `overdue_tests::given_a_read_only_store_whose_rows_another_store_erased_then_no_row_is_overdue_and_the_failure_is_at_warn` |

#### `erasure_loop_sweep_test.go`

| Go test | Status |
|---|---|
| `TestErasureLoop_GivenAnExpiredEventBelowThePersistedWatermark_WhenAMinutePassesAfterStart_ThenItIsDeleted` | ported: `loop_tests::given_an_expired_event_below_the_persisted_watermark_then_it_is_deleted_a_minute_after_start_and_not_before` |
| `TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsDeleted` | ported: `loop_tests::given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_deleted` |
| `TestErasureLoop_GivenARoleWithoutDelete_WhenAMinutePassesAfterStart_ThenTheFailedRunIsPassedToOnReaderError` | ported: `loop_tests::given_a_role_without_delete_when_a_minute_passes_then_the_failed_run_is_given_to_the_handler` |
| `TestErasureLoop_GivenAQuietTableWithFewerThanACheckpointIntervalOfEvents_WhenTwoMinutesPassAfterStart_ThenAnExpiredEventIsDeleted` | ported: `loop_tests::given_a_quiet_table_with_no_checkpoint_when_two_minutes_pass_then_an_expired_event_is_deleted` |
| `TestCheckpointByTime_GivenThreeStoresOnATableAppendedToEveryTwoSeconds_*` | not applicable: the MAPPING row assigns it to slice E4 |

#### `health_erasure_test.go`

| Go test | Status |
|---|---|
| `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds` (with `overdueAfterTwoRefusedRuns`) | ported: `erasure_tests::health_tests::given_erasure_refused_for_want_of_delete_then_writes_refused_at_the_first_run_and_erasure_overdue_at_the_second_until_a_run_succeeds` (exact detail where Go checks a prefix) |
| `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds` | ported: `erasure_tests::health_tests::given_erasure_overdue_when_another_store_erases_and_the_next_run_is_refused_then_only_the_refusal_holds` |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenAnErasureRunSucceedsLater_ThenWritesRefusedNoLongerNamesStart` | ported: `erasure_tests::health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears` |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart` / "a gap fill" | **weakened** (finding 2): `live_tests::health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears` does not assert the states `[Degraded, OK]` |
| same / "a watermark checkpoint" | ported: `erasure_tests::health_tests::given_a_store_read_only_at_start_when_its_reader_records_a_checkpoint_later_then_the_store_is_ok` |
| same / "a historical read's gap fill that does not wait" | **missing** (finding 1) |

#### Internal health tests

| Go test | Status |
|---|---|
| `health_log_agreement_internal_test.go`: `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError` (6 cases) | ported: `health/tests/erasure_tests.rs::given_the_same_failed_erasure_run_then_erasure_overdue_holds_exactly_when_it_is_logged_at_error`. All six cases are there; Go's zero `previous` is `None`. Go's attempt 2 is 1 here, and neither rule reads the attempt (`health_evaluate.go:157`) |
| `health_tracker_internal_test.go`: `TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_ThenReasonsAreOrderedByConditionAndReaderFailingIsSinceTheEarlierProblem` | ported: `health/tests/erasure_tests.rs::given_both_reader_problems_and_erasure_overdue_then_reasons_are_ordered_by_condition`, on the inputs and evaluation the tracker uses (order, `since` of the earlier problem, detail; same 10 min and 6 min offsets) |

#### Other files

| Go test | Status |
|---|---|
| `snapshot_pool_test.go`: `TestSnapshotAppend_GivenABoundedPool_WhenSnapshotAppendsAndErasuresRunTogether_ThenEveryOneCompletes` (4 cases) | ported: `aggregate_tests::given_a_bounded_pool_when_snapshot_appends_and_an_erasure_run_together_then_every_one_completes`. Go's unbounded pool (`SetMaxOpenConns(0)`) has no Rust form; the pool size is `NonZeroUsize` (MAPPING's builder row), and 16 is above the 10 calls. One 5 s deadline over all the calls is stricter than Go's 5 s for each call |
| `erasure_filtering_test.go`: `TestQueryTimeErasureFiltering` / "expired events are excluded from queries" | ported: `expired_tests::given_expired_unexpired_and_permanent_events_then_a_historical_read_returns_all_but_the_expired` |
| same / "count queries exclude expired events" | **weakened** (finding 3) |
| same / "live stream excludes expired events" | ported: `expired_tests::given_an_expired_event_then_a_live_stream_from_before_it_does_not_deliver_it` |
| `erasure_integration_test.go`: `TestPostgresStore_ErasureField` / "event without erasure config" | ported: `expired_tests::given_an_event_without_an_erasure_then_it_reads_back_with_none` |
| same / "event with erasure config - future implementation" | not applicable: `t.Skip` in Go; the MAPPING row says "its one test that runs" |
| `watermark_persistence_test.go`: `TestWatermark_GivenAnEventErasedBelowTheWatermark_WhenHistoryIsRead_ThenTheHoleIsNotCheckedAgain` | ported: `read_tests::watermark_read_tests::given_an_event_erased_below_the_watermark_when_read_then_the_hole_is_not_filled`, which now erases with `erase_aggregate_events` and asserts the count of 1 |

### Changed tests that existed before

- `erasure/aggregate_tests.rs`: `given_each_refusal_then_its_text_is_gos` and `given_several_parameters_empty_then_the_first_in_gos_order_is_named` are removed together with `erasure::scope`. Nothing is lost: `gotoes/src/erase_scope/tests.rs` (slice A8) checks the same texts and the first-empty order, and `golden_tests.rs` still checks all 15 refused combinations against Go's texts through `EraseScope::new`.
- `golden_tests.rs` and `expired_tests.rs` (unit): only the type of the refusal changed; the assertions are unchanged.
- `live_tests.rs::back_offs` no longer counts the 60 s delay (`TIDY.md` item 3). No caller expects a 60 s back-off; the callers ask for 1 s and 2 s.
- `live_tests::health_tests::given_checkpoints_refused_for_want_of_insert_...` grants DELETE so that the loop's runs succeed. Its assertions are unchanged (`TIDY.md` item 3).

### Rust tests with no Go test

Each of these is supported by a MAPPING row or by Go source:

- `buffer_tests::given_an_erasure_whose_commit_was_sent_when_its_future_is_dropped_then_the_rows_go_and_the_buffer_drops_them` and `store/erase/tests.rs::given_a_connection_held_alone_then_it_is_discarded_and_otherwise_left`: the `EraserStore` row (the commit task and `COMMIT_DEADLINE`).
- `aggregate_tests::given_an_erasure_waiting_on_a_lock_when_its_future_is_dropped_then_the_statement_is_cancelled_and_nothing_is_deleted`: decision 7, stated in the same row.
- `expired_tests::given_no_persisted_watermark_then_a_run_erases_nothing`: decision 36; Go binds 0.
- `tests/erase_api.rs::given_a_dropped_table_when_an_aggregate_is_erased_then_the_error_is_an_erase_error`: the `EraseError` row.
- `store/lifecycle/tests.rs::given_two_tracked_readers_when_one_starts_guard_drops_then_only_that_one_is_untracked`: the `trackBuffer` row.
- `settings_tests::given_a_tls_choice_when_an_append_waiting_on_a_lock_is_dropped_then_the_cancel_request_uses_it`: decision 57 and `TIDY.md` "2026-12-08, slice T17" item 8.
- `health/tests/erasure_tests.rs`: `given_alerting_runs_then_a_run_that_is_not_...` (`recordErasureRun`), `given_erasure_overdue_and_refusals_when_a_run_succeeds_then_all_three_clear` (`endProblem(problemErasure)`), `given_an_unknown_age_then_the_detail_names_since_...` (`describeErasureOverdue`, RFC 3339, the MAPPING row's UTC note), `given_durations_then_they_are_written_as_go_writes_them_...` (`time.Duration.Round(time.Second).String()`).
- `run_failure_tests::given_the_reader_stopped_on_a_dropped_table_...` adds `ErasureOverdue::Unknown` and the joined text `measure the oldest row due for erasure: ` (`shared_reader_erasure.go:74`, `errors.Join`'s newline). `overdue_tests::given_a_read_only_store_whose_rows_...` adds SQLSTATE 25006, which is what a read-only session returns.

### Outside this slice

`TIDY.md` item 5 also records that `erased_below_persisted_test.go`'s `..._GivenAReadOnlyReaderBehindAnErasureBelowThePersistedWatermark_*` is not ported. MAPPING gives it to slices E5 and E6, so I have not counted it here. The reason given for it, the lack of a held append, does not hold for that test either.
