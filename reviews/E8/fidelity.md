Commit: 9fef48a1b377231c52b92be5591173ecd6704f7c
Verdict: fail

Fidelity review of slice E8, base b7616596ee0c76f12744146ea3b4d9ed1fb9699f. The Go reference is `gotoesdev/gotoes` at `d9c89c7`, in `postgresstore/`. I ran only the targeted tests: `timeout 300 cargo nextest run -p gotoes-postgres -E 'test(/unreachable_tests|reconnect_tests|not_ready_tests|hold_window_tests|endpoint::tests|health::tests::endpoint_tests|given_the_listener_is_refused|given_each_code_then/)'`. All 33 passed. I did not run the gate or the whole suite.

Paths below are relative to `crates/gotoes-postgres/src/`. `lt/` means `database_tests/live_tests/`.

## Go tests and their status

### unreachable_start_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenAStoreOnOneDatabaseThatCannotBeReached_ThenStartReturnsNilAndHealthIsDegradedByPrimaryUnreachable` | ported | `lt/unreachable_tests.rs` `given_a_database_that_cannot_be_reached_then_start_succeeds_and_health_is_degraded_by_primary_unreachable`. Start is bounded at 1.5 s, where Go allows 5 s. |
| `TestUnreachablePrimary_WhenAWriteOrAReadFromThePrimaryIsMade_ThenEachReturnsAnErrorNamingTheEndpoint` | **weakened** | `lt/unreachable_tests.rs` `given_an_unreachable_primary_when_a_write_or_a_read_is_made_then_each_is_refused_naming_the_endpoint`. Go makes four calls: `AddEvent`, `GetEventBySeq`, a `FromPrimary: true` query and a plain historical query. The Rust test has no `from_primary` historical query (`HistoricalRead::with_from_primary(true)`). That call takes its own branch in `store/traits.rs:46` (`Purpose::PrimaryRead`, refused with the endpoint's part and no prefix), and no store-level test reaches it. Finding 1. |
| `TestUnreachablePrimary_WhenALiveStreamAsksForItsNextEvent_ThenItWaits` (from the start; FromNow) | ported | `lt/unreachable_tests.rs` `given_an_unreachable_primary_when_a_live_stream_asks_for_its_next_event_then_it_waits`. Both Go cases are there, plus LatestN, which `fixOpenBound` supports. |
| `TestStart_GivenAReplicaThatCannotBeReached_ThenStartReturnsNilHealthNamesItAndHistoricalReadsUseThePrimary` | not applicable | A replica. Phase G per `MAPPING.md` section E8 ("Left to phase G: replicas …") and its last row. The Rust store has no replica endpoint, so the reason holds. |
| `TestStart_GivenAnUnreachableReplicaAndAPrimaryWithoutTheTable_ThenStartFailsNamingThePrimary` | not applicable | A replica, phase G (as above). |
| `TestStart_GivenAListenerThatCannotConnect_ThenStartReturnsNilAndLiveStreamsDeliverThroughThePoll` | ported (by slice E5's test, unnamed) | `lt/lifecycle_tests.rs` `given_the_listener_is_refused_when_started_then_start_succeeds_warns_and_streams_deliver_by_polling`. Same input (pool reachable, LISTEN refused) and same result (start succeeds, a live stream delivers an append by the poll). Its comment names `stream_listener_test.go`'s `GivenTheListenerIsRefused`, not this test, and E8 does not name this test anywhere. Finding 4. |
| `TestStart_GivenAnUnreachablePrimaryBesideAReachableReplica_ThenTheReplicaIsNotReadUntilItsIdentityCanBeChecked` | not applicable | A replica and `errReferenceDown`, phase G. |
| `TestWaitForSequence_GivenAReplicaThatCannotBeReached_ThenItWaitsOnTheEndpointsThatAreUp` | not applicable | A replica, phase G. |
| `TestWaitForSequence_GivenNoEndpointUp_ThenItReturnsAnErrorNamingTheEndpoint` | ported | Checked inside the write/read test above (`wait_for_sequence`, with Go's full prefix). |

### unreachable_starting_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenADatabaseThatIsStartingUp_ThenStartReturnsNilAndHealthIsDegradedByPrimaryUnreachable` | ported | `lt/unreachable_tests.rs` `given_a_database_that_is_starting_up_then_start_succeeds_and_health_names_it` (`Mode::StartingUp` answers 57P03). |
| `TestUnreachablePrimary_WhenItPassesThroughStartingUp_ThenTheStoreRecovers` | ported | `lt/unreachable_tests.rs` `given_an_unreachable_primary_when_it_passes_through_starting_up_then_health_names_the_latest_cause_and_the_store_recovers` (the second half). |
| `TestUnreachablePrimary_WhenALaterAttemptFailsDifferently_ThenHealthNamesTheLatestCause` | ported | The same test (the first half). It also checks that `since` stays. |

### unreachable_recovery_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestUnreachablePrimary_WhenItBecomesReachable_ThenHealthIsOKWritesSucceedAndWaitingLiveStreamsDeliver` | ported | `lt/reconnect_tests.rs` `given_an_unreachable_primary_when_it_becomes_reachable_then_health_is_ok_writes_succeed_and_waiting_streams_deliver`. Go builds its positive persisted watermark with 1,000+ events; Rust uses three events and a checkpoint at 3. Same behaviour. |
| `TestUnreachableReplica_WhenItBecomesReachable_ThenTheConditionClearsAndHistoricalReadsUseIt` | not applicable | A replica, phase G. |
| `TestStart_GivenAPrimaryThatAcceptsConnectionsButNeverReplies_ThenStartReturnsNilAfterTheCheckDeadline` | ported | `lt/unreachable_tests.rs` `given_a_primary_that_never_replies_then_start_succeeds_after_the_checks_deadline_and_no_attempt_connects_while_the_check_is_in_flight`. The deadline runs on the manual clock. The detail `no reply within 10s`, read straight after start, shows that start waited for the deadline. The attempts at 1 s and 3 s open no connection. |
| `TestUnreachablePrimary_GivenAReplicaWaitingForIt_WhenThePrimaryBecomesReachable_ThenBothClearAndTheReplicaServesHistoricalReads` | not applicable | A replica, phase G. |
| `TestUnreachableReplica_WhenItIsReachedAndFailsItsCheck_ThenTheStoreRetriesItAndRecoversOnceTheCheckPasses` | not applicable | A replica, phase G. |
| `TestUnreachablePrimary_WhenItIsReachedAndFailsItsCheck_ThenTheStoreStaysDegradedAndRecoversOnceTheCheckPasses` | ported | `lt/reconnect_tests.rs` `given_an_unreachable_primary_when_it_is_reached_and_fails_its_check_then_the_store_stays_degraded_and_recovers_once_the_check_passes`. |
| `TestStart_GivenAListenerThatCannotConnect_WhenItCanAgain_ThenTheStoreOpensItsListenConnection` | **missing** | No Rust test starts a store whose pool is reachable and whose LISTEN connection is refused at start, then lets the LISTEN connection through and checks that it opens (one listening backend). `given_a_primary_and_its_listener_refused_…` covers the retry after a *deferred* start (Go's `listenAgainAfterStartup` with `r.cancel != nil`). It does not cover the retry that `begin` arranges after a startup at `start` (`listenAgain = true`), which Go tests separately here. `MAPPING.md`'s last E8 row lists `unreachable_recovery_test.go` as ported and does not list this test as left out. Finding 2. |
| `TestUnreachablePrimary_GivenItsListenerAlsoRefused_WhenThePrimaryRecoversFirst_ThenTheStoreOpensItsListenConnectionWhenItCan` | ported | `lt/reconnect_tests.rs` `given_a_primary_and_its_listener_refused_when_the_primary_recovers_first_then_the_listen_connection_opens_when_it_can`. |
| `TestUnreachablePrimary_GivenTheReconnectsRoleCheckGetsNoReply_ThenCloseReturnsPromptly` | ported | `lt/reconnect_tests.rs` `given_the_reconnects_role_check_gets_no_reply_then_close_returns_promptly`. The bound is 1 s, where Go allows 3 s. |
| `TestUnreachablePrimary_GivenTheReconnectsRoleCheckGotNoReply_WhenThatConnectionEnds_ThenTheStoreRecovers` | ported | `lt/reconnect_tests.rs` `given_the_reconnects_role_check_got_no_reply_when_that_connection_ends_then_the_store_recovers`. |

### live_start_not_ready_test.go (each over the three `boundedSelectors`: FromNow, LatestN 1, FromLatestSchemaType)

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestLiveStartNotReady_GivenTheOnlyEndpointDownWhenTheStreamOpens_…_ThenTheStreamStartsAtTheBeginningAndMissesNothing` (3 cases) | ported | `lt/not_ready_tests.rs` `given_the_endpoint_down_when_the_stream_opens_and_another_process_appends_and_checkpoints_then_the_stream_starts_at_the_beginning`. All three starts and the full expected id list are there. |
| `TestLiveStartNotReady_GivenTheEndpointUpAndTheReaderStillStarting_ThenTheStreamStartsAtThePersistedWatermarkReadAtTheOpen` (3 cases) | ported | `lt/not_ready_tests.rs` `given_the_endpoint_up_and_the_reader_still_starting_then_the_stream_starts_at_the_persisted_watermark_read_at_the_open`. The `first` list for each start matches Go's (`e3`; `e2,e3`; `e2,e3`). |
| `TestLiveStartNotReady_GivenAReadOnlyStoreWhoseReplicaIsDown_…` (3 cases) | not applicable | `Config.ReadOnly`, phase G per the E8 section ("a declared replica (`ReadOnly`)"). |

### from_now_reader_test.go (first test only)

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestLiveOpen_GivenAStartedStoreWhoseDatabaseStopsReplying_WhenAStreamIsOpened_ThenItOpensAtOnceAndDeliversFromItsBound` (FromNow → `after`; LatestN 1 → `before, after`; FromLatestSchemaType → `before, after`) | ported | `lt/not_ready_tests.rs` `given_a_started_store_whose_database_stops_replying_when_a_stream_is_opened_then_it_opens_at_once_and_delivers_from_its_bound`. All three cases are there, with the 2 s open bound. |

### endpoint_check_wait_internal_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestAwaitCheck_GivenAFinishedCheckWhoseContextItCancelled_ThenItReturnsTheResultEveryTime` | not applicable | `MAPPING.md` E8 last row and `TIDY.md` "2026-12-09, slice E8" item 4. The reason holds. Rust's check does not cancel a context of its own after handing over its result: the deadline is a clock sleep of 10 s. The wait is `select! { biased; result, deadline }` (`store/endpoint.rs:73-77`). Go's race of a ready result against its own cancelled context has no Rust form. |
| `TestAwaitCheck_GivenNoResultWhenTheDeadlinePasses_ThenItReturnsNoReplyNamingTheEndpoint` | ported (unnamed) | Covered by the never-replying start test in `lt/unreachable_tests.rs`, which asserts the detail `primary: postgresstore: on endpoint primary: no reply within 10s`. That is Go's text, `postgresstore: on endpoint primary: no reply within 10s`. `endpoint/tests.rs` `given_each_failure_of_a_check_…` checks that `NoReply` counts as unreachable (Go's `errors.Is(err, errNoReply)`). No Rust comment names this Go test. Finding 4. |
| `TestAwaitCheck_GivenTheCallersContextEnded_ThenItReturnsThatError` | not applicable | Go's `ctx` has no Rust form: dropping the future cancels the call (`MAPPING.md:289`, `:769`). The E8 section does not list this case as left out. Finding 4. |

### endpoint_reachability_internal_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount` (15 codes) | ported (slice P2) | `error_class/tests.rs` `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos`. It reads `golden/postgres_query.json`. I checked all 15 codes there: `57P01`, `57P02`, `57P03`, `53300`, `08000`, `08006`, `08001` and `08004` give true; `08P01`, `28P01`, `28000`, `3D000`, `42P01`, `42501` and `53200` give false, as Go's table says. The E8 section's last row does not mention this file. |

### primary_down_error_internal_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestPrimaryDownError_GivenAPrimaryThatCannotBeReached_ThenItSaysSo` | ported | `endpoint/tests.rs` `given_a_primary_that_cannot_be_reached_then_its_refusal_says_so`. The full text is compared. The cause is the port's `StartError` rather than a bare string, and the sentinel's text is Rust's (`MAPPING.md` E8 first row). The kind is checked in `given_each_purpose_…`. |
| `TestPrimaryDownError_GivenAPrimaryThatAnsweredAndFailedACheck_ThenItSaysSo` | ported | `endpoint/tests.rs` `given_a_primary_that_answered_and_failed_a_check_then_its_refusal_says_so`. |
| `TestMarkDown_GivenAnEndpointThatFailedACheck_WhenItThenCannotBeReached_ThenItIsUnreachableAgain` | ported | `endpoint/tests.rs` `given_an_endpoint_that_failed_a_check_when_it_then_cannot_be_reached_then_it_is_unreachable_again_since_the_first`. |

### append_catalogue_cancel_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestAddEvent_GivenAFreshStoreWhoseIdentitySequenceReadIsInFlight_…` subtest `cancel` | ported, with the error assertions not applicable | `lt/hold_window_tests.rs` `given_a_fresh_store_whose_identity_sequence_read_is_in_flight_when_the_append_is_dropped_then_the_next_append_succeeds`. Go's `ErrorIs(ctx error)` and the text `read identity sequence of …` have no Rust form: a dropped future returns no error (`MAPPING.md:769`). The next append succeeding is checked. |
| the same, subtest `deadline` | not applicable | In Rust a deadline is `tokio::time::timeout`, which drops the future as the `cancel` case does (`MAPPING.md:769`). Nothing further to check. |

### append_hold_window_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestHoldWindow_GivenAnOpenTransactionHoldingASequenceAndAClientThatHangs_ThenTheReaderWaits` | ported | `lt/hold_window_tests.rs` `given_an_open_transaction_holding_a_sequence_and_a_client_that_hangs_then_the_reader_waits`. A 100 ms `lock_timeout` (55P03) stands in for Go's 1 s probe. It tells the same two outcomes apart. |
| `TestHoldWindow_GivenTheStatementAppendAndAClientThatNeverHearsTheReply_ThenTheRowIsCommittedAndNoReaderWaits` | ported | `lt/hold_window_tests.rs` `given_the_statement_append_and_a_client_that_never_hears_the_reply_then_the_row_is_committed_and_no_reader_waits`. It finds the row by id `hung-client`, which shows that the committed row is the event; the fill takes under 200 ms; no backend is idle in a transaction; the append is still pending. |

### stream_listener_test.go (`GivenTheListenerAttemptStalls` only)

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestStart_GivenTheListenerAttemptStalls_WhenTheContextIsCancelled_ThenStartReturnsAtOnceAndTheStoreIsNotStarted` | ported | `lt/reconnect_tests.rs` `given_the_listener_attempt_stalls_when_the_start_is_dropped_then_the_store_is_not_started`. The cancel is a dropped future (`MAPPING.md:769`), so Go's `ErrorIs(context.Canceled)` has no form. A later live stream gets `StoreNotStarted`. |

### listener_deadline_live_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_…` | not applicable (recorded; see finding 3) | `MAPPING.md:941`, the E8 section's last row, `TIDY.md` "2026-12-09, slice E8" item 4. |
| `TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_…` | not applicable (recorded; see finding 3) | as above |
| `TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_…` | not applicable (recorded; see finding 3) | as above. lib/pq's goroutine count also has no Rust form. |
| `TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain` | not applicable (recorded; see finding 3) | as above |
| `TestSharedReader_GivenAStalledHandshake_WhenStartsContextEnds_…` | covered in part | Start ending when its caller gives up is the stalled-listener port above. The goroutine ending at the deadline is lib/pq's, with no Rust form. |
| `TestSharedReader_GivenAnIdleListenerPastTheDeadline_ThenItIsNotTornDownAndStillWakesOnAnAppend` | not applicable (recorded; see finding 3) | as above |

### Fixtures

`freezing_proxy_test.go` and the starting-up server are ported as `database_tests/proxy_tests.rs`: refuse, freeze, freeze after a request, forward again, drop, count, and answer 57P03. That is test code only. `pausing_proxy_test.go` has no test functions, and no E8 test uses a pausing mode.

## Findings

1. **Weakened: the `FromPrimary` call of `TestUnreachablePrimary_WhenAWriteOrAReadFromThePrimaryIsMade_…` is dropped.** The Rust test says it ports that Go test, but it makes no `Delivery::Historical(HistoricalRead::default().with_from_primary(true))` query. That query takes the `Purpose::PrimaryRead` branch of `store/traits.rs:46-50`. `MAPPING.md:1017` specifies its text: the endpoint's part alone, with no `no endpoint is up to serve the query:` prefix. No store-level test reaches that branch. If it were swapped with `Purpose::Query`, every test would still pass. Fix: add the query to the test and assert `assert_refused(…, "", table)`.

2. **Missing: `TestStart_GivenAListenerThatCannotConnect_WhenItCanAgain_ThenTheStoreOpensItsListenConnection`.** No Rust test shows that a LISTEN connection refused at `start`, with the pool up, is opened at a later attempt. Slice E5's refused-listener test stops at the poll delivering. E8's two-proxy test covers only the retry after a deferred start. It can be written within budget on the manual clock: refuse the LISTEN proxy, `start`, assert `listening_backends == 0`, advance the 1 s back-off while still refused, forward again, advance the 2 s back-off, then wait for `listening(&table, 1)`.

3. **`listener_deadline_live_test.go`: the recorded reason is true but understated, and the behaviour is left untested.** The reason is that the waits pass nextest's 10 s per test (`slow-timeout` 5 s × 2) and Rust's listener timers are Tokio's, not the store's clock (`listener.rs:34`, `:47`). Both facts are correct. But `TIDY.md` item 4 attributes every case to the "10 s request deadline". Three of the six (`InReconnectBackOff`, `AFailedReconnectAttempt`, `NoReplyToTheReListenAfterAReconnect`) wait on the 10 s minimum reconnect interval (`MIN_RECONNECT`, `listener.rs:47`, `:245`). The item should say so. This is a test-budget reason, not "a Go construct with no Rust form". As a result, `REQUEST_DEADLINE` on LISTEN, `MIN_RECONNECT` and the idle-past-deadline behaviour have no Rust test at all. Neither of the two strings appears in any test. It is recorded as a lead item, so I have not counted it as missing. The lead should accept it explicitly, or move the listener's timers onto the store's clock as E8 did for the check deadline.

4. **Naming and record gaps (not counted against the verdict).**
   - `TestStart_GivenAListenerThatCannotConnect_ThenStartReturnsNil…` and `TestAwaitCheck_GivenNoResultWhenTheDeadlinePasses_…` are checked by Rust tests that do not name them. `CLAUDE.md` says "a ported test names the Go test it came from".
   - The E8 section's last row (`MAPPING.md:1023`) does not list `TestAwaitCheck_GivenTheCallersContextEnded_ThenItReturnsThatError` as left out. Its reason is the general `ctx` row.
   - The same row omits `endpoint_reachability_internal_test.go`, which slice P2's golden test ports.

## Rust tests with no Go test behind them

Each is supported by Go source:

- `endpoint/tests.rs`: `given_each_purpose_…`, `given_an_endpoint_down_when_it_is_marked_up_…` and `given_a_check_in_flight_…` (`claimCheck` and `releaseCheck`).
- `health/tests/endpoint_tests.rs`: checked against `recordDown`, `recordReachable` and `describeCause` in `health_inputs.go:226-266` and `health_details.go:48`.
- `lt/unreachable_tests.rs`: the `EraseAggregateEvents` refusal (`refuseWriteIfReadOnly`) and the LatestN live wait (`fixOpenBound`).
- The never-replying test's doubling waits (`readerRetryDelay`).
- `lt/not_ready_tests.rs` `given_the_readers_deferred_start_waiting_for_its_listen_connection_…`: Go's `startup` closes `ready` only after `listen` (`shared_reader.go:146-156`).
- The `close` ending the deferred start's LISTEN connection, in the recovery test.

None asserts behaviour that Go lacks.
