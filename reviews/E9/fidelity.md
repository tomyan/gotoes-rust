Commit: 1f9062f2dedd3b38c36695f6e61331a65fa0dffa
Verdict: fail

# Slice E9 fidelity review

Base c3e09e3a2dcb93fcfb60e00239cc92394bca5c12; Go reference /home/user/gotoes at d9c89c7.
`timeout 300 cargo nextest run -p gotoes-postgres -E 'test(/kit_tests::/)'` at the commit: 17 tests run, 17 passed (ten in `kit_tests.rs`, seven in `served_kit_tests.rs`).

The verdict is fail because five cases of Go's `TestStreamOrderingContract` (`postgresstore/stream_ordering_test.go`) have no Rust test and no recorded reason (section 3). Slice E9 did not cause these gaps. They were already missing at the base, left out by the ports of slices E3 and E5 and missed by the E3, E5 and TK1 fidelity reviews. They still fall under the brief's check that "each Go run on PostgreSQL has a Rust run or a recorded reason". Everything slice E9 added or removed is faithful (sections 1 and 2).

## 1. Go runs on PostgreSQL and their Rust runs

| Go test (file) | Factory or run | Status | Rust test or reason |
|---|---|---|---|
| `TestAddEvent` (`internal/testutil/eventstore_test.go`) | `PostgresStoreFactory` | ported | `kit_tests.rs::given_the_tests_of_every_store_then_the_store_keeps_them` (`all_stores::two_appends`) |
| `TestIdempotency` | `PostgresStoreFactory` | ported | same test (`identical_retry`) |
| `TestQueryEvents` | `PostgresStoreFactory` | ported | same test (`namespace_query`) |
| `TestQueryWithFilters` | `PostgresStoreFactory` | ported | same test (`aggregate_type_query`) |
| `TestWaitForSequence` | `PostgresStoreFactory` | ported | same test (`waits`); it passes because of `RunningClock` (TIDY "2026-12-10, slice E9" item 3) |
| `TestStreaming` | `PostgresStoreFactory` | ported | same test (`streamed`). It asserts more than Go: all three events in order, where Go wants at least one. This is the kit's port and predates E9 |
| `TestExample_NewStyle` (`example_migration_test.go`) | `PostgresStoreFactory` | ported | same test (`example`) |
| the seven above | `PostgresClientServerFactory` | ported | `served_kit_tests.rs::given_the_tests_of_every_store_then_the_served_store_keeps_them` (a `gotoes-client` client of a `gotoes-server` over a new PostgreSQL store, as Go's `eventclient` over `httptest` `eventserver`) |
| `TestExample_OldStyle`, `TestExample_Specific` | memory store factories only | not applicable | Neither runs on PostgreSQL. Not this slice's |
| `TestStartPositionContract` (`start_position_test.go`, `FromNowAfterReaderPosition`) | embedded | ported | `kit_tests.rs::given_the_start_position_contract_then_the_store_keeps_it` (`NOW_START = AfterReaderPosition`) |
| `TestTimeErasureContract` (`start_position_test.go`) | embedded | ported | `kit_tests.rs::given_the_time_erasure_contract_then_the_store_keeps_it` |
| `TestFromLatestSchemaTypeContract` | embedded | ported | `kit_tests.rs::given_the_latest_schema_type_contract_then_the_store_keeps_it` |
| `TestApplySchema_GivenARealisticScope...` (`from_latest_schema_type_test.go`) | embedded, not a suite | ported before E9 | MAPPING row "Go's tests" (line 656), slice E1/E3 |
| `TestReservedKeyContract` (`stream_ordering_test.go`) | embedded | ported | `kit_tests.rs::given_the_reserved_key_contract_then_the_store_keeps_it` |
| `TestSnapshotAppendContract` (`stream_ordering_test.go`) | embedded | ported | `kit_tests.rs::given_the_snapshot_append_contract_then_the_store_keeps_it` |
| `TestSeqRefEncodingContract` | embedded | ported | `kit_tests.rs::given_the_seq_ref_encoding_contract_then_the_store_keeps_it` |
| `TestStoreLifecycleContract` | embedded | ported | `kit_tests.rs::given_the_store_lifecycle_contract_then_the_store_keeps_it` |
| `TestBehindConsumerContract` | embedded | ported | `kit_tests.rs::given_the_behind_consumer_contract_then_the_store_keeps_it` |
| `TestStreamOrderingContract`, the cases that need no `SequenceControl` | embedded | ported | `kit_tests.rs::given_the_stream_ordering_contract_then_the_store_keeps_it` |
| `TestStreamOrderingContract`, the `SequenceControl` cases | embedded | see section 3 | `read_tests/contract_tests.rs`, `live_tests/ordering_tests.rs`; five cases missing |
| `TestStreamLifecycleContract` (`stream_lifecycle_test.go`) | embedded | not applicable | MAPPING rows `RunStreamLifecycleContract` (line 259) and area T (line 1209): no Rust form |
| `TestPayloadIsolationContract`, `TestPayloadDecodeContract`, `TestExternalRegistryContract` (`payload_isolation_test.go`) | embedded | not applicable | MAPPING line 231 and line 1209: the store decodes nothing, so there is no Rust form |

Go runs no contract suite through `PostgresClientServerFactory`; it runs only `RunWithAllStores` there. The extra served runs in `served_kit_tests.rs` (time erasure, latest schema type, reserved keys, sequence reference, snapshot append, lifecycle up to its first close case) apply Go's contracts to one more store. They add no behaviour that Go lacks, apart from the item in section 4. Leaving the served start-position, behind-consumer and stream-ordering suites out costs nothing that Go has, because Go does not run them there either. The reasons are recorded in TIDY.md "2026-12-10, slice E9" items 1 and 2.

## 2. The removal in `read_tests/contract_tests.rs`

| Go case | Status | Rust test |
|---|---|---|
| `runHistoricalOrderingCases`, "Given more events than one page, when queried historically, then every event is returned once in sequence order" | ported, nothing lost | `gotoes-testkit` `contract/ordering.rs::more_than_a_page`, run on the store by `kit_tests.rs::given_the_stream_ordering_contract_then_the_store_keeps_it` |

Comparison of the removed test with the kit's case:
- **Inputs.** Both append 250 events with the IDs `page-0` to `page-249` to a new table, then make a historical read with no filters and default `QueryOptions`.
- **Expected result.** Both check that the IDs read are exactly the 250 appended IDs, in order. The removed test used `assert_eq!` and the kit uses `same`, which is the same equality.
- **Code path.** The removed test read through the core `Store` (`ReadTable`, `query_events`). The kit reads through `PostgresStore::query_events`, which delegates to that same core (`postgres_store.rs:218`). Both go through `OrderedReader` with `READ_BATCH_SIZE = 100`, so both cover three pages.
- **Deadlines and errors.** Both fail on a read error. The kit also has a per-item deadline (`DEADLINE`), where the removed test had one for the whole read (`READ_DEADLINE`).

So the kit's case checks the same behaviour, with the same inputs and the same expected result, on the same store.

All the other cases of `contract_tests.rs` are kept: the append in flight at a page boundary, the rolled-back sequence at a page boundary, the gap marker, partial progress (historical) and concurrent readers (historical). The kit has none of them.

## 3. `TestStreamOrderingContract` case by case

| Go case (`internal/testutil/stream_ordering_*_cases.go`) | Status | Rust test or reason |
|---|---|---|
| live: an append in flight below a committed event, both delivered (with notifications and with polling) | ported | `live_tests/ordering_tests.rs::given_an_append_in_flight_below_a_committed_event_*` (run once; MAPPING line 924) |
| live: an append in flight that rolls back (both modes) | ported | `ordering_tests.rs::given_an_append_in_flight_that_rolls_back_*` |
| live: FromNow without notifications, the earlier event commits after the later one | ported | `ordering_tests.rs::given_a_stream_from_now_*` |
| live: a gap filler took the writer's sequence | ported | `append_tests/retry_tests.rs` (E3; MAPPING line 924) |
| `runLatestNOrderingCases`: LatestN followed by a burst of more than N | ported | kit `latest_then_burst` |
| filtered: a non-matching append in flight below a matching event | ported | `ordering_tests.rs::given_a_non_matching_append_in_flight_below_a_matching_event_*` |
| filtered: many non-matching events, within 1 s each | ported | kit `filtered_over_many` |
| historical: more than one page | ported | kit `more_than_a_page` (section 2) |
| historical: an append in flight at a page boundary | ported | `contract_tests.rs::given_an_append_in_flight_at_a_page_boundary_*` |
| historical: a rolled-back sequence at a page boundary | ported | `contract_tests.rs::given_a_rolled_back_sequence_at_a_page_boundary_*` |
| gap marker read every way | ported | `contract_tests.rs::given_a_gap_marker_when_read_every_way_but_live_*` (live is E5's) |
| partial progress, historical | ported | `contract_tests.rs::given_events_below_a_held_sequence_*` |
| concurrent readers, historical | ported | `contract_tests.rs::given_four_readers_waiting_on_one_sequence_*` |
| `runResumeOrderingCases`: "Given a consumer resumes with SinceSequence while an append below a committed event is in flight, when the earlier append commits, ..." | **missing** | No Rust test and no MAPPING row. MAPPING line 1208 says that slice E3 ports the `SequenceControl` cases in `gotoes-postgres`, but neither E3 nor E5 ported this one |
| `runResumeOrderingCases`, "... when the earlier append rolls back, ..." | **missing** | same |
| `runConcurrentOrderingCases`, the "live" readers: four live streams waiting on one in-flight sequence, which then rolls back | **missing** | Only the historical mode is ported (MAPPING line 886 lists only "the historical ... concurrent readers"). No row records why the live mode is left out. Each reader has its own stream, so the "several goroutines on one `Next`" reason in line 259 does not apply |
| `runConcurrentOrderingCases`, "Given a live reader already waiting inside Next, when a later event commits and notifies while an earlier one is in flight, then the reader delivers the earlier one first" | **missing** | No Rust test and no row. One reader on its own task, so it has a Rust form |
| `runPartialProgressCases`, "live" mode | **missing** | Only the historical mode is ported (MAPPING line 886). No row covers the live mode |

The fix belongs in `gotoes-postgres` beside `live_tests/ordering_tests.rs`: port these five cases (a `Start::AfterSeq` resume, a `Delivery::Live` version of the partial-progress and concurrent-readers cases, and a reader task that is already pending when the held append and the later append are made). The other choice is to record a MAPPING row giving a reason for each one that is not ported.

## 4. Rust assertions that no Go test supports

- `served_kit_tests.rs::given_the_store_lifecycle_contract_then_the_served_store_fails_only_where_the_wire_has_no_stream_closed` uses `should_panic` to assert a failure with an exact message: the closed store's `StreamClosed` reaches the client as `Other`. No Go test runs the lifecycle suite through a server. The behaviour is recorded (TIDY.md "2026-12-07, slice B5" item 1), and the test follows `gotoes-client`'s `tests/contracts/lifecycle.rs`. It is noted here, not counted as a failure.
- `RunningClock` (`kit_tests.rs`) is test infrastructure and asserts nothing.

## 5. Records (no effect on the verdict)

- MAPPING.md line 886 still lists "the page" as "ported on the store". Since E9 it runs from the kit (`kit_tests.rs`), not from `contract_tests.rs`. That is still on the store, but the row could name where.
- MAPPING rows (lines 887, 1208 and the area T rows) and TIDY.md "2026-12-10, slice E9" items 1 to 6 match what the code does: 10 embedded runs, 7 served runs, 1 duplicate removed, and the start-position, behind-consumer and stream-ordering suites not run through the server, each with its reason.
