Commit: 61d5fbe430f5a9679658a4c4a2d11230d2ad10d1
Verdict: pass

# Slice LS1: fidelity review

## Confirm pass, at 61d5fbe

61d5fbe merges origin/main into slice-LS1. I checked that the merge changes
no test and no Go mapping.

- `git diff --stat c6aaec6 61d5fbe` lists only `PLAN.md` (decision 112,
  2 lines added), `skills/gotoes/SKILL.md`, `skills/gotoes/reference.md`,
  and the review files under `reviews/LS1/`.
- `crates/`, `MAPPING.md` and `Cargo.lock` have the same git object at both
  commits (trees `a31194c`, `4cb349a`, `e4f03fe`). No test, no source file,
  no mapping row and no dependency changes.
- Decision 112 is a process decision (standing approval of rows). It
  records the founder's approval of LS1's rows and changes no behaviour.

So the confirm pass at c6aaec6 holds unchanged. I did not rerun the tests,
because no file they compile has changed.

Pass: nothing is missing or weakened.

## Confirm pass, at c6aaec6

This pass reviews the changes in `git diff 6eef7d0 c6aaec6`, described in
`TIDY.md` "2026-12-31, slice LS1" item 10. Go reference `gotoes` at 8fb72a1.

### Method

- I read the full diff of `crates/` and `MAPPING.md`.
- I ran `cargo test -p gotoes-memorystore -p gotoes-sqlite -p gotoes-localstore`
  at c6aaec6 in a scratch worktree with its own target directory, with
  CARGO_BUILD_JOBS=4. Every target passed: localstore 47 (43 before),
  memorystore 174 + 10 contracts + 1 public API, sqlite 252 + 10 contracts +
  2 public API + 2 sequences, and the doctests.

### Findings

1. **First-pass finding 5 is closed.** Each of the five tests of Go's
   `internal/store/lifecycle_test.go` is now named by the
   `gotoes-localstore` tests that cover it, and the parts with no Rust form
   have a row in `MAPPING.md` Area L (`lifecycle_test.go`, `internal/store`,
   5): `Close`'s error, a second `Untrack`, and `Startable`.
   - `TestLifecycle_GivenANewLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsNotStarted`
     is covered by `lifecycle/tests.rs`
     `given_each_phase_then_a_live_query_is_refused_unless_started`, which
     names it.
   - `TestLifecycle_GivenAClosedLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsClosedAndNotClosedByClose`
     is covered by the same test, which names it. Go's check that `Close`
     does not close the refused stream is recorded as having no Rust form,
     because a refused live query never registers. The row describes this
     ("refused (`ensure_live`, before a stream registers)").
   - `TestLifecycle_GivenTrackedStreams_WhenClosed_ThenEachIsClosedOnceAndTheFirstErrorIsReturned`
     is covered by the new `live/tests.rs`
     `given_waiting_streams_when_closed_twice_then_each_is_woken_once`, which
     names it. Two streams, `close_all` twice, each woken exactly once:
     this checks that each stream is closed once and that a second close
     does nothing. The first error has no Rust form (row).
   - `TestLifecycle_GivenAnUntrackedStream_WhenClosed_ThenItIsNotClosed` is
     covered by `live/tests.rs`
     `given_a_live_stream_when_it_is_dropped_then_its_registration_is_removed`,
     which names it, and by
     `given_registrations_when_each_is_dropped_then_only_its_own_is_removed`.
     A dropped registration is no longer in the set that `close_all`
     closes. The second `Untrack` has no Rust form (row).
   - `TestLifecycle_GivenAStartedLifecycle_WhenStartedAgain_ThenTheErrorNamesTheState`
     is covered by `lifecycle/tests.rs`
     `given_a_started_and_then_a_closed_lifecycle_when_started_again_then_the_state_is_named`,
     which names it: `AlreadyStarted`, and the phase stays `Started`, which
     `ensure_live` accepts. The "already started" text is checked by
     `error/tests.rs` and by each store's lifecycle tests. `Startable` has
     no Rust form (row: only Go's PostgreSQL store calls it).

2. **No test or assertion was lost since 6eef7d0.**
   - The memory-store and sqlite unit-test counts are unchanged (174, 252).
   - The only change to a store test file is in
     `append/random_seq_ref_tests.rs`, which now builds its store with the
     fixture's `store_with_markers`. Both fixtures give the same store as
     before: system clock, the given marker source, and in sqlite an empty
     database in memory. `OpenOptions::new()` without `.clock` is the
     system clock, as the return type `Store` (= `SqliteStore<SystemClock>`)
     confirms.
   - The only existing localstore test that changed,
     `given_waiting_streams_when_events_are_appended_then_only_those_that_select_one_are_woken`,
     gained a third stream and an assertion and lost none.

3. **The four new localstore tests for adversary survivors S1 to S4 check
   behaviour that Go or a recorded Rust choice supports.**
   - `given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once`:
     Go's `time.Ticker` drops missed ticks. This matches the M2 schedule row
     and the moved `next_due` test.
   - `given_waiting_streams_when_closed_twice_then_each_is_woken_once`: see
     finding 1.
   - `given_a_waiting_stream_when_all_are_closed_then_it_is_closed_before_it_is_woken`:
     Go's `Lifecycle.Close` closes each stream before its reader wakes.
   - `given_a_closed_stream_when_polled_then_the_poll_s_waker_is_kept`:
     no Go test supports this. It checks a Rust detail of polling, that the
     waker is kept before the closed check so that a close cannot be
     missed. It supports the wake-up the `MAPPING.md` live-stream rows
     describe, and it adds no behaviour that a caller can see. Not
     blocking.

4. **Go test names.** Every ported test in the shared store files still
   names its Go test, and so do the localstore tests that cover
   `lifecycle_test.go`. The other new localstore tests are not ports. Each
   cites the Go behaviour it relies on, or says that it is a Rust detail.

### Status of the five tests of `internal/store/lifecycle_test.go` at c6aaec6

| Go test | Status | Rust test |
|---|---|---|
| TestLifecycle_GivenANewLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsNotStarted | ported | localstore `given_each_phase_then_a_live_query_is_refused_unless_started` |
| TestLifecycle_GivenAClosedLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsClosedAndNotClosedByClose | ported; "not closed by Close" not applicable (MAPPING.md Area L `lifecycle_test.go` row: a refused stream never registers) | localstore `given_each_phase_then_a_live_query_is_refused_unless_started`, `given_a_new_lifecycle_when_closed_twice_then_it_is_closed` |
| TestLifecycle_GivenTrackedStreams_WhenClosed_ThenEachIsClosedOnceAndTheFirstErrorIsReturned | ported; the error not applicable (same row) | localstore `given_waiting_streams_when_closed_twice_then_each_is_woken_once` |
| TestLifecycle_GivenAnUntrackedStream_WhenClosed_ThenItIsNotClosed | ported; the second `Untrack` not applicable (same row) | localstore `given_a_live_stream_when_it_is_dropped_then_its_registration_is_removed`, `given_registrations_when_each_is_dropped_then_only_its_own_is_removed` |
| TestLifecycle_GivenAStartedLifecycle_WhenStartedAgain_ThenTheErrorNamesTheState | ported; `Startable` not applicable (same row) | localstore `given_a_started_and_then_a_closed_lifecycle_when_started_again_then_the_state_is_named`, `given_each_refused_start_then_its_text_is_the_stores_without_its_name` |

The other Go tests in the first pass's table are unchanged in status: each
is ported on both stores or not applicable by a `MAPPING.md` row.

### Verdict

Pass. Nothing is missing or weakened. First-pass finding 5 is closed, and
findings 1 to 4 and 6 of the first pass still hold at c6aaec6.


## First pass, at 6eef7d0 (verdict: fail)

Base cd6d916, reviewed commit 6eef7d0, Go reference `gotoes` at 8fb72a1.

### Method

- I listed every unit test of `gotoes-memorystore` and `gotoes-sqlite` at
  cd6d916 and at 6eef7d0 with `cargo test --lib -- --list`, each in a
  scratch worktree with its own target directory, and compared the lists.
  The `gotoes-localstore` list comes from the same run at 6eef7d0.
- I diffed each memory-store test file from cd6d916 to 6eef7d0 line by line.
- I diffed the three deleted `gotoes-sqlite` copies at cd6d916
  (`append/tests.rs`, `erasure/expired_tests.rs`, `lifecycle/tests.rs`)
  against the memory-store files that replace them at 6eef7d0.
- I checked that every `#[path]` include in `gotoes-sqlite` points at a
  memory-store test file, and that every memory-store test module is now
  compiled into `gotoes-sqlite`.
- I mapped every Go test function in `memorystore/subscription_test.go`,
  `live_stream_test.go`, `store_lifecycle_test.go`,
  `stream_lifecycle_test.go`, `batch_test.go`, `idempotency_conflict_test.go`,
  `erase_expired_test.go`, `erase_expired_sweep_test.go` and
  `internal/store/lifecycle_test.go` to Rust tests at 6eef7d0.
- I ran `cargo test -p gotoes-memorystore -p gotoes-sqlite -p gotoes-localstore`
  at 6eef7d0 with CARGO_BUILD_JOBS=4. Every target passed: localstore 43,
  memorystore 174 + 10 contracts + 1 public API, sqlite 252 + 10 contracts +
  2 public API + 2 sequences, and the doctests.

### Test counts

| crate | cd6d916 | 6eef7d0 | removed | added |
|---|---|---|---|---|
| gotoes-memorystore (lib) | 176 | 174 | 4 | 2 |
| gotoes-sqlite (lib) | 254 | 252 | 4 | 2 |
| gotoes-localstore (lib) | - | 43 | - | 43 |

In each store, two of the four removals are renames. The other two moved to
`gotoes-localstore` (finding 2). Each store's list differs from its old list
by exactly these six names, and no other test was lost.

### Findings

1. **No Go-derived store test or assertion was lost by LS1.** The three
   `gotoes-sqlite` copies that were removed had the same test names and
   assertions as the memory-store files that replace them. The only
   differences:
   - the store's construction now goes through the fixture interface
     (`Store`, `empty_store`, `set_highest`, `erase_expired`,
     `subscriber_count`, `hold_store_lock`);
   - the store name in `StartError` texts and `Debug` is now
     `STORE_PREFIX` / `STORE_DEBUG`, which is `"sqlite"` /
     `"SqliteStore { .. }"` in `gotoes-sqlite` and `"memorystore"` /
     `"MemoryStore { .. }"` in the memory store, so each text is still
     compared exactly;
   - `erase_expired(...).expect("a run")` moved into the sqlite fixture.

   The memory-store test edits are the same kind of mechanical change. One
   more: `super::expired(&event, at)` became `event.metadata.is_expired(at)`.
   The removed private `expired` only called `is_expired`, and both stores'
   reads still filter with `is_expired` (`gotoes-memorystore/src/query.rs:86`,
   `gotoes-sqlite/src/query.rs:139`). Every memory-store test module is now
   compiled into `gotoes-sqlite`, so the sqlite store runs every
   memory-store test file and keeps no edited copy of its own.

2. **The two tests that moved to `gotoes-localstore/src/lifecycle/tests.rs`
   are there, and nothing they checked is lost.**
   - `given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick`
     makes the same five `next_due` assertions. The interval is now named
     `INTERVAL`, the same constant `gotoes::expired_erasure::INTERVAL` that
     both stores had imported under the name `EXPIRED_ERASURE_INTERVAL`.
   - `given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing` is
     now `given_a_run_waking_as_the_lifecycle_is_closed_then_it_runs_nothing`.
     It keeps the same steps: the test holds the lifecycle lock, advances
     the clock, sets `Phase::Closed`, takes the task, and checks that the
     loop ends within a deadline and that no run happened. The test used to
     check that a real store still held `["expired"]`. It now runs on a fake
     store and checks that `erase_expired` was never called. The phase check
     this test covers is in `run_if_started` in the shared crate, so the
     assertion is the same. One difference: the test used to run on both
     stores and now runs once, on the fake. What stays store-specific (that
     `close` and the loop use the same lifecycle lock, and that a run erases)
     is still covered on each store by
     `given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed`
     and the erasure-loop tests in each store's lifecycle tests. I do not
     count this as weakened. The deadline is now 5 s (the shared crate's
     own) instead of the fixture's 1 s.

3. **The shared crate's own tests cover what moved:**
   - append: sequences, owner, references, a retry and a conflict against a
     stored event, duplicates within a batch, a failed key lookup, the last
     sequence, a refusal at a position;
   - error: texts and sources;
   - lifecycle: phases, start refusals, the interval schedule, close, the
     close race, the end of the loop when the store is dropped;
   - live: registration, which streams are woken, `close_all`, keeping the
     last waker, removal on drop;
   - stream: a refused query, a historical read, a snapshot, the start
     reported, a live read with online flags, a limit, a failed read, a
     closed stream.

   The same cases also still run on each store through the store tests.

4. **Ported tests name their Go test.** The ported tests in the memory-store
   files kept their `// Go: Test...` comments, and so the sqlite store's
   runs of those files keep them. The two sqlite copies that were removed
   had the same comments. The new `gotoes-localstore` tests are unit tests
   of the moved machinery, not ports of Go tests. Most of them cite the Go
   function they cover. Eleven have no comment, for example
   `given_registrations_when_each_is_dropped_then_only_its_own_is_removed`
   and `given_two_starts_then_started_compares_by_what_it_reports`. This is
   allowed because they are not ported tests, but see finding 5.

5. **Blocking, and older than LS1: the five tests of Go's
   `internal/store/lifecycle_test.go` are not named by any Rust test, and
   no `MAPPING.md` row records the parts with no Rust form.** LS1 ports
   `internal/store/lifecycle.go` (`Lifecycle`) into `gotoes-localstore`,
   and its tests cite that file, so these Go tests now belong to this
   crate. They were not named at cd6d916 either, so LS1 lost nothing here.
   Most of their behaviour is checked by `gotoes-localstore` tests that do
   not name them (table below). Three parts have no Rust test and no row:
   - `Close` returns the first error from closing a stream, and a second
     `Close` returns nil;
   - calling `Untrack` twice does nothing;
   - `Startable()` reports "already started".

   Either the closest `gotoes-localstore` tests should name these Go tests,
   or `MAPPING.md` should get a row for the Go constructs with no Rust form
   (`Close`'s error, `io.Closer` tracking, `Startable`).

6. **Tests that assert behaviour no Go test or Go source supports.** All of
   them cover Rust-only behaviour that existed before LS1 and has rows in
   `MAPPING.md` (the `gotoes_localstore::Error` and `StartError` rows):
   - `given_no_runtime_when_started_then_it_is_refused_and_the_lifecycle_is_new`
     (`StartError::NoRuntime`);
   - `given_the_last_sequence_assigned_then_a_further_event_is_refused`
     (`SequencesExhausted`; Go's sequences wrap);
   - `given_a_live_read_with_a_limit_then_it_ends_after_that_many_events`
     (live limit);
   - `given_a_failed_lookup_then_the_store_s_failure_is_returned` and
     `given_a_live_read_whose_read_fails_then_the_failure_is_yielded_and_the_next_poll_reads_again`
     (`Error::Store(E)`, from the SQLite store, slice SQ1).

   None of them is new behaviour. This finding does not block.

### Go tests and their status at 6eef7d0

"both stores" means the test is in a memory-store file that `gotoes-sqlite`
also compiles with `#[path]`.

| Go test | Status | Rust test |
|---|---|---|
| subscription_test.go TestCloseRemovesTheSubscriptionFromThePublisherSet | ported (both stores) | memorystore `live/tests.rs` (named) |
| subscription_test.go TestPublisherSignalsOnlyTheSubscribersWhoseStreamWouldReturnTheEvent | ported (both stores) | memorystore `live/tests.rs` (named); also localstore `given_waiting_streams_when_events_are_appended_then_only_those_that_select_one_are_woken` |
| subscription_test.go TestSignalWithAPendingSignalReturnsAtOnce | not applicable | MAPPING.md row for `subscription_test.go` (no channel; wakes go through `Waker`) |
| live_stream_test.go TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestLiveStreamNextAfterCloseReturnsStreamClosedEvenWithEventsUnread | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased | ported (both stores) | memorystore `live/tests.rs` (named) |
| live_stream_test.go TestLiveStreamReturnsTheCreationContextErrorBeforeDeliveringUnreadEvents | not applicable | MAPPING.md row for `RunStreamLifecycleContract`, "the context cases of `live_stream_test.go`" |
| live_stream_test.go TestLiveStreamReturnsTheNextContextErrorBeforeDeliveringUnreadEvents | not applicable | same row |
| live_stream_test.go TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail | ported (both stores) | memorystore `live/tests.rs` (named) |
| store_lifecycle_test.go TestStoreLifecycleContract | ported (both stores) | `tests/contracts.rs` in each store crate (named) |
| stream_lifecycle_test.go TestStreamLifecycleContract | not applicable | MAPPING.md row for `RunStreamLifecycleContract` (no Rust form) |
| batch_test.go TestAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences | ported (both stores) | `append/batch_tests.rs` `given_an_empty_batch_when_appended_then_it_returns_no_sequences` |
| batch_test.go TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged | ported (both stores) | `append/batch_tests.rs` `given_a_later_event_that_is_refused_when_appended_then_nothing_is_stored_and_sequences_are_unchanged` |
| batch_test.go TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing | ported (both stores) | `append/batch_tests.rs` (named) |
| batch_test.go TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing | ported (both stores) | `append/batch_tests.rs` (named) |
| batch_test.go TestAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence | ported (both stores) | `append/batch_tests.rs` (named) |
| batch_test.go TestAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_ThenStoresEquivalentEvents | ported (both stores) | `append/batch_tests.rs` (named) |
| idempotency_conflict_test.go TestMemoryAppend_GivenAnIdenticalEventKeyAndContent_WhenRetried_ThenReturnsTheOriginalSequenceAndKeepsOneEvent | ported (both stores) | `append/idempotency_tests.rs` (named) |
| idempotency_conflict_test.go TestMemoryAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_WhenRetried_ThenKeepsTheOriginalOrigin | ported (both stores) | `append/idempotency_tests.rs` (named) |
| idempotency_conflict_test.go TestMemoryAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal | ported (both stores) | `append/idempotency_tests.rs` (named) |
| idempotency_conflict_test.go TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch | ported (both stores) | `append/idempotency_tests.rs` (named) |
| erase_expired_test.go TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved | ported (both stores) | `erasure/expired_tests.rs` (named); the sqlite store now runs the memory store's file, not its own copy |
| erase_expired_test.go TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain | ported (both stores) | `erasure/expired_tests.rs` (named) |
| erase_expired_test.go TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder | ported (both stores) | `erasure/expired_tests.rs` (named) |
| erase_expired_sweep_test.go TestErasureLoop_GivenAnEventExpiredPastTheMargin_WhenAMinutePassesAfterStart_ThenItIsRemoved | ported (both stores) | memorystore `lifecycle/tests.rs` `given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` |
| erase_expired_sweep_test.go TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsRemoved | ported (both stores) | memorystore `lifecycle/tests.rs` `given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed` |
| internal/store/lifecycle_test.go TestLifecycle_GivenANewLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsNotStarted | behaviour covered, Go test not named (finding 5) | localstore `given_each_phase_then_a_live_query_is_refused_unless_started`; the stores' `given_no_runtime_when_started_then_it_is_refused_and_the_store_is_not_started` |
| internal/store/lifecycle_test.go TestLifecycle_GivenAClosedLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsClosedAndNotClosedByClose | partly covered, Go test not named; "a second Close returns no error" has no row (finding 5) | localstore `given_each_phase_then_a_live_query_is_refused_unless_started`, `given_a_new_lifecycle_when_closed_twice_then_it_is_closed` |
| internal/store/lifecycle_test.go TestLifecycle_GivenTrackedStreams_WhenClosed_ThenEachIsClosedOnceAndTheFirstErrorIsReturned | missing in part: "the first close error is returned" has no Rust test and no row (finding 5) | each stream is closed: localstore `given_waiting_streams_when_all_are_closed_then_each_is_woken_and_yields_stream_closed` |
| internal/store/lifecycle_test.go TestLifecycle_GivenAnUntrackedStream_WhenClosed_ThenItIsNotClosed | behaviour covered, Go test not named; "Untrack twice" has no row (finding 5) | localstore `given_registrations_when_each_is_dropped_then_only_its_own_is_removed`, `given_a_live_stream_when_it_is_dropped_then_its_registration_is_removed` |
| internal/store/lifecycle_test.go TestLifecycle_GivenAStartedLifecycle_WhenStartedAgain_ThenTheErrorNamesTheState | behaviour covered, Go test not named; `Startable` has no row (finding 5) | localstore `given_a_started_and_then_a_closed_lifecycle_when_started_again_then_the_state_is_named`, `given_each_refused_start_then_its_text_is_the_stores_without_its_name`; the stores' `given_each_state_when_started_or_closed_then_go_s_transitions_hold` |

### What the verdict rests on

LS1 itself lost no test and no assertion in either store, and its moves are
faithful (findings 1 to 3). The verdict is `fail` only because of finding 5.
That gap is older than LS1, but it is in the Go test file of the `Lifecycle`
this slice moves into `gotoes-localstore`: three parts of it have neither a
Rust test nor a `MAPPING.md` row, and none of its five tests is named by a
Rust test. A row for the Go constructs with no Rust form, plus Go-test
comments on the localstore tests that cover the rest, would make this a
pass.
