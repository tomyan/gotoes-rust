Commit: e02d5a9ac6a79aec7d7746bcc774264a2a862ed7
Verdict: pass

# Fidelity review, slice E5, round 5 (confirm at e02d5a9)

e02d5a9 merges main at 742b75e (slice C3) into slice-E5. Nothing that this review rests on changed since 250f48b:
- `git diff 250f48b e02d5a9` is empty for `crates/gotoes-postgres`, `crates/gotoes-testkit`, `crates/gotoes` and `Cargo.lock`;
- `MAPPING.md`'s E5 section is identical.

Test run: `CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-postgres` at e02d5a9 gave 745 tests, 745 passed, 0 skipped (13.6 s).

The review below still holds: no Go test is missing or weakened.

# Fidelity review, slice E5, round 4 (confirm at 250f48b)

250f48b merges main (1b3a1fb) into slice-E5. `git diff b88bc76 250f48b` changes only:
- `Cargo.lock`: `serde_json` 1.0.154 to 1.0.157;
- `PLAN.md`: decisions 67 to 69;
- `TIDY.md`: E5 item 13, the adversary's survivors;
- the review files.

`crates/` and `MAPPING.md` are byte-identical to b88bc76, so no test and no mapping row changed. Test run: `CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-postgres` at 250f48b gave 745 tests, 745 passed, 0 skipped (14.0 s).

The round-3 review below therefore still holds for 250f48b: no Go test is missing or weakened.

# Fidelity review, slice E5, round 3

Reviewed: `git diff origin/main...b88bc76` (crate `crates/gotoes-postgres`), and the changes since round 2 in `git diff ea76ec1 b88bc76`. The Go reference is `gotoesdev/gotoes` at `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9` (`postgresstore`, `internal/testutil`, `internal/filtercontract`).

Test run: `CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-postgres` on the tree at 3a131ee gave 745 tests, 745 passed, 0 skipped (16.8 s). 3a131ee is b88bc76 plus review files only; `crates/` is identical between the two.

No Go test is missing or weakened. Every Go test in scope is ported, or not applicable for a reason recorded in `MAPPING.md`. Rounds 1 and 2 are closed.

## Round-2 findings

1. **`TestBufferBound_GivenAStreamBelowTheBuffer_*`: closed.**
   - The test waits until the reader's watermark is 48 before the first read, so the floor no longer moves while the stream reads.
   - It then takes `oldest` from `buffer_stats().held`, read after the wait.
   - For each of the 48 events it asserts the sequence and `online == (seq >= oldest)`, which is Go's check.
2. **Store drop closes the live half: now rests on a recorded row.**
   - MAPPING row 7 (`close`) says, marked provisional, "Dropping the last handle on the store closes it as `close` does, without waiting for the tasks to end", pending the founder (`TIDY.md`, "2026-12-06, slice E5", item 12).
   - `reader_tests.rs::given_a_started_store_when_it_is_dropped_then_its_streams_end` therefore asserts recorded, if provisional, behaviour.
   - If the founder chooses otherwise, this test and the row change together.
3. **`settings_tests.rs` comment: closed.** It now cites `time.Now()` in `live_stream.go` and the `timeprovider.Provider` row.

## New since round 2

4. **`failure_tests.rs::given_its_table_is_dropped_*` now also checks that no `LISTEN` backend is left after the failure.**
   - The check runs before `close`, so the failure is what closes the connection.
   - This matches the connection half of Go's `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection`; Go's `fail` calls `closeListener` (`shared_reader_failure.go:191`).
   - The half about the log at Error stays with slice E6.
   - Note on the record: the MAPPING E5 table still lists this test among "the other four" of `shared_reader_failure_test.go` left to E6. It is now ported in part, so the row could say so. This does not affect the verdict.
5. **`close_tests.rs::given_a_first_poll_waiting_for_a_connection_when_closed_then_it_ends_at_once`.**
   - A first poll that is resolving a `LatestN` start, and waiting for the pool's one connection, ends with `StreamClosed` when the store closes.
   - This is supported by Go's gate: `streamGate.enter`/`outcome` give `ErrStreamClosed` once the stream is closed, and the stream's read context is cancelled (`stream_gate.go`, `live_stream.go`).
6. **Library change in `store/run.rs`.** When the reader fails for good, its listener task is aborted (Go: `fail` → `closeListener`). This is covered by item 4.

No Rust test was found asserting behaviour that no Go test, Go source or recorded row supports.

## Go tests and their status

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestStartPositionContract` | ported | `kit_tests.rs::given_the_start_position_contract_then_the_store_keeps_it` |
| `TestTimeErasureContract` | ported | `kit_tests.rs::given_the_time_erasure_contract_then_the_store_keeps_it` |
| `TestFromLatestSchemaTypeContract` | ported | `kit_tests.rs::given_the_latest_schema_type_contract_then_the_store_keeps_it` |
| `TestReservedKeyContract` | ported | `kit_tests.rs::given_the_reserved_key_contract_then_the_store_keeps_it` |
| `TestSeqRefEncodingContract` | ported | `kit_tests.rs::given_the_seq_ref_encoding_contract_then_the_store_keeps_it` |
| `TestSnapshotAppendContract` | ported | `kit_tests.rs::given_the_snapshot_append_contract_then_the_store_keeps_it` |
| `TestStoreLifecycleContract` | ported | `kit_tests.rs::given_the_store_lifecycle_contract_then_the_store_keeps_it` |
| `TestStreamOrderingContract`, cases with no held append | ported | `kit_tests.rs::given_the_stream_ordering_contract_then_the_store_keeps_it` |
| `TestBehindConsumerContract` | ported | `kit_tests.rs::given_the_behind_consumer_contract_then_the_store_keeps_it` |
| `TestStreamLifecycleContract` | not applicable | M2 row: `Close` then read, context and concurrent `Next` have no Rust form |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_*` | ported | `filter_contract_tests.rs::given_the_contracts_fixtures_when_each_case_is_read_historically_*` (E3) |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_*` | ported | `filter_contract_tests.rs::given_the_contracts_fixtures_when_each_case_is_streamed_*` |
| live ordering: held append commits (x2 modes) | ported | `ordering_tests.rs::given_an_append_in_flight_below_a_committed_event_*`; run once, `DisableNotifications` has no Rust form (recorded) |
| live ordering: held append rolls back (x2 modes) | ported | `ordering_tests.rs::given_an_append_in_flight_that_rolls_back_*` |
| live ordering: FromNow, the earlier commits after the later | ported | `ordering_tests.rs::given_a_stream_from_now_*` |
| live ordering: gap filler took the writer's sequence | not applicable here | recorded as E3's (`read_tests`) |
| `runLatestNOrderingCases`; filtered case with many events | ported | kit (`assert_stream_ordering`) |
| filtered: non-matching held below a matching event | ported | `ordering_tests.rs::given_a_non_matching_append_in_flight_below_a_matching_event_*` |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_*` | ported | `start_rule_tests.rs::given_a_held_sequence_below_the_latest_row_when_a_latest_n_stream_opens_*` |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_*` | ported | `start_rule_tests.rs::given_a_held_sequence_below_the_latest_row_of_a_type_*` |
| `TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_*` | ported | `start_rule_tests.rs::given_a_type_whose_only_event_is_above_the_watermark_*` |
| `live_start_not_ready_test.go` (3), `unreachable_*_test.go`, `from_now_reader_test.go` first test | not applicable | MAPPING E5 table: slice E8 |
| `TestFromNow_GivenAHeldSequenceAboveTheCursor_*` | ported (covered) | `ordering_tests.rs` FromNow case; `start_rule_tests.rs` |
| `from_now_retry_test.go` | not applicable | MAPPING E5 table: slice E6 |
| `TestAddEventBatch_GivenALiveStream_*` | ported | `stream_tests.rs::given_a_live_stream_when_ten_events_are_appended_in_one_batch_*` |
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_*` | ported | `reader_step_tests.rs::given_fifteen_hundred_rows_when_proven_and_prefilled_*` |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_*` | ported | `reader_step_tests.rs::given_five_rows_of_one_megabyte_*`; `stream_tests.rs::given_a_row_below_the_buffer_*` |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_*` | not applicable | MAPPING E5 table: covered by the five-row stream; not ported because of the 30 s limit |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_*` | ported | `reader_step_tests.rs::given_a_rolled_back_hole_*`; `lifecycle_tests.rs::given_a_thousand_rows_and_no_checkpoint_*` |
| `TestBufferBound_GivenMoreThanTheBoundAppended_*` | ported | `stream_tests.rs::given_more_than_the_bound_appended_*`; `event_buffer.rs` |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_*` | ported | `ordering_tests.rs` first case (nothing above the held sequence is buffered); `event_buffer.rs::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_*` (eviction) |
| `TestBufferBound_GivenOneRowLargerThanTheBound_*` | ported | `event_buffer.rs::given_one_row_larger_than_the_bound_*` (P7) |
| `TestBufferBound_GivenAStreamBelowTheBuffer_*` | ported | `stream_tests.rs::given_more_than_the_bound_appended_*` (waits for watermark 48, then `online == (seq >= oldest)` and the sequence for each of 48 events) |
| `TestBufferBound_GivenTwoHundredMegabytesAppended_*` | ported at unit level | `event_buffer.rs::given_two_hundred_mebibytes_added_*`; the store-level run is not ported (recorded) |
| `buffer_cost_test.go` (3) | not applicable | TIDY E5 item 7 |
| `TestQueuedCount_GivenFiveEventsCommittedTogether_*` | ported | `stream_tests.rs::given_five_events_committed_together_*` |
| `TestQueuedCount_GivenAFilteredStream_*` | ported | `stream_tests.rs::given_a_filtered_stream_*` |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_*` | ported | `ordering_tests.rs::given_a_row_committed_above_a_held_sequence_*` |
| `TestBufferStats_GivenAStartedStoreWithAppends_*` | ported | `lifecycle_tests.rs::given_a_started_store_with_appends_*` |
| `TestBufferStats_GivenAnUnstartedStore_*` | ported | `lifecycle_tests.rs::given_an_unstarted_store_*` (`None`, recorded idiom) |
| `buffer_erase_test.go` (2) | not applicable | MAPPING E5 table: slice E7 |
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_*` | ported | `failure_tests.rs::given_the_listener_connection_is_terminated_*` |
| `TestSharedReader_GivenItsTableIsDropped_*` | ported | `failure_tests.rs::given_its_table_is_dropped_*` |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_*` | ported | `reader_tests.rs::given_a_checkpoint_that_does_not_decode_*` |
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection` | ported (connection half); log half not applicable | `failure_tests.rs::given_its_table_is_dropped_*` (no LISTEN backend left after the failure, before `close`); the log at Error is slice E6's (MAPPING E5 table) |
| `shared_reader_failure_test.go`, the other two (`GivenALatestNStreamNotYetRead`, `GivenAStreamWithATablePageQueued`) | not applicable | MAPPING E5 table: slice E6 |
| `shared_reader_callback_test.go`, `_retry_test.go`, `_checkpoint_test.go`; `shared_reader_start_test.go` other than the malformed checkpoint | not applicable | MAPPING E5 table: slice E6 |
| `TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt` | ported | `lifecycle_tests.rs::given_a_malformed_checkpoint_when_started_*` |
| `TestStart_GivenNoTable_*` | ported | `schema_check_tests.rs` (E1); through `start`: `lifecycle_tests.rs::given_a_table_that_is_missing_or_differs_*` |
| `TestStart_GivenATableThatDiffersFromApplySchema_*` (9 cases) | ported | `schema_check_tests.rs`, `schema_check/tests.rs` (E1, all nine); one case through `start` |
| `TestStart_GivenAColumnTheOperatorAdded_*` | ported | `schema_check_tests.rs`, `schema_check/tests.rs` (E1) |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_*` | ported | `lifecycle_tests.rs::given_a_refused_start_when_the_schema_is_fixed_*` (an index in place of `origin_agent`, recorded) |
| `TestStart_GivenTheListenerIsRefused_*` | ported | `lifecycle_tests.rs::given_the_listener_is_refused_when_started_*` |
| `TestStart_GivenTheListenerAttemptStalls_*` | not applicable | MAPPING E5 table: slice E8 |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_*` | ported | `listener_tests.rs::given_the_connection_is_lost_after_it_opened_*` (reconnect timing: TIDY item 6) |
| `TestNotificationListener_WhileCloseWaitsForLibPQ_*`, `_GivenTheConnectionIsLostWhileListenAwaitsItsReply_*` | not applicable | MAPPING E5 table: lib/pq's listener has no Rust form |
| `listener_dialer_test.go` (3), `listener_deadline_conn_test.go` (8), `listener_deadline_live_test.go` (6), `TestListenerDialer_GivenItIsClosed_RefusesToDial` | not applicable | MAPPING E5 table: no Rust form, or slice E8 |
| `TestListenerDialer_GivenATCPConnection_SetsTheUserTimeoutAndKeepalive` | ported | `listener/tests.rs::the_listeners_connection_has_the_user_timeout_keepalive_and_connect_deadline` |
| `TestLiveStream_Next`, `_WithFilter`, `_MissedEvents`, `_GetChannel` | ported (covered) | `live_tests/`, kit suites |
| `TestLiveStream_ContextCancellation`, `_Close`, `_ConcurrentReaders` | not applicable | M2 row: no Rust form |
| `TestLiveStream_GivenAStoreOnItsOwnTable_*` (live_stream_channel_test.go) | ported (covered) | `failure_tests.rs`, `listener_tests.rs`, `close_tests.rs` (`LISTEN "<table>"`) |
| `TestSharedReader_GivenMoreNotificationsThanLibPQBuffers_*` (live_stream_close_test.go) | ported, less lib/pq | `close_tests.rs::given_the_reader_waiting_on_a_held_sequence_when_closed_*`; MAPPING row |
| `TestLiveNext_GivenTheReaderBlockedOnALock_*` (context_error_live_test.go) | not applicable | MAPPING E5 table: context has no Rust form |
| `TestStore_CreateLiveStream` (3 cases) | not applicable / covered | MAPPING E5 table |
| `TestQueryMatch_GivenEveryKindOfRow_*` (18 cases) | ported | `read_tests/query_match_tests.rs::given_every_kind_of_row_*`, all 18 queries |
| `TestQueryMatch_GivenTheFixture_*` | ported | `query_match/tests.rs::given_the_fixture_then_it_holds_every_shape_*` |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_*` | ported | `stream_tests.rs::given_a_time_start_400_ns_after_a_row_*` |
| `TestNewWithConfig_GivenAZeroConfig_*`, `_GivenEveryFieldSet_*` | ported (the bound) | `store/tests.rs::given_no_bound_then_the_store_uses_64_mib_*`; table and owner as in the MAPPING row |
| `TestNewWithConfig_GivenANegativeBufferBound_*` | not applicable | MAPPING `config_test.go` row (`NonZeroUsize`) |
| `TestNewWithConfig_GivenTheChecksTheOtherConstructorsMake_*` | not applicable | MAPPING `config_test.go` row: the constructors of earlier slices |
