Commit: 76ebd5342b10106884e9dd716812c2ddd8714c5a
Verdict: fail

# Fidelity review, slice E5

Reviewed: `git diff origin/main...76ebd53` (crate `crates/gotoes-postgres`), against Go `gotoesdev/gotoes` at `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9`, package `postgresstore`, and `internal/testutil` for the contract cases. Mapping checked against `MAPPING.md`, section "The live half: connections, start, the shared reader and live streams (slice E5)", and `TIDY.md`, "2026-12-06, slice E5".

Test run: `CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-postgres` at 76ebd53: 724 tests, 724 passed, 0 skipped (9.5 s).

## Findings

The verdict is fail because of findings 1 to 6 (one Go test with no Rust test, and Go assertions that no Rust test makes). Findings 7 to 12 are smaller weakenings. Findings 13 to 16 are about records and comments.

1. **Missing: `TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel`** (`filter_contract_test.go`). `MAPPING.md` (the `matchesQuery` row in the E3 section, line 494 at 76ebd53) says it is "ported with ... live streams (slice E5)". No Rust test runs the filter contract cases (`golden/filter_contract.json`) on a live PostgreSQL stream with a sentinel. `read_tests/filter_contract_tests.rs` has only the historical case. The E5 Go-tests table does not list the test, and gives no reason for leaving it out.

2. **Missing (the store half): `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds`** (`start_schema_check_test.go`). The E1 row (`MAPPING.md` line 612) left "the store's state after a refused start" to "come with the store", which is this slice. Go checks two things after a refused `Start`: a live read gives `ErrStoreNotStarted`, and once the schema is fixed a second `Start` on the same store succeeds. No Rust test makes a store whose `start` failed and then starts it again successfully. `lifecycle_tests.rs::given_a_table_that_is_missing_or_differs_when_started_then_start_refuses_it_naming_the_table` and `given_a_malformed_checkpoint_when_started_then_start_fails_naming_the_step` check only that `buffer_stats()` is `None`. They do not check that a live read gives `Error::StoreNotStarted`, and they do not start the store again.

3. **Weakened: `TestBufferBound_GivenAnAppendHeldAtTheTip_*`** (`buffer_bound_test.go`). Go has two parts:
   - (a) While a sequence is held, with twice the bound committed above it, `BufferStats().NewestSeq < held` and `Bytes <= bound`.
   - (b) After the commit, the buffer evicts past the held row.

   `event_buffer.rs` covers (b) at unit level. The mapping covers (a) with `ordering_tests.rs`, but those tests show only that a stream delivers nothing above the held sequence. No test reads `buffer_stats()` while a sequence is held, so the content rule ("nothing above the held sequence is buffered") is not asserted for the store.

4. **Weakened: `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_*`** (`buffer_queued_count_test.go`). The mapping says "with `ordering_tests.rs`". Go checks that an event delivered while a row is committed above a held sequence has `Online == true` and `QueuedCount == 0`, and that the row is then delivered once the hold ends, with no further append. The ordering tests deliver "first" before the hold begins. No test asserts `state.queued` or `state.online` for an event below a held sequence. The last part is covered by the rollback case (`later` is delivered after `rollback` with no new append). The count and online assertions are missing.

5. **Weakened: `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter`**. In Go the stream opens on an empty buffer. Three times the bound is then appended, and eviction moves the floor past the stream's cursor. For each event Go asserts `Seq` and `Online == (seq >= oldest)`. The Rust test named for it, `stream_tests.rs::given_a_row_below_the_buffer_when_streamed_from_the_beginning_then_it_is_read_offline_and_the_rest_online`, is the prefill case instead: 5 rows of 1 MiB, the stream opened after `start` with the floor already at 2. The path where eviction overtakes an open stream is exercised by `given_more_than_the_bound_appended_*`, but that test does not check the sequence or `online` of any event it reads.

6. **Weakened: `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_*`**. Go asserts three things:
   - exactly one checkpoint, with `require.Never(count > 1)` over 300 ms;
   - `Watermark >= last`;
   - `Entries == 1000`, because the checkpoint and the marker are not buffered.

   `lifecycle_tests.rs::given_a_thousand_rows_and_no_checkpoint_when_started_then_the_running_reader_records_one` checks `count == 1` once, straight after the first checkpoint appears. It has no window to show that a second checkpoint does not follow, and it does not check that the checkpoint row is kept out of the buffer. `reader_step_tests.rs` checks only that the gap marker is not taken, and only at step level.

7. **Weakened (minor): `TestQueuedCount_GivenFiveEventsCommittedTogether_*`**. Go waits until the buffer holds all five (`Entries == 5`) and asserts each event's `Seq` as well as `4 - i`. `stream_tests.rs::given_five_events_committed_together_*` asserts only the list of queued counts `[4,3,2,1,0]`. It checks neither the sequences nor the entry count.

8. **Weakened (minor): `TestQueuedCount_GivenAFilteredStream_*`**. Go uses three non-matching rows and expects `QueuedCount == 3` with `Entries == 4`. Rust uses two and expects 2, without the entry count. The behaviour is the same, but the input differs and there is one assertion fewer.

9. **Weakened (minor): `TestSharedReader_GivenTheListenerConnectionIsTerminated_*`**. Go's `terminateListenerBackend` requires that exactly one backend is terminated ("the store holds one listener connection on the channel however many streams are open"). `failure_tests.rs::terminate_listener` uses `bool_or`, so it accepts one or more. This also weakens the substitute `TIDY.md` item 7 offers for `buffer_cost_test.go`'s connection count.

10. **Weakened (minor): `TestSharedReader_GivenItsTableIsDropped_*`**. Go's `requireReaderFailure` checks SQLSTATE 42P01 and also the text `the shared reader on <table> stopped at sequence 0`. `failure_tests.rs` checks 42P01 and that the three errors have the same text, but not that text itself.

11. **Weakened (minor): `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_*`**. Go requires `watermark checkpoint "<id>"`, `does not decode` and `stopped at sequence`. `reader_tests.rs` checks the prefix (including `stopped at sequence`) and the id, but not `does not decode`.

12. **Weakened (minor): the live ordering cases** (`ordering_tests.rs`, from `stream_ordering_live_cases.go`).
   - Go's `requireNext` checks the id and the sequence of each event. The Rust cases check only ids, apart from the held event in the first case.
   - The `FromNow` case leaves out Go's `GetEventBySeq(held)` succeeding after the commit.

13. **Not recorded: `config_test.go`** (4 tests) is missing from the E5 Go-tests table.
   - `GivenANegativeBufferBound` has no Rust form; the `Config.BufferBytes` row gives the reason (`NonZeroUsize`).
   - `GivenTheChecksTheOtherConstructorsMake` belongs to the constructors of earlier slices.
   - `GivenAZeroConfig`: `tests/live_api.rs` asserts only `DEFAULT_BUFFER_BYTES == 64 MiB`. No test shows that a store built without `with_buffer_bytes` uses that bound.

   The table should list the file with a status for each test.

14. **Partly recorded: `live_stream_close_test.go`**. The recorded reason ("lib/pq's buffered notifications have no counterpart") covers lib/pq's goroutines. It does not cover the behaviour underneath: `Close` returns while the running reader is blocked in a fill on a held sequence. That behaviour has a Rust form, and no test checks it. `reader_tests.rs::given_a_close_during_the_start_*` covers the same thing during `start`, not for a running reader.

15. **Comment does not match the test: `reader_tests.rs::given_a_read_only_connection_and_a_hole_when_started_then_start_succeeds_and_the_reader_backs_off`** is labelled `// Go: TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_...`. The Go test's assertion is that the stream delivers once the held append commits. The Rust test uses a rolled-back hole, asserts the 1 s back-off (no connection taken in 700 ms), and never checks delivery. The mapping defers that Go file to E6, so this is not counted as a missing port. But the `Go:` comment claims a port that the test does not make. The same applies to `given_a_role_without_insert_*` (`shared_reader_checkpoint_test.go`, also E6): it asserts the back-off by counting connections, not Go's accumulated failures.

16. **Stale references and recorded differences.**
   - `reader_step_tests.rs` says twice that the reader's half "is in `start_tests.rs`"; it is in `live_tests/lifecycle_tests.rs`.
   - `listener/tests.rs::the_listeners_own_failures_say_what_happened` asserts `no reply within 20s`, while its comment quotes Go's `no reply within 10s`. The 20 s attempt deadline is recorded (`MAPPING.md` listener row; `TIDY.md` E5 item 3), so this is a recorded difference and not unsupported behaviour.

No other Rust test was found asserting behaviour that no Go test or Go source supports. The tests marked "No Go test" rest on Go source (`retryListen`/`readerRetryDelay`, lib/pq's 10 s to 1 min doubling, `liveState`, `publish`/`cover`), on recorded Rust idiom (closing by drop, `NoRuntime`, `None` stats), or on recorded decisions.

## Go tests and their status

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestStartPositionContract` (start_position_test.go) | ported | `kit_tests.rs::given_the_start_position_contract_then_the_store_keeps_it` |
| `TestTimeErasureContract` | ported | `kit_tests.rs::given_the_time_erasure_contract_then_the_store_keeps_it` |
| `TestFromLatestSchemaTypeContract` | ported | `kit_tests.rs::given_the_latest_schema_type_contract_then_the_store_keeps_it` |
| `TestReservedKeyContract` | ported | `kit_tests.rs::given_the_reserved_key_contract_then_the_store_keeps_it` |
| `TestSeqRefEncodingContract` | ported | `kit_tests.rs::given_the_seq_ref_encoding_contract_then_the_store_keeps_it` |
| `TestSnapshotAppendContract` | ported | `kit_tests.rs::given_the_snapshot_append_contract_then_the_store_keeps_it` |
| `TestStoreLifecycleContract` | ported | `kit_tests.rs::given_the_store_lifecycle_contract_then_the_store_keeps_it` |
| `TestStreamOrderingContract`, cases with no held append | ported | `kit_tests.rs::given_the_stream_ordering_contract_then_the_store_keeps_it` |
| `TestBehindConsumerContract` | ported | `kit_tests.rs::given_the_behind_consumer_contract_then_the_store_keeps_it` |
| `TestStreamLifecycleContract` | not applicable | M2 row (MAPPING line 259): `Close` then read, context, concurrent `Next` have no Rust form |
| `TestFilterContract_GivenAPostgresStore_WhenStreamed_*` | **missing** | finding 1 |
| live ordering: held append commits, x2 notification modes | ported (minor weakening) | `ordering_tests.rs::given_an_append_in_flight_below_a_committed_event_*`; one run, `DisableNotifications` has no Rust form (recorded); finding 12 |
| live ordering: held append rolls back, x2 modes | ported (minor weakening) | `ordering_tests.rs::given_an_append_in_flight_that_rolls_back_*`; finding 12 |
| live ordering: FromNow, earlier commits after later | ported (minor weakening) | `ordering_tests.rs::given_a_stream_from_now_*`; finding 12 |
| live ordering: gap filler took the writer's sequence | not applicable here | recorded as E3's (`read_tests`) |
| `runLatestNOrderingCases`, filtered many-events case | ported | kit (`assert_stream_ordering`) |
| filtered: non-matching held below a matching event | ported | `ordering_tests.rs::given_a_non_matching_append_in_flight_below_a_matching_event_*` |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_*` | ported | `start_rule_tests.rs::given_a_held_sequence_below_the_latest_row_when_a_latest_n_stream_opens_*` |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_*` | ported | `start_rule_tests.rs::given_a_held_sequence_below_the_latest_row_of_a_type_*` |
| `TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_*` | ported | `start_rule_tests.rs::given_a_type_whose_only_event_is_above_the_watermark_*` |
| `live_start_not_ready_test.go` (3, with subtests) | not applicable | MAPPING E5 table: slice E8 |
| `unreachable_*_test.go`, `from_now_reader_test.go` first test | not applicable | MAPPING E5 table: slice E8 |
| `TestFromNow_GivenAHeldSequenceAboveTheCursor_*` | ported (covered) | `ordering_tests.rs` FromNow case, `start_rule_tests.rs` |
| `from_now_retry_test.go` | not applicable | MAPPING E5 table: slice E6 |
| `TestAddEventBatch_GivenALiveStream_*` (notification_channel_test.go) | ported | `stream_tests.rs::given_a_live_stream_when_ten_events_are_appended_in_one_batch_*` |
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_*` | ported | `reader_step_tests.rs::given_fifteen_hundred_rows_when_proven_and_prefilled_*` |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_*` | ported | `reader_step_tests.rs::given_five_rows_of_one_megabyte_*`; `stream_tests.rs::given_a_row_below_the_buffer_*` |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_*` | not applicable | MAPPING E5 table: covered by the five-row stream, not ported for the 30 s limit |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_*` | **weakened** | `reader_step_tests.rs::given_a_rolled_back_hole_*`, `lifecycle_tests.rs::given_a_thousand_rows_and_no_checkpoint_*`; finding 6 |
| `TestBufferBound_GivenMoreThanTheBoundAppended_*` | ported | `stream_tests.rs::given_more_than_the_bound_appended_*`; `event_buffer.rs` |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_*` | **weakened** | `event_buffer.rs::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_*` (buffer half only); finding 3 |
| `TestBufferBound_GivenOneRowLargerThanTheBound_*` | ported | `event_buffer.rs::given_one_row_larger_than_the_bound_*` (slice P7) |
| `TestBufferBound_GivenAStreamBelowTheBuffer_*` | **weakened** | `stream_tests.rs::given_a_row_below_the_buffer_*`; finding 5 |
| `TestBufferBound_GivenTwoHundredMegabytesAppended_*` (sweep) | ported at unit level | `event_buffer.rs::given_two_hundred_mebibytes_added_*` (store-level run not ported, recorded) |
| `buffer_cost_test.go` (3) | not applicable | TIDY.md E5 item 7 (but see finding 9) |
| `TestQueuedCount_GivenFiveEventsCommittedTogether_*` | weakened (minor) | `stream_tests.rs::given_five_events_committed_together_*`; finding 7 |
| `TestQueuedCount_GivenAFilteredStream_*` | weakened (minor) | `stream_tests.rs::given_a_filtered_stream_*`; finding 8 |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_*` | **weakened** | finding 4 |
| `TestBufferStats_GivenAStartedStoreWithAppends_*` | ported | `lifecycle_tests.rs::given_a_started_store_with_appends_*` |
| `TestBufferStats_GivenAnUnstartedStore_*` | ported | `lifecycle_tests.rs::given_an_unstarted_store_*` (`None`, recorded idiom); `event_buffer.rs::given_no_entries_*` |
| `buffer_erase_test.go` (2) | not applicable | MAPPING E5 table: slice E7 |
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_*` | ported (minor weakening) | `failure_tests.rs::given_the_listener_connection_is_terminated_*`; finding 9 |
| `TestSharedReader_GivenItsTableIsDropped_*` | ported (minor weakening) | `failure_tests.rs::given_its_table_is_dropped_*`; finding 10 |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_*` | ported (minor weakening) | `reader_tests.rs::given_a_checkpoint_that_does_not_decode_*`; finding 11 (the mapping lists it under E6, but it is ported here) |
| `shared_reader_failure_test.go`, other three | not applicable | MAPPING E5 table: slice E6 |
| `shared_reader_callback_test.go`, `_retry_test.go`, `_checkpoint_test.go` | not applicable | MAPPING E5 table: slice E6 (see finding 15 on two `Go:` labels) |
| `shared_reader_start_test.go` other than malformed checkpoint | not applicable | MAPPING E5 table: slice E6 |
| `TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt` | ported | `lifecycle_tests.rs::given_a_malformed_checkpoint_when_started_*` |
| `TestStart_GivenNoTable_*` | ported | `schema_check_tests.rs` (E1); through `start`: `lifecycle_tests.rs::given_a_table_that_is_missing_or_differs_*` |
| `TestStart_GivenATableThatDiffersFromApplySchema_*` (9 cases) | ported | `schema_check_tests.rs` and `schema_check/tests.rs` (E1, all nine); through `start`, one case in `lifecycle_tests.rs` |
| `TestStart_GivenAColumnTheOperatorAdded_*` | ported | `schema_check_tests.rs`, `schema_check/tests.rs` (E1) |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_*` | **missing (store half)** | finding 2 |
| `TestStart_GivenTheListenerIsRefused_*` | ported | `lifecycle_tests.rs::given_the_listener_is_refused_when_started_*` |
| `TestStart_GivenTheListenerAttemptStalls_*` | not applicable | MAPPING E5 table: slice E8 (stalling proxy) |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_*` | ported | `listener_tests.rs::given_the_connection_is_lost_after_it_opened_*` (reconnect timing: TIDY item 6) |
| `TestNotificationListener_WhileCloseWaitsForLibPQ_*`, `_GivenTheConnectionIsLostWhileListenAwaitsItsReply_*` | not applicable | MAPPING E5 table: lib/pq's listener has no Rust form |
| `listener_dialer_test.go` (3), `listener_deadline_conn_test.go` (8) | not applicable | MAPPING E5 table: no Rust form |
| `listener_deadline_live_test.go` (6) | not applicable | MAPPING E5 table: no Rust form or slice E8 |
| `TestListenerDialer_GivenATCPConnection_SetsTheUserTimeoutAndKeepalive` | ported | `listener/tests.rs::the_listeners_connection_has_the_user_timeout_keepalive_and_connect_deadline` (config values, not socket options) |
| `TestListenerDialer_GivenItIsClosed_RefusesToDial` | not applicable | MAPPING E5 table: no Rust form |
| `TestLiveStream_Next`, `_WithFilter`, `_MissedEvents`, `_GetChannel` | ported (covered) | `live_tests/`, kit suites |
| `TestLiveStream_ContextCancellation`, `_Close`, `_ConcurrentReaders` | not applicable | M2 row: no Rust form |
| `TestLiveStream_GivenAStoreOnItsOwnTable_*` (live_stream_channel_test.go) | ported (covered) | `failure_tests.rs`, `listener_tests.rs` (`LISTEN "<table>"`) |
| `TestSharedReader_GivenMoreNotificationsThanLibPQBuffers_*` (live_stream_close_test.go) | partly recorded | finding 14 |
| `TestLiveNext_GivenTheReaderBlockedOnALock_*` (context_error_live_test.go) | not applicable | MAPPING E5 table: context has no Rust form |
| `TestStore_CreateLiveStream` (3 cases) | not applicable / covered | MAPPING E5 table |
| `TestQueryMatch_GivenEveryKindOfRow_*` (18 cases) | ported | `read_tests/query_match_tests.rs::given_every_kind_of_row_*`, all 18 queries, same fixture |
| `TestQueryMatch_GivenTheFixture_*` | ported | `query_match/tests.rs::given_the_fixture_then_it_holds_every_shape_*` |
| `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_*` | ported | `stream_tests.rs::given_a_time_start_400_ns_after_a_row_*` |
| `TestNewWithConfig_GivenAZeroConfig_*` | weakened / not recorded | finding 13 |
| `TestNewWithConfig_GivenEveryFieldSet_*` | ported (bound part) | `stream_tests.rs::given_more_than_the_bound_appended_*` uses `with_buffer_bytes`; not recorded (finding 13) |
| `TestNewWithConfig_GivenANegativeBufferBound_*` | not applicable | `Config.BufferBytes` row (`NonZeroUsize`); not listed in the Go-tests table (finding 13) |
| `TestNewWithConfig_GivenTheChecksTheOtherConstructorsMake_*` | not applicable here | earlier slices' constructors; not listed (finding 13) |
