Commit: 5f67c5e5722751599969ac3adfbd671bcf1af40d
Verdict: fail

# Slice B5: fidelity review

Base `4937d00`, reviewed `5f67c5e` (branch `slice-B5`). Go reference `/home/user/gotoes` at `d9c89c7`. `PROTOCOL.md` from gotoes-meta branch `ccr-db1906cb-kak5qg` (`fa21491`).

I ran `cargo test -p gotoes-client --test contracts -p gotoes-server --test protocol` with a timeout. The contracts run passed 15 of 15 and the protocol run 34 of 34, including the two `#[should_panic]` records.

The verdict is fail for one reason: the memory-store form of `TestWaitForSequence` is not ported, and no `MAPPING.md` row accounts for it (row 1 below). Nothing else is missing or weakened.

## Go tests under `RunWithAllStores` (`internal/testutil/eventstore_test.go`, `example_migration_test.go`)

Go runs each test on two stores, `memory` and `memory-client-server`. The PostgreSQL pair is skipped unless `DATABASE_URL` is set; `MAPPING.md` records it as phase E step 9.

| # | Go test | Store | Status | Rust test / reason |
|---|---|---|---|---|
| 1 | `TestWaitForSequence` | memory | **missing** | `all_stores.rs` has no wait test. The B5 row (MAPPING "The contract suites over HTTP...", 4th row) names only the client-server form, as slice B4's, and says nothing about the memory form. The nearest test is `gotoes-memorystore` `src/traits/tests.rs` `given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused`, a port of `TestStore_WaitForSequence`. It does the same thing (waits for an appended sequence and gets Ok, then waits for an unassigned one and is refused), but it asks for `seq(2)`, where Go asks for `seq+1000` under a 100 ms deadline. It is not recorded as this test's port. Fix: add a `wait` body to `all_stores.rs` for `memory()` (append, wait Ok, wait `seq+1000` errors), or have the row name the memorystore test as the memory form's port. |
| 2 | `TestWaitForSequence` | memory-client-server | ported (slice B4) | `gotoes-server` `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails`: wait Ok, then `seq+1000` with a 100 ms wait timeout fails. The test is the same and the text check is stronger. |
| 3 | `TestAddEvent` | memory, memory-client-server | ported | `all_stores.rs` `given_two_appends_on_every_store_then_the_second_sequence_is_above_the_first`. Same IDs, namespace, aggregates and data. `seq > 0` holds because a `Seq` is never 0, and second > first is asserted. |
| 4 | `TestIdempotency` | both | ported | `given_an_identical_retry_on_every_store_then_it_reports_the_first_sequence`. Like Go, it accepts either success with the first sequence or typed `EventAlreadyExists`. The error branch checks `exists.seq == first` and `existing_seq() == first`, which is Go's `eventErr.Sequence == seq1`. Go's extra `seq2 == seq1` has no form, since a `Result` returns no value beside the error. |
| 5 | `TestQueryEvents` | both | ported | `given_five_events_of_a_namespace_on_every_store_then_a_query_returns_them_in_order`. Same five events. Asserts the exact ordered ID list (which covers length 5) and the namespace of each. A stream error fails the test, as Go's `require.NoError` does. |
| 6 | `TestQueryWithFilters` | both | ported | `given_two_aggregate_types_on_every_store_then_a_filter_returns_only_one`. Same three orders and three customers in `filter-test`. Asserts length 3 and aggregate type `order` for each. |
| 7 | `TestStreaming` | both | ported (stronger) | `given_a_live_stream_on_every_store_then_events_appended_after_it_opened_are_delivered`. Live from the beginning (Go: `Stream`, `SinceSequence` 0), three appends after the open, 2 s per item. Go wants at least one event; the port wants all three, in append order. Go source supports this (an ordered live stream from the beginning; the live-start rule in `d9c89c7`'s merge). Go's 50 ms and 10 ms sleeps are dropped. The client's `query_events` returns only once the start frame has been read, so the appends do come after the open. |
| 8 | `TestExample_NewStyle` | both | ported | `given_the_example_event_on_every_store_then_it_is_appended`. Same key and JSON. `seq > 0` holds by `Seq`. |
| 9 | `TestExample_OldStyle` | memory only, typed payload, not under `RunWithAllStores` | not applicable | B5 row: "a typed payload on the memory store alone ... check nothing over the client". Typed appends on the memory store are tested throughout `gotoes-memorystore`. |
| 10 | `TestExample_Specific` | `RunWithStore` with empty bodies | not applicable | B5 row: "(empty bodies) check nothing". `RunWithStore` itself: Area T row "`StartedMemoryStore`, `MemoryStoreFactory`, `RunWithAllStores`, `RunWithStore` ... none". |

`TestEvent` and `ExampleEvent` are payload types, not tests. Go's `RawEventPayload` has no Rust form (Area A, payload typing, cited in the B5 row). The port uses `Payload` types with the same schema types and JSON.

## `internal/testutil/harness.go`

| Go | Status | Rust |
|---|---|---|
| `MemoryClientServerFactory` | ported | `crates/gotoes-client/tests/contracts/remote.rs` `Remote` (`StoreFactory`, `LifecycleFactory`): a started memory store per case, served on loopback, with a default-settings client, as in Go. `NOW_START = AfterNewest` is the memory store's, because the server opens a live stream on that store. |
| `MemoryStoreFactory` | ported | `all_stores.rs` `memory()`, a started memory store. |
| `PostgresStoreFactory`, `PostgresClientServerFactory`, `AllFactories`, `canUsePostgres`, `RunWithAllStores`, `RunWithStore` | not applicable | Area T row "...`RunWithAllStores`, `RunWithStore`, `AllFactories`, the client-server factories... none". The PostgreSQL pair is phase E step 9. |

## Contract suites on the client

Go runs none of these on a client-server store. Each Go case's port is the kit's (Area T) and is not re-audited here. What I checked is that the client runs every suite with a Rust form, whole, with nothing skipped for the client.

| Go contract | Status | Rust test (`crates/gotoes-client/tests/contracts/`) |
|---|---|---|
| `RunStartPositionContract` | ported | `suites.rs` `given_the_start_position_contract_then_the_client_keeps_it` |
| `RunTimeErasureContract` | ported | `suites.rs` `given_the_time_erasure_contract_then_the_client_keeps_it` |
| `RunFromLatestSchemaTypeContract` | ported | `suites.rs` `given_the_latest_schema_type_contract_then_the_client_keeps_it` |
| `RunReservedKeyContract` | ported | `suites.rs` `given_the_reserved_key_contract_then_the_client_keeps_it` |
| `RunSeqRefEncodingContract` | ported | `suites.rs` `given_the_seq_ref_encoding_contract_then_the_client_keeps_it` |
| `RunSnapshotAppendContract` | ported | `suites.rs` `given_the_snapshot_append_contract_then_the_client_keeps_it` |
| `RunBehindConsumerContract` | ported | `suites.rs` `given_the_behind_consumer_contract_then_the_client_keeps_it`. All four cases run; `Buffer::Unbuffered` changes only how the kit waits on a buffer, and drops no case. |
| `RunStreamOrderingContract` | ported (kit's scope) | `suites.rs` `given_the_stream_ordering_contract_then_the_client_keeps_it`, running all three kit cases. The cases that need `SequenceControl` are left out of the kit itself (Area T), not by this slice. |
| `RunStoreLifecycleContract` | recorded, Go runs it on no client | `lifecycle.rs` `given_the_store_lifecycle_contract_then_the_client_fails_only_where_the_wire_has_no_stream_closed` (`#[should_panic]` with the whole message). The cases before the first close case pass on the client; the rest do not run. Go never runs this suite on a client-server store, so no Go check is lost, and the memory store still runs it whole. Recorded in MAPPING (B5 row 3) and TIDY "2026-12-07, slice B5" item 1. See finding F1. |
| `RunStreamLifecycleContract`, `RunPayloadDecodeContract`, `RunPayloadIsolationContract`, `RunExternalRegistryContract` | not applicable | Area T row "`testutil.RunStreamLifecycleContract`, `RunPayloadDecodeContract`, `RunPayloadIsolationContract`, `RunExternalRegistryContract`, `ExternalRegistry` ... none" (and Area M's row for the payload contracts). |

## The client's own ports (`tests/client/reserved_key.rs`, `snapshot.rs`)

The only change between `4937d00` and `5f67c5e` is to doc comments: they now point to the kit's run in `tests/contracts/suites.rs` and say what these tests check that the kit's run cannot. No assertion, input or test was added, removed or changed. Status: unchanged, still ported.

## Protocol suite (`crates/gotoes-server/tests/protocol/`)

There are no Go tests for this suite. I checked every assertion against `PROTOCOL.md` and the Go source. Most assertions have a sentence in `PROTOCOL.md` behind them; the exceptions are F2 to F6.

- Sections 2, 4, 5, 6, 7 and 9 are well supported: undefined, repeated and `null` fields; `7.0`, `1e0` and `-0`; UTC times; the `EqualJSON` retries; the reason texts; `reserved_key` only for `system` with `system` or `watermark`; the sequence-reference rules and their order; validation before idempotency; sequence 0 for a repeat inside a batch; a reference never being an identical retry; the filter table; the options; the NDJSON end line; the SSE headers, start frame, `gotoes.stream_end`, `Last-Event-ID` and heartbeat; event by sequence; health.
- Go source supports the refusal of `from_primary` and `at_least_sequence` on a live query as `invalid_query_options`: `internal/store/query_options.go:39-44` puts it in `ValidateQueryOptions`.
- Origin `{"actor": ""}` with `agent` left out matches Go's `event.Origin` JSON tags (`internal/event/event.go:16-19`).

## Findings: Rust checks that assert more than Go or `PROTOCOL.md` supports

None of these is a lost or weakened Go test, so none sets the verdict. F2 should be fixed before the suite is pointed at another server.

- **F1. `lifecycle.rs` asserts behaviour that Go's contract contradicts.** The `#[should_panic]` passes only while the client yields `Other` where Go's `RunStoreLifecycleContract` wants `ErrStreamClosed`. It is a deliberate record of a gap, not a port, and is recorded in MAPPING and in TIDY B5 item 1 for the founder. The founder's answer to item 1 has to be reflected here.
- **F2. Exact field sets in responses go against `PROTOCOL.md` section 2.** Section 2 says "a server may add response fields". Three checks fail on a server that adds one:
  - `events.rs` `event_object`: `assert_eq!(keys, ["data", "metadata"])` and `assert_eq!(metadata, want)`, a whole-object equality on `metadata`;
  - `queries.rs` `event_lines`: `assert_eq!(keys, ["event"])`;
  - `streams.rs` `assert_event`: `got.len() == 3` (less clear, since a frame's lines are not JSON response fields).

  Section 8 ("the JSON that Go's `event.Event` encodes to") supports these fields being present with these values, but not the absence of others. Since the suite is meant to be pointed at other servers (TIDY B5 item 2), check the defined fields and ignore the rest.
- **F3. `batches.rs` `given_a_batch_refused_with_409_then_the_rust_server_leaves_out_the_position` (`#[should_panic]`) asserts that the Rust server breaks section 5.** Section 5 requires `position` on a batch's 409. This is a deliberate record, in TIDY B5 item 3 and B1 item 5. The `position` rule itself is checked only inside this record.
- **F4. Minor: `refusals.rs` `any_refusal` requires a non-empty `message`.** Section 10 says only that `message` is for people. Go's errors always have text, so this is safe for Go, but `PROTOCOL.md` does not state it.
- **F5. Minor: `conventions.rs` `other_methods` requires status 400 or above for a method a known path does not serve.** `PROTOCOL.md` defines no answer for that case. Section 10 does support the body and the status-by-kind once the status is 400 or above, which rules out a bare 405.
- **F6. Minor: `streams.rs` `parse` requires `name: value` with exactly one space.** Server-Sent Events also allow `name:value`. `PROTOCOL.md`'s examples use the space but no sentence requires it.

Weaker than `PROTOCOL.md`, by a recorded choice: `reads.rs` `waits` accepts any refusal for an expired wait where section 9 says 408 `wait_timeout`. The memory store refuses the wait at once, as Go's memorystore does (TIDY B5 item 4; MAPPING B5 row 6).
