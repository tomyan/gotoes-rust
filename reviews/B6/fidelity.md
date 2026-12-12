Commit: 276263d0a294be36a0c65c3728319b793e3e4cd6
Verdict: pass

# Slice B6: test fidelity review, round 2

I reviewed `git diff e360a92 276263d` against the round 1 list below.
The tree was already at `276263d`; I did not check anything out.

What I ran: `cargo nextest run` with a timeout on the server,
memorystore, client and postgres tests matching `reported_start`,
`close_reason`, `unstarted`, `live_start`, `snapshot`, `served_start`, the
served start-position contract, `start_rule` and `not_ready`. 83 run, 83
pass.

## Round 1 finding

**F1 (weakened: the close reason of `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError`): answered.**
Commit 891ea8d adds
`crates/gotoes-server/src/routes/stream/close_reason_tests.rs::given_an_unstarted_store_then_the_connection_closes_as_stream_error`.
It names the Go test, reads an unstarted `MemoryStore`'s stream to its end
with an observer, and asserts exactly `[CloseReason::StreamError]`. This
reaches the `Err` branch of `Frames::started`, which no test reached in
round 1. Together with the two existing ports (the `gotoes.error`, the end
of the body, no reconnect), this port now checks everything the Go test
checks. Status: **ported**.

## Go tests and their status

Unchanged from round 1 apart from F1. Every Go test listed there is ported,
or not applicable with its `MAPPING.md` row (lines 273, 941, 1037). None is
missing or weakened. No Rust test that ports a Go test was removed or
loosened between `e360a92` and `276263d`.

## Rust tests added or changed in round 2

Each one strengthens a test or adds a new one. None loosens an assertion.
- `close_reason_tests::given_an_unstarted_store_then_the_connection_closes_as_stream_error`:
  ports the Go test's close reason (F1).
- `gotoes-memorystore/src/live/reported_start_tests.rs::given_a_gap_left_by_an_erasure_then_a_stream_of_the_latest_n_reports_the_stored_event_before_them`:
  new. It follows Go source. `cursorBeforeLatestN` returns
  `s.events[first-1].Metadata.Seq` (`memorystore/store.go:254`), and
  erasure removes the event from `s.events` (`erase_aggregate.go:43`). So
  for events 1 and 3 left after an erasure, `LatestN(1)` gives 1, which is
  what the test asserts.
- `gotoes-postgres/.../reported_start_tests.rs::given_a_stream_that_has_delivered_then_it_still_reports_its_start`:
  new. `LatestN(2)` of four gives 2, matching `startBeforeLatestN`'s
  `first - 1`. Repeating the same answer is the MAPPING row's rule.
- `gotoes-postgres/.../reported_start_tests.rs::given_a_store_not_started_or_closed_...`:
  widened from one stream to `LatestN`, `Now` and `AfterSeq`, asked before
  the close, plus one stream never asked. Each must give `StreamClosed`.
  This is stricter than before.
- `gotoes-server/src/routes/stream/reported_start_tests.rs` (new, 2
  tests). Heartbeats come before a start that is not yet reported. A start
  of `MAX_SEQUENCE` is sent, and `MAX_SEQUENCE + 1` is sent as
  `gotoes.error` `internal`. These follow the slice B6 start frame row of
  `MAPPING.md`. Go writes no start frame, but Go's handler does flush the
  200 and send heartbeats before the first `Next` (`sse/handler.go:83-87`).
- `gotoes-client/tests/client/live_start.rs::given_a_historical_query_refused_then_the_stream_reports_the_refusal`
  and `snapshot.rs`'s `assert_not_live`: new. They follow the client's
  `LiveStart` row of `MAPPING.md` (refusal first; `NotLive` for a stream
  that is not live). No Go counterpart.

## Rust tests that assert behaviour no Go test or Go source supports

As in round 1. The tests listed there, and the new server and client tests
above, assert behaviour from founder decision 77 and the slice B6 rows of
`MAPPING.md`, not from Go. Each says so in a comment. Where an expected
start value has a Go source, it matches that source.

---

# Round 1 (history)

Commit: e360a92f1ffb0dbbe52e6e19ccfdb58308bd17ea
Verdict: fail


# Slice B6: test fidelity review

Base `c776911`, Go reference `/home/user/gotoes` at `d9c89c7`. I read the
test diff `git diff c776911 e360a92 -- '*tests*' 'crates/*/tests/'` and the
code it tests. I checked each Go test listed below against its Rust port.

What I ran, all with a timeout:
- `cargo test -p gotoes-memorystore -p gotoes-server`: every test passes.
- `cargo nextest run -p gotoes-postgres` on `reported_start_tests`,
  `served_start_tests`, the served start-position contract,
  `start_rule_tests` and `not_ready_tests`: 19 run, 19 pass.

## Finding (the reason for the fail)

**F1. Weakened: the close reason of `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError`.**
The Go test asserts two things: the connection closes, and the observer is
told `CloseReasonStreamError`. The Rust ports check that `gotoes.error`
(`store_not_started`) is sent and that the body ends
(`crates/gotoes-server/src/routes/stream/frames_tests.rs::given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends`).
Through the client, they check that the stream does not reconnect
(`crates/gotoes-server/tests/stream/live.rs::given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect`).
Neither port checks the close reason.

Before B6 this gap was covered indirectly. The unstarted store's error came
through the stream's first poll, and that path's close reason is tested by
`close_reason_tests::given_the_stores_stream_errs_then_the_connection_closes_as_stream_error`.
Since B6 the error takes a new path: `start_after` fails, and
`Frames::started`'s `Err` branch calls `self.close(CloseReason::StreamError)`
(`crates/gotoes-server/src/routes/stream/frames.rs`). No test reaches that
branch with an observer. The MAPPING row for slice B6's start frame says
this case is "closed with `StreamError`, as Go's handler closes a
connection whose stream's first `Next` fails
(`sse/handler_unstarted_store_test.go`)". No test checks that. The fix is
to make the port, or a `close_reason_tests` case, read the stream of an
unstarted `MemoryStore` to its end with an observer and assert
`[CloseReason::StreamError]`.

## Go tests and their status

### postgresstore/live_start_rule_test.go

| Go test | Status |
|---|---|
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_ThenItDeliversTheHeldEventOnceItCommits` | ported: `live_tests/start_rule_tests.rs` (line 54); not changed by B6; passes |
| `TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_WhenAFromLatestSchemaTypeStreamOpens_ThenItDeliversTheHeldEventOnceItCommits` | ported: `live_tests/start_rule_tests.rs` (line 68); passes |
| `TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_WhenTheStreamOpens_ThenItsBranchStartsFromTheBeginning` | ported: `live_tests/start_rule_tests.rs` (line 81); passes |

### postgresstore/live_start_not_ready_test.go

| Go test | Status |
|---|---|
| `TestLiveStartNotReady_GivenTheOnlyEndpointDownWhenTheStreamOpens_..._ThenTheStreamStartsAtTheBeginningAndMissesNothing` (each bounded selector) | ported: `live_tests/not_ready_tests.rs` (line 56); passes |
| `TestLiveStartNotReady_GivenTheEndpointUpAndTheReaderStillStarting_ThenTheStreamStartsAtThePersistedWatermarkReadAtTheOpen` (each selector) | ported: `live_tests/not_ready_tests.rs` (line 93); passes |
| `TestLiveStartNotReady_GivenAReadOnlyStoreWhoseReplicaIsDown_..._ThenTheStreamDeliversIt` | not applicable: `MAPPING.md` line 1037 ("Not ported: the replica and read-only cases (phase G)") |

### postgresstore/from_now_reader_test.go

| Go test | Status |
|---|---|
| `TestLiveOpen_GivenAStartedStoreWhoseDatabaseStopsReplying_WhenAStreamIsOpened_ThenItOpensAtOnceAndDeliversFromItsBound` (table) | ported: `live_tests/not_ready_tests.rs` (line 128); not changed |
| `TestFromNow_GivenAHeldSequenceAboveTheCursor_ThenNewAndExistingStreamsDeliverItBeforeLaterRows` | not applicable / covered: `MAPPING.md` line 941 (covered by `ordering_tests.rs`'s `FromNow` case and `start_rule_tests.rs`). B6 adds `reported_start_tests::given_the_reader_held_below_the_newest_row_then_a_stream_from_now_reports_the_watermark`, which delivers the held event and then the newest |

### postgresstore/start_position_test.go and memorystore/start_position_test.go

| Go test | Status |
|---|---|
| `TestStartPositionContract` (postgres) | ported: `database_tests/kit_tests.rs` (line 191); not changed |
| `TestStartPositionContract` (memory) | ported: `gotoes-memorystore/tests/contracts.rs` (line 45); not changed |
| `TestTimeErasureContract` (both) | ported: `kit_tests.rs`, `gotoes-memorystore/src/query/tests.rs`; not changed |

### internal/testutil/start_position_contract.go, through the server on PostgreSQL

| Go case | Status |
|---|---|
| `RunStartPositionContract`, every `t.Run` (scope from the beginning; since a sequence; from now delivered once; concurrent appends around setup; historical from now empty; LatestN window retained; live LatestN and FromLatestSchemaType with appends before the first `Next`; inclusive upper bound; `runTimeStartContract`'s four; `runStartSelectorRejectionContract`'s pairs) | ported: `served_kit_tests.rs::given_the_start_position_contract_then_the_served_store_keeps_it` runs the unchanged `gotoes_testkit::assert_start_position` with `NOW_START = AfterReaderPosition`, the argument `postgresstore/start_position_test.go` passes. Before B6 the contract was not run through the server; B6 adds it. Passes |

### memorystore/live_stream_test.go and from_latest_schema_type_test.go

| Go test | Status |
|---|---|
| `TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary` (each `appended` case) | ported: `gotoes-memorystore/src/live/tests.rs` (line 39); not changed; passes |
| `TestLiveStreamNextAfterCloseReturnsStreamClosedEvenWithEventsUnread` | ported: `live/tests.rs` (line 84) |
| `TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened` | ported: `live/tests.rs` (line 64) |
| `TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder` | ported: `live/tests.rs` (line 103) |
| `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported: `live/tests.rs` (line 164) |
| `TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased` | ported: `live/tests.rs` (line 193) |
| `TestLiveStreamReturnsTheCreationContextErrorBeforeDeliveringUnreadEvents` | not applicable: `MAPPING.md` line 273 ("the context cases of `live_stream_test.go`": no Rust form) |
| `TestLiveStreamReturnsTheNextContextErrorBeforeDeliveringUnreadEvents` | not applicable: `MAPPING.md` line 273 |
| `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` | ported: `live/tests.rs` (line 213) |
| `TestFromLatestSchemaTypeContract` | ported: `gotoes-memorystore/tests/contracts.rs` (line 57) |

### sse/handler_unstarted_store_test.go

| Go test | Status |
|---|---|
| `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` | **weakened** (F1). The connection's end and the `gotoes.error` are checked; the `StreamError` close reason is not. B6 removed the `id: 0` frame before `gotoes.error`, which matches Go more closely, because Go's handler writes no start frame |

### sse/handler_resume_test.go

| Go test | Status |
|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt`, each of its seven selectors | ported: `routes/stream/request_tests.rs` (line 31); not changed by B6; passes |

### sse/handler_stream_test.go

| Go test | Status |
|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported: `request_tests.rs` (line 69) |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported: `frames_tests.rs` (line 74), `frame/tests.rs` (line 21) |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported: `frames_tests.rs` (line 94), `frame/tests.rs` (line 44) |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | ported: `frames_tests.rs` (line 253) |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported: `frames_tests.rs` (line 30), `frame/tests.rs` (line 34) |

### sse/handler_authorisation_test.go

| Go test | Status |
|---|---|
| `TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery` (seven cases) | ported: `authorised_tests.rs` (line 141), `authorised_read_tests.rs` (line 78), `gotoes-authorise/src/read_filters/tests.rs`; not changed |
| `TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying` | ported: `authorised_tests.rs` (line 102) |
| `TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered` | ported: `authorised_tests.rs` (line 62) |
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | ported: `authorised_tests.rs` (line 89) |
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` (each value) | ported: `authorised_tests.rs` (line 119), `request_tests.rs` (line 121), `resume/tests.rs` (line 20) |

## Rust tests B6 removed or changed

None of them was a port of a Go test. Each checked slice B3's or C3's start
frame from historical reads, which Go does not have. Founder decision 77
replaced that behaviour, and the MAPPING rows record the change.

- `authorised_tests.rs`: removed
  `given_a_filter_map_when_starting_from_now_then_the_start_frame_is_the_newest_event_it_keeps`,
  `..._that_keeps_nothing_..._reads_stop_once_all_is_read` and
  `..._that_keeps_two_events_...`. Their replacement is one table test over
  `KeepBetween(2,2)`, `(3,4)` and `(99,99)`, asserting `id: 6` and a single
  `Start::Now` query. The other three tests are rewritten for the
  unfiltered start.
- `start_tests.rs`: `given_a_start_that_selects_nothing_...` is folded into
  the start-time test (`id: 0`, three queries). The failed-start-read test
  now checks a closed store's `gotoes.error` in place of the start frame,
  where it used to check a pre-200 error response. The `latest_n`,
  `from_time` and `from_latest_schema_type` expectations now follow Go's
  memory cursor (`liveStartCursor`/`cursorBeforeLatestN`; I checked them
  against `memorystore/store.go:228-253`). The to-sequence test now expects
  the store to receive `to_seq`, as Go's handler passes `ToSequence`.
- `served_kit_tests.rs`: adds the start-position contract (above).
- `health_change_tests.rs`: adds a wait before the clock moves. This makes
  the test stricter, not looser.
- `frames_tests.rs`: drops the `id: 0` line (see F1).

## Rust tests that assert behaviour no Go test or Go source supports

Each of these follows from founder decision 77 and the slice B6 rows of
`MAPPING.md` (area A "Where a live stream starts (slice B6)" and the
section 7 start frame row). Each says in a comment that it is new or not
in Go. No Go test reads a stream's start, and Go's `sse` handler writes no
start frame. Where a test's expected start comes from Go source, I checked
the source:

- `gotoes-memorystore/src/live/reported_start_tests.rs` (9 tests). The
  `LatestN` table matches `cursorBeforeLatestN`. `Now` gives the highest
  sequence (`createFromNowLiveStream`'s `nextSeq-1`). The by-time,
  by-schema and first-event starts give 0 (`liveStartCursor`'s default).
  The `NotSupported` text and the refusal and closed errors come from the
  MAPPING row only.
- `gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs`
  (10 tests). The `LatestN` table, including `to_seq` lowering, matches
  `startBeforeLatestN` and `live_start.go:83-86`. `Now` at the open bound
  matches `startLive`/`fixOpenBound`. The rest come from the MAPPING row.
- `gotoes-postgres/src/database_tests/served_start_tests.rs` (1 test, the
  watermark start frame through the server).
- `gotoes-client/tests/client/live_start.rs` (the client's `LiveStart`;
  no Go counterpart).
- `gotoes-server/src/routes/stream/authorised_tests.rs`: the four
  "Not in Go" tests (the start frame is unfiltered and the same for every
  caller; one query; a filter/map failure is not met before the 200).
- `gotoes-server/src/routes/stream/start_tests.rs`: the start frame values
  and query counts (as above).
