Commit: 240a1dd29f0493119cc481618c6d3639241096da
Verdict: pass

# Slice E9 fidelity review, round 3

## Round 3: 19c4c6b to 240a1dd

`git diff 19c4c6b 240a1dd` changes one code file: 4631d03 adds a test to `reader_step_tests.rs`. The rest is TIDY.md items 7 and 8 and review reports. The working tree's HEAD, e842ebe, differs from 240a1dd only in TIDY.md and `reviews/E9/adversary.md`.

| Go case | Status | Rust test |
|---|---|---|
| `runPartialProgressCases`, live mode, in the state Go reaches with `DisableNotifications`: one advance over two committed rows, a held sequence and a committed row above it | ported (additional) | `reader_step_tests.rs::given_rows_below_a_held_sequence_when_the_reader_advances_then_it_takes_them_before_it_waits` |

The new test checks two things, both supported by Go:
- **The rows below come first.** The reader's buffer and watermark must take the two rows below the held sequence within 1 s, while that sequence is still held. This is the reader-level side of Go's assertion that `first` and `second` are delivered before the reader waits (`requireNextWithin`, `orderingWindow`).
- **The advance ends past the hole.** Once the held append rolls back, the advance ends with the watermark at 4, past the rolled-back sequence. Go's gap fill does the same: `runConcurrentOrderingCases` and the gap-marker cases.

The test takes nothing away from the live port in `ordering_tests.rs`, which round 2 accepted. It asserts no behaviour beyond Go's. TIDY items 7 and 8 describe it and the fixture checks accurately.

`timeout 300 cargo nextest run -p gotoes-postgres -E 'test(/reader_step_tests::/) | test(/kit_tests::/) | test(/live_tests::ordering_tests::/)'` at HEAD e842ebe, whose code is 240a1dd's: 43 tests run, 43 passed.

Sections 1 to 5 below are round 2's review at 19c4c6b. All of it still holds at 240a1dd.

## Round 2 (at 19c4c6b)

Base c3e09e3a2dcb93fcfb60e00239cc92394bca5c12; Go reference /home/user/gotoes at d9c89c7.

Round 1, at 1f9062f, failed: five `TestStreamOrderingContract` cases had no Rust test. This round reviews `git diff 1f9062f 19c4c6b`:
- 25f692e changes `RunningClock`'s comment and how the served factory finds its stores.
- 2ee63f3 ports the five missing cases.
- 19c4c6b updates the records (MAPPING.md and TIDY.md).

`timeout 300 cargo nextest run -p gotoes-postgres -E 'test(/kit_tests::/) | test(/live_tests::ordering_tests::/)'` at 19c4c6b: 26 tests run, 26 passed. That is the 10 embedded kit runs, the 7 served kit runs and the 9 live ordering tests, 4 of them new.

## 1. Go runs on PostgreSQL and their Rust runs

| Go test (file) | Factory or run | Status | Rust test or reason |
|---|---|---|---|
| `TestAddEvent` (`internal/testutil/eventstore_test.go`) | `PostgresStoreFactory` | ported | `kit_tests.rs::given_the_tests_of_every_store_then_the_store_keeps_them` (`all_stores::two_appends`) |
| `TestIdempotency` | `PostgresStoreFactory` | ported | same test (`identical_retry`) |
| `TestQueryEvents` | `PostgresStoreFactory` | ported | same test (`namespace_query`) |
| `TestQueryWithFilters` | `PostgresStoreFactory` | ported | same test (`aggregate_type_query`) |
| `TestWaitForSequence` | `PostgresStoreFactory` | ported | same test (`waits`), on `RunningClock` (TIDY "2026-12-10, slice E9" item 3) |
| `TestStreaming` | `PostgresStoreFactory` | ported | same test (`streamed`). It asserts more than Go: all three events in order, where Go wants at least one. This is the kit's port and predates E9 |
| `TestExample_NewStyle` (`example_migration_test.go`) | `PostgresStoreFactory` | ported | same test (`example`) |
| the seven above | `PostgresClientServerFactory` | ported | `served_kit_tests.rs::given_the_tests_of_every_store_then_the_served_store_keeps_them` |
| `TestExample_OldStyle`, `TestExample_Specific` | memory store factories only | not applicable | Neither runs on PostgreSQL |
| `TestStartPositionContract` (`start_position_test.go`, `FromNowAfterReaderPosition`) | embedded | ported | `kit_tests.rs::given_the_start_position_contract_then_the_store_keeps_it` (`NOW_START = AfterReaderPosition`) |
| `TestTimeErasureContract` | embedded | ported | `kit_tests.rs::given_the_time_erasure_contract_then_the_store_keeps_it` |
| `TestFromLatestSchemaTypeContract` | embedded | ported | `kit_tests.rs::given_the_latest_schema_type_contract_then_the_store_keeps_it` |
| `TestApplySchema_GivenARealisticScope...` (`from_latest_schema_type_test.go`) | embedded, not a suite | ported before E9 | MAPPING "Go's tests" row (line 656) |
| `TestReservedKeyContract` (`stream_ordering_test.go`) | embedded | ported | `kit_tests.rs::given_the_reserved_key_contract_then_the_store_keeps_it` |
| `TestSnapshotAppendContract` (`stream_ordering_test.go`) | embedded | ported | `kit_tests.rs::given_the_snapshot_append_contract_then_the_store_keeps_it` |
| `TestSeqRefEncodingContract` | embedded | ported | `kit_tests.rs::given_the_seq_ref_encoding_contract_then_the_store_keeps_it` |
| `TestStoreLifecycleContract` | embedded | ported | `kit_tests.rs::given_the_store_lifecycle_contract_then_the_store_keeps_it` |
| `TestBehindConsumerContract` | embedded | ported | `kit_tests.rs::given_the_behind_consumer_contract_then_the_store_keeps_it` |
| `TestStreamOrderingContract` | embedded | ported | the kit's `assert_stream_ordering` plus `gotoes-postgres`'s ports, case by case in section 3 |
| `TestStreamLifecycleContract` (`stream_lifecycle_test.go`) | embedded | not applicable | MAPPING rows `RunStreamLifecycleContract` (line 259) and area T (line 1209): no Rust form |
| `TestPayloadIsolationContract`, `TestPayloadDecodeContract`, `TestExternalRegistryContract` (`payload_isolation_test.go`) | embedded | not applicable | MAPPING line 231 and line 1209: the store decodes nothing |

Go runs only `RunWithAllStores` through `PostgresClientServerFactory` and no contract suite. The served suites in `served_kit_tests.rs` are therefore extra runs of Go's contracts. The served suites Rust leaves out (start position, behind-consumer, stream ordering) lose nothing that Go has, and the reasons are in TIDY "2026-12-10, slice E9" items 1 and 2.

25f692e makes two changes. First, the served factory now holds each store weakly and finds it by the client's base URL, where before it kept one current store. Second, it rewords `RunningClock`'s comment. Neither changes what any case calls or asserts. The served kit runs still pass.

## 2. The removal in `read_tests/contract_tests.rs`

| Go case | Status | Rust test |
|---|---|---|
| `runHistoricalOrderingCases`, "Given more events than one page, when queried historically, then every event is returned once in sequence order" | ported, nothing lost | `gotoes-testkit` `contract/ordering.rs::more_than_a_page`, run on the store by `kit_tests.rs::given_the_stream_ordering_contract_then_the_store_keeps_it` |

The kit's case and the removed test match:
- **Inputs.** The same 250 events, `page-0` to `page-249`, and the same unfiltered historical read with default `QueryOptions`.
- **Expected result.** The same exact, ordered equality of IDs.
- **Code path.** `PostgresStore::query_events` delegates to the same core `Store` and `OrderedReader`, with `READ_BATCH_SIZE` 100, so both read three pages.
- **Deadlines.** The kit adds a deadline per item.

All the other cases of `contract_tests.rs` are kept.

## 3. `TestStreamOrderingContract` case by case

| Go case (`internal/testutil/stream_ordering_*_cases.go`) | Status | Rust test |
|---|---|---|
| live: an append in flight below a committed event, both delivered (with notifications and with polling) | ported | `live_tests/ordering_tests.rs::given_an_append_in_flight_below_a_committed_event_*` (once; MAPPING line 924) |
| live: an append in flight that rolls back (both modes) | ported | `ordering_tests.rs::given_an_append_in_flight_that_rolls_back_*` |
| live: FromNow without notifications, the earlier event commits after the later one | ported | `ordering_tests.rs::given_a_stream_from_now_*` |
| live: a gap filler took the writer's sequence | ported | `append_tests/retry_tests.rs` (E3; MAPPING line 924) |
| `runLatestNOrderingCases` | ported | kit `latest_then_burst` |
| filtered: a non-matching append in flight below a matching event | ported | `ordering_tests.rs::given_a_non_matching_append_in_flight_below_a_matching_event_*` |
| filtered: many non-matching events, within 1 s each | ported | kit `filtered_over_many` |
| historical: more than one page | ported | kit `more_than_a_page` |
| historical: an append in flight at a page boundary | ported | `contract_tests.rs::given_an_append_in_flight_at_a_page_boundary_*` |
| historical: a rolled-back sequence at a page boundary | ported | `contract_tests.rs::given_a_rolled_back_sequence_at_a_page_boundary_*` |
| gap marker read every way | ported | `contract_tests.rs::given_a_gap_marker_when_read_every_way_but_live_*` |
| partial progress, historical | ported | `contract_tests.rs::given_events_below_a_held_sequence_*` |
| concurrent readers, historical | ported | `contract_tests.rs::given_four_readers_waiting_on_one_sequence_*` |
| `runResumeOrderingCases`, "... when the earlier append commits ..." | ported (new) | `ordering_tests.rs::given_a_stream_resumed_after_a_sequence_while_an_append_below_a_committed_event_is_in_flight_then_it_delivers_in_order` (the `commits = true` pass) |
| `runResumeOrderingCases`, "... when the earlier append rolls back ..." | ported (new) | same test (the `commits = false` pass) |
| `runConcurrentOrderingCases`, the live readers: several readers on one in-flight sequence, which rolls back | ported (new) | `ordering_tests.rs::given_four_live_readers_waiting_on_one_sequence_when_it_rolls_back_then_each_delivers_the_later_event` |
| `runConcurrentOrderingCases`, "Given a live reader already waiting inside Next ..." | ported (new) | `ordering_tests.rs::given_a_live_reader_waiting_when_a_later_event_notifies_while_an_earlier_one_is_in_flight_then_the_earlier_comes_first` |
| `runPartialProgressCases`, live mode | ported (new) | `ordering_tests.rs::given_events_below_a_held_sequence_then_a_live_reader_delivers_them_before_it_waits` |

Each new port compared with Go:
- **Resume.** The steps match Go's. Append `first`, then read it on a live stream and close that stream. Hold `held`, then append `later`. Open a stream at `Start::AfterSeq(first)`, which is Go's `SinceSequence: &first`. Check that nothing is delivered within 300 ms; Go's `requireNothingDelivered` uses `orderingWindow`, and `quiet` uses `WINDOW`, also 300 ms. Then commit and expect `held`, then `later`; or roll back and expect `later`. IDs and sequences are compared exactly, as Go's `requireNext` compares them. `quiet` refuses an error item as well as an event, while Go accepts an error, so this check is no looser.
- **Live concurrent readers.** The steps match Go's. Append `first`, hold `rolled-back`, append `later`. Open four live streams (Go's `concurrentReaders` is 4), each read for 2 items on its own task. Sleep 300 ms (`orderingWindow`), roll back, and require `["first","later"]` from each reader.
- **Reader inside Next.** The steps match Go's. Append `first` and read it. Spawn a read of 2 items, then sleep 150 ms (Go's `livePollWindow`). Hold `held`, append `later`, sleep 150 ms again and commit. Require `["held","later"]`.
- **Live partial progress.** The steps match Go's. Append `first` and `second`, hold `held`, append `later`, then open a live stream from the beginning. `first` and `second` must each arrive within 300 ms (Go's `requireNextWithin(..., orderingWindow)`). Nothing more may arrive while `held` is held. Then commit and expect `held`, then `later`.
- **Deadlines.** Every read that must deliver has a per-item deadline of 1 s (`DELIVERY`), where Go allows 5 s (`deliveryDeadline`, or one 5 s context per reader in `readIDs`). That is stricter than Go, not looser.
- **Notifications.** Go runs the live concurrent and live partial-progress modes with `DisableNotifications`. Rust runs them with notifications, because the option has no Rust form. This is recorded in MAPPING line 57 (`QueryOptions.DisableNotifications`, left out), line 260 and the updated line 886, and in TIDY "2026-12-10, slice E9" item 7. The other live cases in this file are handled the same way (line 924).
- **Aggregate IDs.** The held event's aggregate is `delivery-1`, where Go uses `a`. No case filters, so this does not affect what is read.

## 4. Rust assertions that no Go test supports

- `served_kit_tests.rs::given_the_store_lifecycle_contract_then_the_served_store_fails_only_where_the_wire_has_no_stream_closed` uses `should_panic` to assert an exact failure message: a closed store's `StreamClosed` reaches the client as kind `Other`. No Go test runs the lifecycle suite through a server. The behaviour is recorded in TIDY "2026-12-07, slice B5" item 1, and the test follows `gotoes-client`'s `tests/contracts/lifecycle.rs`. It is noted here, not counted as a failure.
- `RunningClock` (`kit_tests.rs`) and the served factory are test infrastructure and assert nothing.

## 5. Records

- MAPPING line 886 now says that the page case runs from the kit and that slice E9 ported the five live cases. This matches the code.
- TIDY "2026-12-10, slice E9" items 3, 4 and 7 match the code. Item 3 describes how `RunningClock`'s sleep can end up to its whole length late, which the code's comment also says. Item 4 describes the served factory's weak holding of stores.

Nothing is missing or weakened.
