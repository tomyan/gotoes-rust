Commit: ea76ec1476eb07844c8cb1f23cb8b963f9a82088
Verdict: fail

# Fidelity review, slice E5, round 2

Reviewed: `git diff origin/main...ea76ec1` (crate `crates/gotoes-postgres`), and the answers to round 1 in `git diff 76ebd53 ea76ec1`. The Go reference is `gotoesdev/gotoes` at `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9`, package `postgresstore`, and `internal/testutil` / `internal/filtercontract` for the contract cases. The mapping was checked against `MAPPING.md`, section "The live half: connections, start, the shared reader and live streams (slice E5)", and against `TIDY.md`, "2026-12-06, slice E5".

Test run: `CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-postgres` at ea76ec1 gave 744 tests, 744 passed, 0 skipped (13.9 s).

## Round-1 findings

Fifteen of the sixteen are answered; finding 5 is only partly answered (finding 1 below).

| Round 1 | Answer at ea76ec1 | Status |
|---|---|---|
| 1 streamed filter contract missing | `read_tests/filter_contract_tests.rs::given_the_contracts_fixtures_when_each_case_is_streamed_*`. Every case of `golden/filter_contract.json` runs on its own table. The sentinel matches Go's `filtercontract.Sentinel` field for field, and the ids before the sentinel are compared with `want_ids`. MAPPING row added. | closed |
| 2 failed start, then fixed schema | `lifecycle_tests.rs::given_a_refused_start_when_the_schema_is_fixed_*`. Start is refused, a live read gives `Error::StoreNotStarted`, `apply_schema` runs, and start then succeeds. The test drops an index where Go drops `origin_agent`; this is recorded in the MAPPING row (`migrateOrigin`). | closed |
| 3 buffer content while a sequence is held | `ordering_tests.rs`, first case: the newest buffered sequence is below the held one. The eviction past the held row stays in P7's `event_buffer` test. | closed |
| 4 queued and online below a held sequence | `ordering_tests.rs::given_a_row_committed_above_a_held_sequence_*`: `(seq, online, queued) == (first, true, 0)`, then the row follows after the rollback with no new append. | closed |
| 5 eviction overtaking an open stream | `stream_tests.rs::given_more_than_the_bound_appended_*` now asserts every sequence in order and a single switch from offline to online, but less than Go's check of every event. | **partly; finding 1** |
| 6 checkpoint after a rolled-back hole | Six reads 50 ms apart (Go's `require.Never`, 300 ms), `watermark >= 1001`, `entries == 1000`. | closed |
| 7, 8 queued counts | The tests wait for the reader, assert the entry count, and assert `(seq, queued)` for each event. The filtered case uses three non-matching rows and expects `queued == 3`. | closed |
| 9 exactly one LISTEN backend | `COUNT(*) FILTER (WHERE pg_terminate_backend(pid)) == 1`. | closed |
| 10 dropped table text | The prefix `... stopped at sequence 0: ` is checked. | closed |
| 11 checkpoint does not decode | `does not decode` is checked. | closed |
| 12 ordering cases | Id and sequence are checked for every event. The `FromNow` case checks `event_by_seq(held)`. | closed |
| 13 `config_test.go` | Row added. `store/tests.rs::given_no_bound_then_the_store_uses_64_mib_*` checks the default bound on a store and the effect of `with_buffer_bytes`. | closed |
| 14 close while the reader waits on a held sequence | `close_tests.rs::given_the_reader_waiting_on_a_held_sequence_when_closed_*`: `close` returns, no pool connection is still out, and the waiting stream yields `StreamClosed`. MAPPING row added. | closed |
| 15 `Go:` labels on reader tests | Both now say "No Go test" and name the Go test as set-up only. | closed |
| 16 stale references | Fixed. The 20 s note points to MAPPING and TIDY item 3. | closed |

## Findings

1. **Weakened (looser comparison): `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter`.**
   - **Go:** before reading, Go waits until the buffer holds the last append (`appendBound` calls `requireBuffered`) and records `oldest`. For every event it then asserts `Online == (seq >= oldest)`.
   - **Rust:** `stream_tests.rs::given_more_than_the_bound_appended_*` reads while the reader may still be taking rows. It asserts that:
     - event 1 is offline;
     - once one event is online, every later one is online;
     - the first online sequence is `<= oldest`.
   - **What is lost:** every row read from the table at a sequence below `oldest` (2 up to `oldest - 1`) may be reported online without the test failing. Only sequence 1 is checked offline.
   - **Other tests:** the prefill case (`given_a_row_below_the_buffer_*`) asserts the exact rule, but only for a floor fixed before the stream opened, not for eviction after the open.
   - **To close it:** follow Go's input. Wait until the reader holds sequence 48 (`reader_at(48)` or `buffer_stats().held` ending at 48) before the first read. Take `oldest` from `buffer_stats().held` and assert `online == (seq >= oldest)` for each of the 48 events.

2. **Behaviour that no Go test or Go source supports:**
   - **Test:** `reader_tests.rs::given_a_started_store_when_it_is_dropped_then_its_streams_end`.
   - **What it asserts:** dropping the last handle on a started store closes its live half (`CloseOnDrop`), and its streams yield `StreamClosed`.
   - **Go:** has no such behaviour. A Go store that is never closed keeps its reader.
   - **Records:** `TIDY.md`, "2026-12-06, slice E5", item 12 records this as an open founder item ("No approved row says it"). No MAPPING row approves it.
   - **Effect on the verdict:** none, since it is recorded and goes to the founder. It should not merge as approved behaviour until the founder decides.

3. **Comment cites a Go function that does not exist:** `settings_tests.rs::given_a_clock_past_an_events_erasure_time_then_a_live_stream_does_not_deliver_it` says "`query_match.go`, `liveNow`".
   - Go has no `liveNow`. `live_stream.go:82` calls `s.matches(time.Now())`.
   - The behaviour itself is supported: MAPPING row 734 says the store's `Clock` stands for Go's `time.Now()`.
   - Only the comment needs correcting.

4. **Checked, no finding.** The Go source supports every other test added in round 2:
   - `recovery_tests.rs`: `readerProblem.record`, where `progressed` resets the back-off, and `readerRetryDelay` from 1 s doubling;
   - `store/run/tests.rs`;
   - `store/read/tests.rs` and `seam_tests.rs`: `WaitForSequence`'s 10 ms ticker and `time.Now().After(deadline)`, decision 61;
   - `reader_step_tests.rs`: `watermarkPageSize = 10000`, `bytes >= prefillBytes` (4 MiB), and `takeRows` passing the checkpoint row;
   - the `failed to listen on channel %q` text (`shared_reader.go:316`);
   - the two other `close_tests.rs` cases (the gate on a table read, and the listener closed by `Close`);
   - `settings_tests.rs`: the pool settings and founder decision 57's TLS choice, both recorded rows.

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
| `TestBufferBound_GivenAStreamBelowTheBuffer_*` | **weakened** | `stream_tests.rs::given_more_than_the_bound_appended_*`; finding 1 |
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
| `shared_reader_failure_test.go`, the other three | not applicable | MAPPING E5 table: slice E6 |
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
