Commit: 0c544741b3d9a940308dd5a737d0731946be0cda
Verdict: pass

## Round 3 (0c54474): the merge of origin/main 5e22f1b

The merge 0c54474 takes in origin/main at 5e22f1b: slice K1, the new crate
`gotoes-client`, and tidy-T7's changes in `gotoes`. Its first parent is
ba6bb98. Between 5f00740, which round 2 passed, and ba6bb98 the commits
change only review documents (`git diff --stat 5f00740 ba6bb98 -- crates
golden` is empty).

I read the merge with `git diff ba6bb98 0c54474`:
- **`crates/gotoes-memorystore`:** no change, in code or tests. Every test of
  slice M2 is as round 2 confirmed it.
- **`golden/`:** no change.
- **`MAPPING.md`:** two hunks, at lines 714 and 742, both outside Area M
  (lines 169-231). The rows this review cites are unchanged.
- **`crates/gotoes`:** tidy-T7's refactor of `health`, `seq_ref`, `prepare`,
  `filter`, `event` and `store_error`, and changes to its own tests. No
  memory store test needed a change.

Tests: `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-memorystore`
at 0c54474 ran 189 tests. All passed on three runs out of three, each taking
under 2.7 s. That is the same 189 tests as at 5f00740.

Nothing is missing or weakened. Round 2's conclusions hold.


# Fidelity review, slice M2 (`crates/gotoes-memorystore`)

Go reference: `/home/user/gotoes` at d9c89c7. Base: e162f16.

## Round 2 (5f00740): confirm pass (verdict then: pass)

I read `git diff f6b5d70 5f00740` for `crates/gotoes-memorystore` and
`MAPPING.md`. The commits are:
- 0f702a8: the fixes for round 1;
- 80e6d5d: new tests for the adversary's survivors;
- d532b3d: the public-API test reads under a deadline;
- 5f00740: the merge of origin/main 3718020.

The merge itself (`git diff d532b3d 5f00740`) changes nothing in
`crates/gotoes-memorystore`, `crates/gotoes` or `golden/`.

Tests: `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-memorystore`
ran 189 tests (175 in round 1). All passed on three runs out of three, each
taking under 2.5 s.

### Round 1's findings

- **F1 (missing): resolved.** The new test is `live/start_tests.rs`
  `given_more_events_than_the_latest_window_when_read_live_then_the_window_is_delivered`.
  It uses Go's inputs: `first`, `second` and `third`, then a live
  `Start::LatestN(2)` with no filters. It reads `["second", "third"]`, as
  `start_position_contract.go:146-164` expects. Its comment names the Go case.
- **F2 (weakened): resolved.** `live/tests.rs`
  `given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken` now polls
  twice after `close`, and asserts `Err(StreamClosed)` each time. This is
  Go's "and so does the next read".
- **F3 (weakened): resolved.** `lifecycle/tests.rs`
  `given_a_closed_store_when_events_are_appended_and_read_historically_then_both_work`
  now reads `event_by_seq(seq(1))` and asserts the event's ID is `first` and
  its sequence is 1. This is Go's `GetEventBySeq(seqs[0])` check in
  `requireHistoricalRead`.
- **The wording point: resolved.** The `MAPPING.md` row for slice M2's live
  tests no longer names `RunTimeErasureContract`.

### Changes to existing tests

Between f6b5d70 and 5f00740, no test was removed and no assertion was dropped
or loosened.
- **The deadlock test (`live/tests.rs`)** builds its runtime with
  `enable_time()`, because `start` now makes the erasure loop's first wait
  itself.
- **`tests/public_api.rs`** wraps its two live reads in a 1 s timeout. It
  asserts the same values.

### New tests: what each rests on

None contradicts Go. Each rests on Go's source or on a `MAPPING.md` row.

**`live/start_tests.rs`**
- **`given_fewer_events_than_the_latest_window_when_read_live_...`:** Go's
  `cursorBeforeLatestN` returns 0 when no more than n events match
  (`memorystore/store.go`).
- **`given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_...`:**
  the window counts only the events the query selects. Expired events and
  another owner's events are not counted (Go's `cursorBeforeLatestN` with
  `eventMatchesFilters`).
- **`given_a_store_on_its_own_clock_when_read_live_...`:** expiry is judged on
  the store's clock, where Go reads `time.Now()`. This follows the
  `MemoryStore` row: the store reads the time from its `Clock`.

**`traits/tests.rs`**
- **The same rule for a read by sequence and for a snapshot.** Two tests
  check that these also judge expiry on the store's clock, on the
  `EventStore` and `ConsistentSnapshotStore` rows.

**`live/race_tests.rs`**
- **Every event of a batch is notified.** A batch whose middle event is the
  only one the reader selects still wakes it once: Go's append notifies for
  each event (`append.go`).
- **No wake is lost between the scan and the wait.** Go's `wait` keeps a
  signal sent between the two.
- **A close is not lost when it comes during a poll.** It arrives while the
  poll is past its check of the stream's state. Go's `wait` selects on
  `done`.
- **A close while a live query is being made.** The test accepts
  `StreamClosed` or `StoreClosed`, as Go's `trackedLiveStream` gives one or
  the other depending on the order.

**`lifecycle/tests.rs`**
- **The late first run.** A first run that wakes half a minute late is
  followed by a 30 s wait: Go's `time.NewTicker` keeps its rate (the `start`
  row).
- **A run that wakes as the store closes removes nothing.** Go's
  `expiredErasure.stop` and `Close` hold the erasure's lock (the `close` row).
- **`start` checks the state first.** Outside a runtime, a second start or a
  start after close names the state, not the missing runtime: Go's
  `Lifecycle.Start` checks the state first (the `StartError` row).
- **`start` on a runtime without its timer** fails in the call and leaves the
  store unstarted. Go has no form of this. The `start` row records it: the
  failure is in the call, as `tokio::time::sleep` fails.

### Status of the round 1 table at 5f00740

The table under round 1 holds, except for its three marked rows:
- "LatestN … initial window retained": **ported**, by
  `live/start_tests.rs`
  `given_more_events_than_the_latest_window_when_read_live_then_the_window_is_delivered`;
- "live stream blocked in Next … and so does the next read": **ported**, by
  `live/tests.rs`
  `given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken`;
- "closed store, appended and read historically": **ported**, by
  `lifecycle/tests.rs`
  `given_a_closed_store_when_events_are_appended_and_read_historically_then_both_work`.

Nothing is missing or weakened.


## Round 1 (f6b5d70): the report as written then

Verdict then: fail.

### Fidelity review, slice M2 (`crates/gotoes-memorystore`): the live half, start and close, and the store traits

Base: e162f16. Go reference: `/home/user/gotoes` at d9c89c7.

Tests: `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-memorystore`
ran 175 tests and all passed, four runs out of four (about 1 s each). At the
base the crate had 123 tests.

Rust paths below are relative to `crates/gotoes-memorystore/src/`.
"Row N" is the line of `MAPPING.md` section "Area M" counted from its heading
(`## Area M`). These are the rows cited:

- row 28: start-selector rejection cases;
- row 54 onwards: the tables of slice M2's tests;
- row 59: `subscription_test.go`;
- row 60: stream lifecycle, contexts, `Close` then read;
- row 61: `SequenceControl` cases;
- row 62: invalid options on an unstarted store.

The `store.ValidateQueryOptions` row of "Query options (slice A4; reshaped by
slice I1)" says that a second start selector cannot be written.

### Findings

Three findings: one missing and two weakened. Each is small and quick to
fix, but the rules allow a pass only when nothing is missing or weakened.

**F1. Missing: `RunStartPositionContract`, "Given more events than the latest
window when queried with LatestN then the existing initial window is
retained".** This is a live case (`Stream: true`,
`internal/testutil/start_position_contract.go:146-164`):
- three events, `LatestN` 2, a live stream;
- the first two reads are `second`, `third`.

Slice M1's fidelity review left it for the live slice
(`reviews/M1/fidelity.md` line 91, "not yet mapped (live)"). Row 58 claims the
live cases of `RunStartPositionContract` are ported, but no Rust test names
this case or runs it with its inputs. The nearest tests are:
- `live/contract_tests.rs`
  `given_a_live_latest_two_that_has_read_its_window_when_five_are_appended_then_each_comes_in_order`
  (stream ordering: five events, `LatestN` 2);
- `live/start_tests.rs`
  `given_a_live_latest_one_when_events_are_appended_before_its_first_read_...`
  (`LatestN` 1).

Both check the same rule, but with other inputs. Fix: port the case to
`live/start_tests.rs`. It is three appends, a live `Start::LatestN(2)`, and
`next_ids(.., 2) == ["second", "third"]`.

**F2. Weakened: `RunStoreLifecycleContract`, "Given a live stream blocked in
Next, when the store is closed, then Next returns ErrStreamClosed within the
wake bound and so does the next read"**
(`internal/testutil/store_lifecycle_cases.go:61-70`). The Rust port is
`live/tests.rs` `given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken`.
- It checks that the waiting stream is woken, and that the first poll after
  `close` is `Err(StreamClosed)`.
- It does not check "and so does the next read": there is no second poll.
- The idle-stream case reads twice, but it never registers a waker before
  `close`, so it does not cover the blocked stream's second read.

Fix: poll a second time and assert `StreamClosed` again.

**F3. Weakened: `RunStoreLifecycleContract`, "Given a closed store, when events
are appended and read historically, then both work"**
(`store_lifecycle_cases.go:113-124`, through `requireHistoricalRead`). Go
checks that `GetEventBySeq(seqs[0])` returns the event whose sequence is
`seqs[0]`. The Rust port is `lifecycle/tests.rs`
`given_a_closed_store_when_events_are_appended_and_read_historically_then_both_work`.
It checks only `store.event_by_seq(seq(2)).await.is_ok()`:
- the second event rather than the first;
- `is_ok` rather than the event's sequence.

That is a looser comparison. The unstarted twin in `query/tests.rs` makes the
full check. Fix: assert `event_by_seq(first)` returns `first`'s event, for
example by its ID or sequence, as the unstarted test does.

### Slice M1's tests changed by this slice

I diffed every `*tests.rs` file under `src/` against e162f16 and compared the
test names before and after.

- **Mechanical changes, no assertion lost.** The calls became
  `add_event_now`, `add_batch_now`, `read_events`, `event_by_seq_now`,
  `erase_now` and `erase_expired_at(&mut store.write(), now)`. These go
  through `fixture_tests::Now` and `Blocking`, which fail the test if a future
  is pending.
- **Filter contract helpers.** These moved to `filter_contract_tests.rs`. The
  check that there are 15 cases moved with them, into `filter_contract()`.
- **Interval and time-start tests (`query/start_tests.rs`).** These now run on
  `ManualClock`, with Go's own 100 ms window, 150 ms wait and 2 ms step. Before,
  they used real sleeps scaled to 1 s and 1.5 s. This is no weaker; it is
  closer to Go.
- **Removed: `erasure/tests.rs`
  `given_each_empty_part_then_the_refusal_is_gos_text` and
  `given_a_scope_with_every_part_then_it_is_accepted`.** The type moved to
  `gotoes::EraseScope` (rows 17, 19). `crates/gotoes/src/erase_scope/tests.rs`
  asserts the same texts, the absence of a source, and acceptance of all four
  values.
- **Removed: `error/tests.rs`
  `given_an_erase_scope_refusal_then_the_error_passes_its_text_source_and_kind_through`.**
  `Error::EraseScope` was removed (row 19). The text, source and kind are
  asserted on `gotoes::EraseScopeError` in the same `gotoes` tests.
- **Changed: `erasure/aggregate_tests.rs`
  `given_a_scope_with_an_empty_part_...`.** It now asserts the refusal of
  `EraseScope::new`, not the store's. It still checks that nothing is
  removed: `count(...) == 1` on every case. Every one of Go's seven cases is
  kept. The store-kind assertion `Other` went with the variant (row 19).

None of slice M1's tests asserts less than before.

### Go tests and their status

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `live_stream_test.go` `TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary`, all seven cases (0, 1, 99, 100, 101, 150, 1000) | ported | `live/tests.rs` `given_history_read_in_part_when_events_are_appended_while_it_reads_then_each_is_delivered_once_in_order` (loops the seven values) |
| `TestLiveStreamNextAfterCloseReturnsStreamClosedEvenWithEventsUnread` | not applicable (row 60: a dropped stream cannot be read, `Close` twice has no form); the store-close version is tested | `live/tests.rs` `given_unread_events_when_the_store_is_closed_then_every_read_is_stream_closed` |
| `TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened` | ported | `live/tests.rs` `given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder` | ported (10,000 events, 8 readers, 2 sleep 1 ms every 100) | `live/tests.rs` `given_eight_readers_at_different_speeds_then_each_sees_every_event_once_in_order` |
| `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported (3000 rounds, two threads, 8 s bound) | `live/tests.rs` `given_appends_on_one_thread_when_latest_n_streams_are_made_on_another_then_both_finish` |
| `TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased` | ported (also asserts 5 removed) | `live/tests.rs` `given_a_reader_past_an_aggregate_when_it_is_erased_then_the_unread_events_still_come_in_order` |
| `TestLiveStreamReturnsTheCreationContextErrorBeforeDeliveringUnreadEvents` | not applicable (row 60, context cases) | |
| `TestLiveStreamReturnsTheNextContextErrorBeforeDeliveringUnreadEvents` | not applicable (row 60, context cases) | |
| `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail`: the refusals ("since sequence", "from now") | not applicable (row 28; `ValidateQueryOptions` row: a second selector cannot be written) | |
| same: the boundary and tail | ported | `live/tests.rs` `given_a_live_read_from_the_latest_schema_type_when_more_are_appended_then_it_delivers_the_boundary_and_the_tail` |
| `stream_test.go` `TestLiveStreamEventDelivery` | ported | `live/tests.rs` `given_a_reader_waiting_when_a_second_event_is_appended_then_each_is_delivered_once` |
| `stream_test.go` `TestLiveStreamSinceSequence` | ported | `live/tests.rs` `given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come` |
| `subscription_test.go` `TestCloseRemovesTheSubscriptionFromThePublisherSet` | ported (row 59; drop is `Close`, so the second `Close` and the signal to a closed subscription have no form) | `live/tests.rs` `given_two_live_streams_when_one_is_dropped_then_only_the_other_is_registered` |
| `TestPublisherSignalsOnlyTheSubscribersWhoseStreamWouldReturnTheEvent` | ported (row 59) | `live/tests.rs` `given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` |
| `TestSignalWithAPendingSignalReturnsAtOnce` | not applicable (row 59) | |
| `store_test.go` `TestMemoryStore_LiveStreaming` | ported | `live/tests.rs` `given_a_live_stream_when_an_event_is_appended_on_another_task_then_it_is_received` |
| `store_extended_test.go` `TestStore_WaitForSequence` | ported; the context-cancelled wait is not applicable (row 49: no wait; row 60: no context) | `traits/tests.rs` `given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `TestLiveStream_GetChannel` | ported (through `ErrorBackoff`, row 58) | `traits/tests.rs` `given_a_live_read_through_the_back_off_when_five_events_are_appended_then_each_comes` |
| `TestLiveStream_GetChannelWithOptions` | ported (same test, five events) | same |
| `TestHistoricalStream_GetChannel` | ported (row 30) | `traits/tests.rs` `given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` |
| `health_test.go` `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose` | ported | `lifecycle/tests.rs` `given_a_store_before_start_while_started_and_after_close_then_its_health_is_ok_with_no_reasons` |
| `erase_expired_sweep_test.go` `TestErasureLoop_GivenAnEventExpiredPastTheMargin_WhenAMinutePassesAfterStart_ThenItIsRemoved` | ported (on `ManualClock`; still there 1 ns before the minute, gone at it) | `lifecycle/tests.rs` `given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` |
| `TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsRemoved` | ported | `lifecycle/tests.rs` `given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed` |
| `erase_expired_test.go` `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | ported | `erasure/expired_tests.rs` `given_a_live_stream_behind_a_removed_event_then_it_delivers_the_rest_in_order` |
| `filter_contract_test.go` `TestFilterContract_GivenAMemoryStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel`, all 15 cases | ported (`sentinel` matches Go's `filtercontract.Sentinel`) | `live/contract_tests.rs` `given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel` |
| `TestBehindConsumerContract`: "stopped reading while more than the bound was appended" | ported | `live/contract_tests.rs` `given_a_reader_that_stopped_while_many_were_appended_when_it_reads_again_then_each_comes_once_in_order` |
| same: "catching up from below the buffer" | ported | `live/contract_tests.rs` `given_a_reader_catching_up_when_more_is_appended_while_it_reads_then_each_comes_once_in_order` |
| same: "SinceSequence below the buffer's oldest entry" | ported | `live/contract_tests.rs` `given_a_live_read_after_an_old_sequence_then_every_later_event_comes_once_in_order` |
| same: "SinceSequence at the boundary" (offsets -2, -1, 0 around the middle) | ported | `live/contract_tests.rs` `given_live_reads_after_sequences_around_a_boundary_then_each_delivers_every_later_event_once` |
| `TestStoreLifecycleContract`: unstarted, live read refused with `ErrStoreNotStarted`, each of the six selectors | ported (two reads each; `Interval` added) | `lifecycle/tests.rs` `given_an_unstarted_or_a_closed_store_when_a_live_read_is_made_with_each_start_then_every_read_is_refused`; also `query/tests.rs` (slice M1) |
| same: closed, live read refused with `ErrStoreClosed`, each selector | ported | same `lifecycle/tests.rs` test |
| same: "started store, live stream delivers the appended events" | ported | `lifecycle/tests.rs` `given_a_started_store_when_a_live_read_is_made_then_it_delivers_the_appended_events` |
| same: "unstarted store, live query with invalid options" | not applicable (row 62) | |
| same: "live stream blocked in Next, store closed, ErrStreamClosed within the wake bound and so does the next read" | **weakened (F2)** | `live/tests.rs` `given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken` reads once |
| same: "idle live stream with unread events, store closed" | ported | `lifecycle/tests.rs` `given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| same: "several live streams and one the reader closed itself" | ported; reading the reader-closed stream is not applicable (row 60) | same test |
| same: "unstarted store, appended and read historically" | ported (slice M1) | `query/tests.rs` `given_an_unstarted_store_when_events_are_appended_and_read_historically_then_both_work` |
| same: "closed store, appended and read historically" | **weakened (F3)** | `lifecycle/tests.rs` `given_a_closed_store_when_events_are_appended_and_read_historically_then_both_work` |
| same: "started store, Start again" | ported | `lifecycle/tests.rs` `given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| same: "closed store, Start" | ported | same |
| same: "closed store, Close again" | ported | same |
| same: "unstarted store, Close, live reads `ErrStoreClosed`" | ported (and `start` then refused) | same |
| `TestStreamLifecycleContract` (`stream_lifecycle_*.go`), every case: concurrent `Next`, `Close` cases, context and precedence cases, blocked-close cases | not applicable (row 60) | |
| `TestStreamOrderingContract`: the cases needing `SequenceControl` (both live in-flight cases in each notification mode, `FromNow` commit order, gap filler, filtered in-flight, resume (commits / rolls back), historical in-flight and rolled-back at a page boundary, gap marker, concurrent cases, partial progress live and historical) | not applicable (row 61; Go skips them on the memory store) | |
| same: "live LatestN stream that has read its window, more than N commit between polls" | ported (`DisableNotifications` has no form, row 61) | `live/contract_tests.rs` `given_a_live_latest_two_that_has_read_its_window_when_five_are_appended_then_each_comes_in_order` |
| same: "many non-matching events between matching ones, within one second each" | ported (`DEADLINE` is 1 s) | `live/contract_tests.rs` `given_many_events_a_filter_leaves_out_between_matching_ones_then_the_matching_ones_come_in_order` |
| same: "more events than one page, queried historically" | ported | `live/contract_tests.rs` `given_more_events_than_a_page_when_read_historically_then_each_is_returned_once_in_order` |
| `TestReservedKeyContract`: `AppendEventFromSnapshot` × `watermark`, `system` | ported | `traits/tests.rs` `given_a_snapshot_built_event_under_a_reserved_key_when_appended_then_it_is_refused_and_nothing_is_written` |
| same: `AddEvent`, `AddEventBatch` cases | ported (slice M1) | `append/seq_ref_tests.rs` `given_an_event_under_a_reserved_key_when_appended_alone_or_in_a_batch_then_it...` |
| `TestSnapshotAppendContract`: "builder running, another writer appends, that append completes first" | ported (bound 1 s, Go's 2 s) | `traits/tests.rs` `given_a_snapshot_builder_running_when_another_writer_appends_then_that_append_completes_first` |
| `TestStartPositionContract`: "visible events, live from now, later event delivered once" | ported | `live/start_tests.rs` `given_an_event_before_when_a_live_read_starts_from_now_then_only_the_later_event_comes_once` |
| same: "concurrent appends around query setup, live from now" (20 iterations, `FromNowAfterNewest`) | ported | `live/start_tests.rs` `given_appends_racing_the_making_of_a_live_read_from_now_then_none_before_it_and_every_later_one_come` |
| same: "more events than the latest window, LatestN, initial window retained" (live) | **missing (F1)** | |
| same: "live LatestN, events appended before first Next" | ported | `live/start_tests.rs` `given_a_live_latest_one_when_events_are_appended_before_its_first_read_then_it_delivers_the_latest_and_then_each` |
| same: "live FromLatestSchemaType, events appended before first Next" | ported | `live/start_tests.rs` `given_a_live_read_from_the_latest_schema_type_when_events_of_it_are_appended_before_its_first_read_...` |
| same: "time boundary, live query catches up" (boundary seven hours west) | ported | `live/start_tests.rs` `given_a_live_read_from_an_events_creation_time_then_it_delivers_it_and_then_a_later_append` |
| same: "event in the interval, live stream read later, cut-off does not slide" (100 ms / 150 ms) | ported | `live/start_tests.rs` `given_an_event_in_the_interval_when_the_live_read_is_made_later_then_the_cut_off_does_not_slide` |
| same: historical cases, and the selector-rejection cases | slice M1 (ported; rejection row 28) | `query/start_tests.rs` |
| `TestTimeErasureContract` | slice M1 (ported); it has no live case | `query/tests.rs` |
| `TestFromLatestSchemaTypeContract`: "live rewind query, event appended after boundary resolution, delivered exactly once" | ported | `live/start_tests.rs` `given_a_live_rewind_when_an_event_is_appended_after_the_boundary_is_resolved_then_it_is_delivered_once` |
| same: historical cases and conflicting-selector cases | slice M1 (ported; rejection row 28) | `query/latest_schema_tests.rs` |

### Rust tests with no Go test

Each asserts behaviour that Go's source or a `MAPPING.md` row supports. None
contradicts Go.

- **`traits/tests.rs`
  `given_the_only_event_erased_when_its_sequence_is_waited_for_then_it_is_available`.**
  Go's `WaitForSequence` compares with `nextSeq`, which counts erased events
  (`memorystore/store.go:151-162`; row 49).
- **The `traits/tests.rs` tests of a refused stream, a historical stream's end
  and a live stream.** These cover `FusedStream`, `size_hint` and `Debug`:
  Rust API shape, from the `QueryStream` row (row 45). The repeated refusal is
  Go's `ErrorStream`.
- **`traits/tests.rs`
  `given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept`.**
  Go's `snapshotOf` and `AppendEventFromSnapshot`
  (`memorystore/snapshot_append.go`; row 50).
- **`traits/tests.rs`
  `given_a_snapshot_built_event_already_stored_when_appended_then_the_refusal_carries_its_sequence`.**
  Go returns the sequence beside `ErrEventAlreadyExists` (row 50, the `Error`
  row).
- **`lifecycle/tests.rs`
  `given_no_runtime_when_started_then_it_is_refused_and_the_store_is_not_started`.**
  `StartError::NoRuntime` (row 48, which records that it has no Go form).
- **`lifecycle/tests.rs`
  `given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then`
  and `given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick`.**
  Go's `RunExpiredErasure` with `time.NewTicker`
  (`internal/store/erase_expired.go:35-46`; row 46).
- **`live/start_tests.rs`
  `given_a_live_read_after_a_sequence_not_yet_assigned_...` and
  `given_a_live_read_with_an_upper_bound_...`.** Go's cursor starts at
  `SinceSequence`, and `subscription.matches` applies `eventMatchesRange`'s
  `ToSequence` (`memorystore/store.go:204`; row 43).
- **The extra assertions in the `online` test** (`queued` 0, `position.seq`,
  no timestamp). These follow Go's `liveEventStream.state`
  (`live_stream.go:154-158`; row 43).
- **The `subscribers().len() == 0` assertion after `close`.** Go's
  `Lifecycle.Close` closes each tracked stream, which removes its
  subscription.
- **`tests/public_api.rs`.** It uses the public items only.

### Observation (not a finding)

Row 58 lists "the live cases of `RunTimeErasureContract`". That contract has
one case, and it is historical (`internal/testutil/time_erasure_contract.go`),
so the words describe nothing. Slice M1 ported the case. The row could drop
the words.
