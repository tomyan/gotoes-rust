Commit: cba1aa8b270c13523c0b9e9b28de250aa9bd40a1
Verdict: fail

# Fidelity review, slice TK1

Base 760c806; Go reference /home/user/gotoes at d9c89c7. Kit paths are under
`crates/gotoes-testkit/src/`. Every contract suite is run by
`crates/gotoes-testkit/tests/memory_store.rs` and
`crates/gotoes-memorystore/tests/contracts.rs`. Both pass at the reviewed commit
(`cargo test -p gotoes-testkit -p gotoes-memorystore --test contracts --test memory_store`).

The fail has one cause: Go's time-erasure case checks the not-found error's
sequence exactly, and the kit only checks that the sequence's digits appear
somewhere in the error text (see "Weakened" below). The 81c7fb8 deletions
also lose some assertions beyond Go. They are listed in the last section and
do not count towards the verdict.

## timeprovider

| Go test / case | Status | Rust |
|---|---|---|
| TestRealProvider | ported | `crates/gotoes/tests/clock.rs` `given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time` |
| TestVirtualProvider (initial, Advance 30m, Set) | ported | `clock/tests.rs` `given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time` |
| TestMockPendingTimers... "no timers" | ported | `clock/tests.rs` `given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted` (table `made_cases`) |
| ... "one pending timer" | ported | same table |
| ... "timer due at once never pends" | ported | same table (`sleep(ZERO)`) |
| ... "stopped timer" | ported | same table (drop is Stop; MAPPING row `Mock.PendingTimers()` / `ManualSleep`) |
| ... "fired timer" | ported | same table (`moved_cases`) |
| ... "fired then reset timer" | ported | same table (a new sleep is Reset; MAPPING row `Mock.PendingTimers()`) |
| ... "reset while pending counts once" | ported | same table |
| TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock | ported | `clock/tests.rs` `given_the_clock_advanced_on_one_thread_while_another_makes_polls_and_drops_sleeps_then_both_finish` (50 rounds, 200 per side, 5 s per round; the sleep is polled then dropped because there is no Reset, per the MAPPING row) |

## start_position_contract.go (`contract/start_position.rs`, `start_time.rs`, `start_race.rs`)

| Go case | Status | Rust |
|---|---|---|
| authorised events, no selector, scope from the beginning | ported | `from_the_beginning` |
| sequence boundary, since that sequence | ported | `after_a_sequence` |
| live from now, later event delivered once | ported | `live_from_now` (the 300 ms check also fails on an error or an end of stream) |
| concurrent appends around query setup (20 iterations) | ported | `live_from_now_racing_appends` / `start_race::race_once`, `check_seen` |
| historical from now, empty | ported | `historical_from_now` |
| LatestN window retained | ported | `live_latest_window` |
| live LatestN, appended before first Next | ported | `live_latest_then_appends` |
| live FromLatestSchemaType, appended before first Next | ported | `live_latest_schema_type_then_appends` |
| lower and upper bounds, inclusive upper | ported | `upper_bound` |
| FromTime boundary inclusive (+09:00) | ported | `start_time::from_a_time` (the clock is moved 2 ms where Go sleeps) |
| FromTime live hand-off (-07:00) | ported | `start_time::live_from_a_time` |
| FromInterval, only current window (100 ms / 150 ms) | ported | `start_time::within_an_interval` |
| FromInterval live, cut-off does not slide | ported | `start_time::live_within_an_interval` |
| "Given X and Y ... start selectors are rejected", 10 pair cases | not applicable | MAPPING row `testutil.RunStartPositionContract`: `Start` holds one selector (decision 17) |
| "Given LatestN and X ... rejected", 5 cases | not applicable | same row |

## from_latest_schema_type_contract.go (`contract/latest_schema.rs`)

| Go case | Status | Rust |
|---|---|---|
| one scope with a boundary | ported | `boundary_and_tail` |
| scope without a boundary | ported | `no_boundary` |
| another owner, no boundary | ported | `other_owner_no_boundary` |
| another owner after the boundary | ported | `other_owner_after_boundary` |
| scopes with different boundaries | ported | `a_boundary_for_each_branch` |
| overlapping branches | ported | `overlapping_branches` |
| boundary type absent from tail filter | ported | `boundary_type_not_in_the_filter` |
| live rewind, delivered exactly once | ported | `live_rewind` |
| FromLatestSchemaType and SinceSequence / FromTime / FromInterval / LatestN rejected (4) | not applicable | MAPPING row `testutil.RunFromLatestSchemaTypeContract` |

## time_erasure_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| expired event at a non-UTC offset hidden by sequence and query | **weakened** | `assert_time_erasure`. Go: `require.Equal(t, seq, notFound.Sequence)`, an exact check of the sequence. Kit: kind `EventNotFound` and `error.to_string().contains(&seq.to_string())`. On a new store `seq` is 1, so any text with a "1" in it passes, including a not-found for sequence 10, 11 or 21. The MAPPING row approves "its sequence in the text", but the check as written is a looser comparison than Go's. A whole-token match of the number would keep to the approved row (split the text on non-digits and require a token equal to `seq`, or append events first so that `seq` is not a single digit and match `" {seq} "`). The other option is a sequence accessor on `StoreError`, which needs a MAPPING row. The memory store's own exact check survives only for UTC expiry (`query/tests.rs` `given_an_expired_event_when_read_by_sequence_then_it_is_not_found`). |

## reserved_key_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| AddEvent x {watermark, system} | ported | `assert_reserved_keys` / `reserved` (both of Go's text substrings, the `ReservedKey` kind, nothing written) |
| AddEventBatch x {watermark, system} | ported | same |
| AppendEventFromSnapshot x {watermark, system} | ported | same |

## snapshot_append_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| append to the snapshot's scope completes before the builder returns | ported | `assert_snapshot_append` (2 s bound, builder result Ok) |

## seq_ref_encoding_contract.go + seq_ref_random.go (`contract/seq_ref.rs`, `seq_ref_random.rs`)

| Go case | Status | Rust |
|---|---|---|
| hides a reference by `json:"-"` tag | not applicable | MAPPING row `testutil.RunSeqRefEncodingContract` (founder decision 34, slice A2c) |
| hides a reference by MarshalJSON | not applicable | same row |
| marker's digits in another field | not applicable to the kit | same row; kept in `crates/gotoes-memorystore/src/append/seq_ref_tests.rs` `given_a_marker_whose_digits_are_in_another_field_when_appended_then_it_is_refused...` |
| shown reference reads back with first's sequence | ported | `shown` (exact JSON) |
| embedded reference reads back | ported | `embedded` (exact JSON) |
| batch appended twice is an identical retry at seqs[0] | ported | `batch_retried` (kind plus `existing_seq`) |
| repeated key, same payload: duplicate at 0 | ported | `repeat_kinds` / `repeated` |
| repeated key, different payload: conflict {0, payload differs} | ported | same |
| repeated key, literal equal to reference as written: duplicate at 0 | ported | same |
| repeated key, literal equal to the sequence it would take: conflict | ported | same |
| long random batch, every reference reads back | ported, with a recorded difference | `random_batch`. The markers come from the store, not the seed; MAPPING row `RunSeqRefEncodingContract` records this and sends it to the founder. The seeded-marker form is kept in `gotoes-memorystore/src/append/random_seq_ref_tests.rs`. |

## store_lifecycle_contract.go + store_lifecycle_cases.go (`contract/lifecycle.rs`, `lifecycle_close.rs`)

| Go case | Status | Rust |
|---|---|---|
| unstarted, live {plain, SinceSequence, LatestN, FromNow, FromTime, FromLatestSchemaType}: ErrStoreNotStarted (6) | ported | `refused_before_start` over `live_selectors` (adds `Interval`; `AfterSeq(1)` for Go's `SinceSequence: 0`) |
| closed, live x the same 6: ErrStoreClosed | ported | `refused_after_close` |
| started store delivers appended events | ported | `delivered_while_started` |
| unstarted, invalid options: Next reports the options | not applicable | MAPPING row `testutil.RunStoreLifecycleContract` (no option is invalid, slice M2) |
| blocked Next woken by close within the wake bound, next read too | ported | `blocked_read_woken` (both reads within 1 s; Go allows 5 s for the second) |
| idle stream with unread events: ErrStreamClosed | ported | `idle_stream_ended` |
| several streams, one closed by its reader | ported (reader-closed stream left out) | `every_stream_ended`; the dropped stream cannot be read, as the MAPPING row records |
| unstarted: append and historical read work | ported | `historical_without_start` |
| closed: append and historical read work | ported | `historical_after_close` |
| Start again: error naming "already started" | ported | `started_twice` |
| Start after Close: error naming "closed" | ported | `started_after_close` |
| Close again returns nil | ported | `closed_twice` (Rust's close returns nothing; it checks that live reads are still refused) |
| unstarted Close, live reads ErrStoreClosed | ported | `closed_unstarted` |

## behind_consumer_contract.go (`contract/behind.rs`)

| Go case | Status | Rust |
|---|---|---|
| stopped reading past the bound, delivers all once and the next append | ported | `stopped_reading` |
| catching up while more is appended and evicted | ported | `catching_up_while_evicted` |
| SinceSequence below the buffer's oldest entry | ported | `since_below_the_buffer` |
| SinceSequence at the table/buffer boundary (offsets -2, -1, 0) | ported | `since_at_the_boundary` |

## stream_ordering_* (`contract/ordering.rs`)

| Go case | Status | Rust |
|---|---|---|
| live LatestN burst of more than N, in order | ported | `latest_then_burst` (Go's `DisableNotifications` has no Rust form; MAPPING row) |
| many non-matching between matching, within 1 s each | ported | `filtered_over_many` |
| more than one page, historical, each once in order | ported | `more_than_a_page` |
| resume with SinceSequence while an append is in flight (commit / rollback) | not applicable | MAPPING row `RunStreamOrderingContract` (`SequenceControl`; slice E3) |
| append in flight at a page boundary | not applicable | same |
| rolled-back sequence at a page boundary | not applicable | same |
| gap marker never returned | not applicable | same |
| live, append in flight below a committed event, commits (each mode) | not applicable | same |
| live, the same, rolls back (each mode) | not applicable | same |
| FromNow without notifications, earlier commits after later | not applicable | same |
| gap filler took the writer's sequence | not applicable | same |
| filtered, non-matching append in flight | not applicable | same |
| concurrent readers on one in-flight sequence; reader waiting inside Next | not applicable | same |
| partial progress below a held sequence | not applicable | same |

## stream_lifecycle_*, payload_*, external_registry_*

| Go | Status | Rust |
|---|---|---|
| RunStreamLifecycleContract (12 cases), RunPayloadDecodeContract (4), RunPayloadIsolationContract (5), RunExternalRegistryContract (1) | not applicable | MAPPING row `testutil.RunStreamLifecycleContract, RunPayloadDecodeContract, ...`: no Rust form |

## Rust tests with no Go test

None asserts store behaviour that Go's sources do not support. Each is backed
by a MAPPING row of Area T or tests the kit itself:
- `clock/tests.rs`: set earlier or same stays put (Go's `Set` only moves forward); set ahead moves the instant; `DEFAULT_START` and default instant; a clone shares the clock; a sleep is woken once at its end; two sleeps, only the first is woken; a zero sleep is ready at once; `requested_sleeps` order; `Debug` forms; `with_start_instant`. These come from the MAPPING rows for `ManualClock`, `requested_sleeps` and `with_start_instant`, or from Go's `Advance`/`NewTimer(0)`.
- `crates/gotoes/tests/clock.rs`: the system clock's instant, sleep, `Default`/`Debug`, and the clock through `&`, `Arc` and `Arc<dyn Clock>`. These were moved unchanged from `src/clock/tests.rs`; only the manual clock is new.
- `contract/fault_tests.rs`, `faulty_tests.rs`, `faulty_stream_tests.rs`: each case fails on a store that breaks what it checks. These are tests of the kit.
- `contract/seq_ref_random_tests.rs`, `support_tests.rs`: the generator and the checks.
- `tests/memory_store.rs` `given_a_runtime_of_one_thread_then_the_start_position_suite_fails_at_once`: from the MAPPING shape note.

The backoff tests moved from `crates/gotoes/src/backoff/tests.rs` to
`crates/gotoes/tests/backoff.rs` keep every test name and assertion. The only
change is `requested()` to `requested_sleeps()`.

## The 81c7fb8 deletions from gotoes-memorystore compared with the kit

The commit deleted 46 tests. Each one's Go case is covered by a kit case listed
above. These copies asserted no more than the kit does: the latest-schema
historical cases (7), the historical start cases (from the beginning, after a
sequence, historical from now, upper bound, FromTime, FromInterval), the live
start cases (window, LatestN then appends, latest schema type then appends,
live FromTime, live interval, live rewind), shown and embedded references, the
repeat cases (the copies compared the store's `Error` value; the kit compares
`kind()`, `existing_seq()` and `conflict_reason()`, which carry the same
information), reserved keys (alone, batch, snapshot), the behind-consumer
cases, the LatestN burst, the 250-event page, the filtered case (the kit adds
Go's 1 s bound), started-store delivery and live from now (the kit waits 300 ms
where the copy polled once).

The kit asserts less than the deleted copy in the places below. None of them
is in Go's contract, so they do not change the verdict. Each is a loss to
`gotoes-memorystore`'s own tests:

1. Lifecycle refusals (`lifecycle/tests.rs`
   `given_an_unstarted_or_a_closed_store_when_a_live_read_is_made_with_each_start...`,
   `query/tests.rs` `given_an_unstarted_store_when_a_live_query_is_read_with_each_start...`).
   The copies compared `Error::StoreNotStarted` and `Error::StoreClosed`, and the
   texts "store not started" and "store closed". The kit compares
   `StoreErrorKind` only. "store not started" is still checked in
   `error/tests.rs`. "store closed" is no longer asserted anywhere in the crate.
2. Close (`given_live_streams_with_unread_events_and_one_dropped...`). The copy
   checked that the store's subscriber list is empty after close
   (`store.shared().subscribers().len() == 0`), read twice from each stream, and
   compared the text "stream closed". The kit reads once per stream, by kind, in
   `every_stream_ended` and `idle_stream_ended`. "stream closed" is no longer
   asserted in the crate, and nothing checks the subscriber list any more.
3. Transitions (`given_each_state_when_started_or_closed_then_go_s_transitions_hold`).
   The copy compared `StartError::AlreadyStarted` and `StartError::Closed`
   exactly, with their full texts. It also checked that a store closed without
   being started then refuses `start()` with `StartError::Closed`. The kit
   checks Go's substrings only. The `AlreadyStarted` text survives in the doc
   test in `src/lifecycle.rs`. The text "memorystore: store closed; a closed
   store cannot be started" and the closed-unstarted-then-start refusal are no
   longer asserted. `lifecycle/tests.rs:236` covers only a store that was
   started before it was closed.
4. Historical read after close (`given_a_closed_store_when_events_are_appended_and_read_historically...`).
   The copy checked the IDs read and the ID of the event read by sequence. The
   kit checks sequences only, as Go does.
5. Time erasure (`given_an_expired_event_written_in_another_zone...`). The copy
   compared `Err(Error::EventNotFound { seq })` exactly. The kit compares the
   kind and checks the text by substring (see "Weakened" above).
6. Batch retried (`given_a_batch_with_a_reference_appended_twice...`). The copy
   also checked that the store still holds exactly 2 events after the refused
   retry. The kit does not check this.
7. Snapshot append (`given_a_snapshot_builder_running_when_another_writer_appends...`).
   The copy checked that the snapshot held the one earlier event, that the
   append returned `Ok(seq(3))`, and that the stored order was
   `["before", "during", "built"]`. The kit checks only that the append made
   during the build finished within 2 s and that the build returned `Ok`, as
   Go does. The snapshot's contents are still covered by `traits/tests.rs`
   `given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events`.
   The result sequence and the stored order are not.
8. Racing appends from now (`given_appends_racing_the_making_of_a_live_read_from_now...`).
   The copy required the delivered list to be exactly `[after]` or
   `[racing, after]`, which also checks the order. The kit counts deliveries
   (before 0, racing at most 1, after 1, nothing from earlier iterations), as
   Go does, and does not check the order.
