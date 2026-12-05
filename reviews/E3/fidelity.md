Commit: 0353d0bf57a559318dca0a22d01319d9b6418f5a
Verdict: fail

# Slice E3: test fidelity review

Go reference: `/home/user/gotoes` at d9c89c7. Rust: branch `slice-E3` at the commit above. `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres`: 620 tests passed, none skipped.

Scope: the test table of MAPPING.md, Area E, "Historical reads, gap fill and the store traits (slice E3)"; the rows this slice changed in "Append (slice E2a)", "The store's append (slice E2c)" and "Persisted watermark (slice E4)"; the historical cases in `internal/testutil/stream_ordering_*.go`; and every other test function in the Go files those rows name.

## Findings that decide the verdict

1. **Weakened: `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter`** (`query_builder_time_test.go`). Go passes 05:30 at a -07:00 offset and asserts that the argument is `fromTime.UTC()`. The Rust port (`src/query_sql/tests.rs`, `given_a_time_start_when_built_then_it_uses_an_inclusive_utc_parameter`) passes a time that is already UTC (`2026-07-19 12:30:00 UTC`), so the conversion to UTC is not exercised. `ReadQuery::select` does not convert: `pq_timestamp` writes the time in its own offset, so Go's input would give `2026-07-19 05:30:00-07:00`. The conversion happens only by side effect in `round_time::round_to_microsecond`, where `from_unix_timestamp_nanos` returns UTC. No test covers it: `src/round_time/tests.rs` uses UTC inputs only, and `OffsetDateTime`'s `==` compares instants, not offsets. A port with Go's input that asserts the parameter text `2026-07-19 12:30:00Z` on the path that does the conversion is needed.
2. **Weakened: `runPartialProgressCases`, historical** (`stream_ordering_progress_cases.go`). Go's `requireNext`/`requireNextWithin` checks each event's ID **and its sequence** (first, second, held, later). `contract_tests.rs::given_events_below_a_held_sequence_then_the_read_gives_them_before_it_waits` checks the IDs only.
3. **Weakened: `TestBatchedHistoricalQueries`, case "ToSequence bounds the read across batches"** (`batched_historical_test.go`). Go asserts 150 events and that every `Seq <= 150`. `basic_tests.rs::given_250_events_when_read_in_batches_then_every_range_is_read_whole_and_in_order` asserts only that 150 IDs come back.
4. **Weakened: `TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_*`** (`checkpoint_refusal_test.go`). Leaving out the INSERT count is recorded in MAPPING. But Go also asserts exactly one `level=WARN` line across the two reads, which counts every warning. `refusal_tests.rs::given_a_read_only_connection_when_reads_pass_several_intervals_then_the_store_warns_once` counts only `Warning::CheckpointRefused`, so a second warning of another kind would pass. Assert on `table.warnings().len() == 1`.
5. **Missing: four tests of `postgresstore/store_extended_test.go`**, a file the slice claims (for `TestStore_WaitForSequence`). Each tests this slice's historical read on PostgreSQL. None has a Rust test or a MAPPING row:
   - `TestStore_QueryEvents_ComplexFilters` (4 table cases: schema type; namespace and aggregate type; aggregate IDs id1, id4; aggregate IDs id1, id3, id5);
   - `TestStore_QueryEvents_Pagination` (`LatestN` 3 gives 3 events; `SinceSequence` 5 gives sequences 5 or above);
   - `TestStore_StreamPosition` (5 events; each state's position sequence equals the event's sequence, and the positions are consecutive). `basic_tests.rs::given_a_historical_read_then_each_event_carries_its_sequence_and_time_as_its_position` says "no Go test" and checks one event;
   - `TestStore_ConcurrentOperations` (5 writers of 10 appends beside 3 `LatestN` 20 readers, with no errors within 5 s).

## Table: Go tests and their status

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestBuildQuery_GivenPerBranchBoundariesWhenBuildingTheTailQueryThenBranchesAreCombinedWithOr` (`query_builder_latest_schema_test.go`) | ported | `query_sql/tests.rs::given_per_branch_boundaries_when_building_the_tail_query_then_branches_are_combined_with_or` (same SQL fragment; arguments as text plus INT8 types) |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` (`query_builder_time_test.go`) | **weakened** | finding 1 |
| `TestQueryBuilder_SingleFilter` (`query_builder_test.go`) | ported | `basic_tests.rs::given_three_aggregates_when_one_aggregate_id_is_asked_for_then_only_its_event_is_read` |
| `TestQueryBuilder_MultipleAggregateIDs` | ported | `basic_tests.rs::given_four_aggregates_when_two_aggregate_ids_are_asked_for_then_both_are_read` |
| `TestPostgresGetEventBySeq_GivenAMissingSequence_*` (`append_get_by_seq_test.go`) | ported | `basic_tests.rs::given_a_missing_sequence_when_read_by_sequence_then_it_is_not_found` |
| `TestPostgresGetEventBySeq_GivenAnExpiredEvent_*` | ported | `basic_tests.rs::given_an_expired_event_when_read_by_sequence_then_it_is_not_found` |
| the other six tests of `append_get_by_seq_test.go` | not in this slice | MAPPING, "The store's append (slice E2c)" |
| `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_*` (`snapshot_retry_test.go`) | ported | `snapshot_tests.rs::given_a_gap_filler_took_the_built_events_sequence_then_it_rebuilds_and_succeeds` |
| `TestPostgresSnapshotAppend_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_*` (`snapshot_append_test.go`) | ported, the `FastLoad` half not applicable (MAPPING row) | `snapshot_tests.rs::given_an_append_while_the_builder_runs_then_it_does_not_wait_and_falls_below_the_built_event`. It checks the through-sequence (the snapshot is [1, 2]), that the append does not wait (2 s), that `between < built`, and the scope read. See observation 3. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_*Notified` (`notification_channel_test.go`) | ported | `notify_tests.rs::given_a_store_on_its_own_table_when_a_snapshot_append_stores_then_the_tables_channel_is_notified` (stronger: exactly one notification) |
| `TestAppendEventFromSnapshot_GivenPgNotifyFails_*` (`notify_failure_test.go`) | ported | `notify_tests.rs::given_pg_notify_fails_when_a_snapshot_append_stores_then_it_commits_and_a_warning_names_it` |
| `snapshot_pool_test.go` | not applicable (MAPPING row: slice E7) | |
| `TestGapFill_GivenAReaderFrozenAfterItsNoWaitFillReachedTheServer_*` (`gap_fill_hold_test.go`) | ported at the fill (MAPPING row: Start is slice E5, the freezing proxy is slice E8) | `fill_tests.rs::given_a_no_wait_fill_then_a_waiting_fill_at_its_sequence_does_not_wait` (< 200 ms, as Go) |
| `TestGapFill_GivenANoWaitFill_ThenItIsOneMessageHoldingSetLocalAndTheInsertWithNoBindParameters` | ported at the fill (MAPPING row) | `fill_tests.rs::given_a_rolled_back_sequence_when_filled_without_waiting_then_one_message_commits_a_marker`. The message text (`SET LOCAL`, the insert, the sequence as a literal) is pinned by `gap_marker/tests.rs` from an earlier slice, and `batch_execute` sends one simple query. Go's count of one fill per `Start` goes with slice E5. |
| `TestHistoricalRead_GivenAWritableStoreOnAReadOnlyConnection_*` (`historical_refused_fill_test.go`) | ported | `refusal_tests.rs::given_a_read_only_connection_when_its_fill_is_refused_then_it_waits_warns_once_and_goes_on` |
| `TestHistoricalRead_GivenARoleWithoutInsert_*` | ported | `refusal_tests.rs::given_a_role_without_insert_when_its_fill_is_refused_then_it_retries_until_insert_is_granted` |
| `TestWatermark_GivenAReadOnlyConnection_WhenAReadWouldRecordACheckpoint_*` (`checkpoint_refusal_test.go`) | ported | `refusal_tests.rs::given_a_read_only_connection_when_a_read_would_record_a_checkpoint_then_it_succeeds_and_warns` |
| `TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_*` | **weakened** | finding 4. The INSERT count is not applicable (MAPPING row). |
| `TestWatermark_GivenARoleWithoutInsert_WhenAHistoricalReadPassesACheckpointInterval_*` | ported | `refusal_tests.rs::given_a_role_without_insert_when_a_read_passes_an_interval_then_every_event_is_read_and_it_warns` (1,000 events where Go has 1,001; the checkpoint is due at 1,000 in Go too, `watermark_checkpoint.go:143`) |
| `TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_*Health*` | not applicable (MAPPING row: slice E6) | |
| `TestSharedReader_GivenAReadOnlyConnection_*` (2) | not applicable (MAPPING E4 row: slices E5, E6) | |
| `TestWatermark_GivenAReaderStartingAboveAnUnprovenSequence_*` (`watermark_guard_test.go`) | ported | `watermark_read_tests.rs::given_a_read_starting_above_a_held_sequence_when_it_reads_far_then_it_records_no_checkpoint` |
| `TestWatermark_GivenPersistedCheckpoints_WhenReadHistoricallyOrBySequence_*` | ported | `watermark_read_tests.rs::given_persisted_checkpoints_when_read_historically_or_by_sequence_then_none_is_returned` |
| `TestWatermark_GivenCheckpointsWithDifferentDigitCounts_*` | ported | `watermark_read_tests.rs::given_four_and_five_digit_checkpoints_when_a_new_store_reads_then_it_starts_from_the_highest` (byte bound 3,000 × 19-byte binary `DataRow` in place of Go's row bound, MAPPING row) |
| `TestWatermark_GivenAPersistedWatermark_WhenANewStoreReads_*` (`watermark_persistence_test.go`) | ported | `watermark_read_tests.rs::given_a_persisted_watermark_when_a_new_store_reads_then_it_starts_from_it` |
| `TestWatermark_GivenAnEventErasedBelowTheWatermark_*` | ported | `watermark_read_tests.rs::given_an_event_erased_below_the_watermark_when_read_then_the_hole_is_not_filled` (`DELETE` in place of `EraseAggregateEvents`, MAPPING row) |
| `TestWatermark_GivenAPersistedWatermarkNearTheTip_*`, `TestWatermark_GivenOneThousandHolesInOneHundredThousandRows_*` | not applicable (MAPPING row "not ported"; Go runs them only in its full sweep; TIDY item 7) | |
| `TestWatermark_GivenConcurrentReaders_*`, `TestWatermark_GivenTheFirstLoadIsBlocked_*`, `TestWatermark_GivenAGapFillerTookTheCheckpointsSequence_*` | not in this slice | MAPPING, "Persisted watermark (slice E4)" |
| `TestAdvanceWatermark_GivenAReaderWhoseCachedPersistedWatermarkIsBelowAnErasedSequence_*` (`erased_below_persisted_test.go`) | ported | `fill_tests.rs::given_a_cached_watermark_below_an_erased_sequence_then_the_read_passes_it_without_a_marker` (asserts all 1,001 IDs where Go asserts the count; `DELETE` and a second store's read stand in for `EraseExpiredRun` and a started store, MAPPING row) |
| `TestAdvanceWatermark_GivenAReadOnlyReaderBehindAnErasureBelowThePersistedWatermark_*` | not applicable (MAPPING row) | see observation 1 on the reason the row gives |
| `runHistoricalOrderingCases`: more events than one page | ported | `contract_tests.rs::given_more_events_than_one_page_when_read_then_each_is_returned_once_in_order` |
| `runHistoricalOrderingCases`: append in flight at a page boundary | ported | `contract_tests.rs::given_an_append_in_flight_at_a_page_boundary_then_the_read_waits_for_it` |
| `runHistoricalOrderingCases`: rolled-back sequence at a page boundary | ported | `contract_tests.rs::given_a_rolled_back_sequence_at_a_page_boundary_then_every_committed_event_is_read` |
| `runGapMarkerCases` | ported, the live part not applicable (MAPPING row: slice E5) | `contract_tests.rs::given_a_gap_marker_when_read_every_way_but_live_then_it_is_never_returned` |
| `runPartialProgressCases`, historical | **weakened** | finding 2 |
| `runConcurrentOrderingCases`, historical | ported | `contract_tests.rs::given_four_readers_waiting_on_one_sequence_when_it_rolls_back_then_each_reads_the_rest` |
| `runLiveOrderingCases`, `runLatestNOrderingCases`, `runFilteredOrderingCases`, `runResumeOrderingCases`, the live cases of `runConcurrentOrderingCases` and `runPartialProgressCases` | not applicable (MAPPING row: slice E5) | |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_*` (`filter_contract_test.go`, 15 cases) | ported | `filter_contract_tests.rs::given_the_contracts_fixtures_when_each_case_is_read_historically_then_it_selects_its_events` (all 15 golden cases, exact order) |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_*` | not in this slice (slice E5) | |
| `TestBatchedHistoricalQueries`: "batched queries return all events" | ported | `basic_tests.rs::given_250_events_when_read_in_batches_then_every_range_is_read_whole_and_in_order` |
| `TestBatchedHistoricalQueries`: "ToSequence bounds the read across batches" | **weakened** | finding 3 |
| `TestBatchedHistoricalQueries`: "empty results stop iteration" | ported | same test |
| `TestBatchedHistoricalQueries`: "SinceSequence with ToSequence" | ported | same test (asserts every sequence from 101 to 200) |
| `TestStore_WaitForSequence` (`store_extended_test.go`) | ported | `basic_tests.rs::given_an_appended_sequence_then_the_wait_returns_and_for_a_later_one_it_waits` (the context error is a dropped future, decision 7) |
| `TestStore_QueryEvents_ComplexFilters` (4 cases) | **missing** | finding 5 |
| `TestStore_QueryEvents_Pagination` | **missing** | finding 5 |
| `TestStore_StreamPosition` | **missing** | finding 5 |
| `TestStore_ConcurrentOperations` | **missing** | finding 5 |
| `TestStore_New`, `TestStore_AddEventRaw`, `TestStore_CreateLiveStream` | not this slice's behaviour; no MAPPING row anywhere | observation 2 |
| `TestStoreCall_GivenAStatementBlockedOnALock_*` (`context_error_test.go`): `GetEventBySeq`, `WaitForSequence`, `QueryEvents`, each `/cancel` and `/deadline` | ported as decision 7 restates them (MAPPING row) | `drop_tests.rs::given_reads_blocked_on_a_lock_when_their_deadline_passes_then_they_end_and_the_store_reads_again`. The Go name is in the module doc, not in a comment above the test. What the dropped statement leaves is TIDY item 2, for the founder. |
| the `AddEvent`, `AddEventBatch` cases of the same test | not in this slice | `append_tests/store_append_tests/cancel_tests.rs` |

## Rust tests with no Go test

I checked each against the Go source it cites. Each is supported by that source:

- `basic_tests.rs`: positions, the start selectors, the at-least refusal (Go's `SequenceNotCommittedError` text), live refusal on a store not started, the held sequence above `ToSequence`, deferred boundaries, the batch through the trait, and the `get event by sequence:` failure.
- `fill_tests.rs`: the fills on their own, and `gapFillError`.
- `refusal_tests.rs::given_a_checkpoint_that_fails_otherwise_*` (`recordIfAnchored`, and `record watermark checkpoint %d:` in `watermark_checkpoint.go:176`).
- `seam_tests.rs`: statement counts, the `WaitForSequence` deadline and its text, and the 100 ms `livePollInterval`.
- `snapshot_tests.rs`: five attempts and their text (`snapshot_append.go:43`), the builder error, `read snapshot events:`.
- `query_sql/tests.rs`, `read_sql/tests.rs`: SQL text, spot-checked against `query_builder.go:27,62`, `latest_schema.go:34`, `ordered_reader.go:170` and `contiguity.go:204`.
- `event_row/tests.rs`, `round_time/tests.rs`, `query_stream/tests.rs`, `tests/read_api.rs`.

`Error::NotSupported` (a start or delivery this store does not know) has no Go form. Its MAPPING row records it as Rust-only. None found that asserts behaviour Go does not have.

## Observations (they do not decide the verdict)

1. MAPPING's row for `erased_below_persisted_test.go` says the read-only half "is a declared replica's (phase G)". Go's `TestAdvanceWatermark_GivenAReadOnlyReaderBehindAnErasureBelowThePersistedWatermark_*` is a writable store started on read-only connections, with the shared reader, `OnReaderError` and its back-off (slices E5 and E6), and Go runs it only in the full sweep. The deferral is recorded, but its reason is wrong.
2. `store_extended_test.go`'s `TestStore_New`, `TestStore_AddEventRaw` and `TestStore_CreateLiveStream` have no row in any MAPPING section (Area E's start, append and live slices).
3. `snapshot_append_test.go`'s `FastLoad` half (state total 12, sequences [1, 2, between]) is the projection package's. MAPPING calls that package "not ported", but PLAN.md has `gotoes-projection` (phase D). The `FastLoad` half belongs to that crate's tests, not "not ported".
4. Go runs these contracts on PostgreSQL: `TestStartPositionContract`, `TestFromLatestSchemaTypeContract`, `TestTimeErasureContract`, `TestSnapshotAppendContract`, `TestReservedKeyContract` (its snapshot case) and `TestPayloadDecodeContract`. Their historical cases test this slice's reads and snapshot append. Area E has no row for them; PLAN.md phase E step 9 defers the contract suites on PostgreSQL. `basic_tests.rs` comments name two of them. A row naming where they go is needed.
5. `drop_tests.rs`'s test names its Go test only in the module doc (CLAUDE.md: "A ported test names the Go test it came from in a comment").
