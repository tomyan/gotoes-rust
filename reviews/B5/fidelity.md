Commit: 9222bba80b860c6c02dbaf6995025bd43f2409f7
Verdict: pass

# Slice B5: fidelity review, round 2

Base `4937d00`, reviewed `9222bba` (branch `slice-B5`). Round 1 reviewed `5f67c5e` and failed. This round checks the whole slice again and reads `git diff 5f67c5e 9222bba` in full. Go reference `/home/user/gotoes` at `d9c89c7`. `PROTOCOL.md` from gotoes-meta branch `ccr-db1906cb-kak5qg` (`fa21491`).

I ran `cargo test -p gotoes-client --test contracts -p gotoes-server --test protocol` with a timeout at `9222bba`: the contracts run passed 16 of 16 (one more than round 1, the new wait test) and the protocol run 34 of 34, including the two `#[should_panic]` records.

The verdict is pass: no Go test is missing or weakened. Round 1's one gap (the memory-store form of `TestWaitForSequence`) is closed. F2, F4, F5 and F6 are resolved. F1 and F3 remain as deliberate records, each in `TIDY.md` for the founder.

## Go tests under `RunWithAllStores` (`internal/testutil/eventstore_test.go`, `example_migration_test.go`)

Go runs each test on two stores, `memory` and `memory-client-server`. The PostgreSQL pair is skipped unless `DATABASE_URL` is set; `MAPPING.md` records it as phase E step 9.

| # | Go test | Store | Status | Rust test / reason |
|---|---|---|---|---|
| 1 | `TestWaitForSequence` | memory, memory-client-server | ported (round 1: missing for memory; resolved) | `all_stores.rs` `given_an_appended_sequence_on_every_store_then_its_wait_returns_and_a_later_one_fails`, on `memory()` and `remote()`. Same key (`wait-test`, `test`, `test-1`). The wait for the appended sequence must return `Ok`. The wait for `seq + 1000` is bounded at 100 ms, Go's `context.WithTimeout`, and must not return `Ok`: either the store refuses it or the deadline passes, which matches Go's `require.Error`, since a deadline that passes in Go is itself an error. The B5 row now lists `TestWaitForSequence` among the tests run on both stores. |
| 2 | `TestWaitForSequence` | memory-client-server, also | ported (slice B4) | `gotoes-server` `tests/reads/read.rs` `given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails`. Unchanged. |
| 3 | `TestAddEvent` | both | ported | `given_two_appends_on_every_store_then_the_second_sequence_is_above_the_first`. Same IDs, namespace, aggregates and data. `seq > 0` holds because a `Seq` is never 0, and second > first is asserted. |
| 4 | `TestIdempotency` | both | ported | `given_an_identical_retry_on_every_store_then_it_reports_the_first_sequence`. Like Go, it accepts either success with the first sequence or typed `EventAlreadyExists`. The error branch checks `exists.seq == first` and `existing_seq() == first`, which is Go's `eventErr.Sequence == seq1`. Go's `seq2 == seq1` beside the error has no form, since a `Result` returns no value beside an `Err`. |
| 5 | `TestQueryEvents` | both | ported | `given_five_events_of_a_namespace_on_every_store_then_a_query_returns_them_in_order`. Asserts the exact ordered ID list (which covers length 5) and the namespace of each; a stream error fails the test. |
| 6 | `TestQueryWithFilters` | both | ported | `given_two_aggregate_types_on_every_store_then_a_filter_returns_only_one`. Asserts length 3 and aggregate type `order` for each. |
| 7 | `TestStreaming` | both | ported (stronger) | `given_a_live_stream_on_every_store_then_events_appended_after_it_opened_are_delivered`. Go wants at least one of the three events; the port wants all three, in append order. Go source supports this (an ordered live stream from the beginning). The client's `query_events` returns only once the start frame has been read, so the appends come after the open. |
| 8 | `TestExample_NewStyle` | both | ported | `given_the_example_event_on_every_store_then_it_is_appended`. Same key and JSON. `seq > 0` holds by `Seq`. |
| 9 | `TestExample_OldStyle` | memory only, typed payload | not applicable | B5 row: "a typed payload on the memory store alone ... check nothing over the client". |
| 10 | `TestExample_Specific` | `RunWithStore`, empty bodies | not applicable | B5 row ("empty bodies"). `RunWithStore` itself: Area T row "`StartedMemoryStore`, `MemoryStoreFactory`, `RunWithAllStores`, `RunWithStore` ... none". |

Go's `RawEventPayload` has no Rust form (Area A, payload typing, cited in the B5 row). The tests use `Payload` types with the same schema types and JSON.

## `internal/testutil/harness.go`

| Go | Status | Rust |
|---|---|---|
| `MemoryClientServerFactory` | ported | `crates/gotoes-client/tests/contracts/remote.rs` `Remote`, unchanged since round 1. |
| `MemoryStoreFactory` | ported | `all_stores.rs` `memory()`. |
| `PostgresStoreFactory`, `PostgresClientServerFactory`, `AllFactories`, `canUsePostgres`, `RunWithAllStores`, `RunWithStore` | not applicable | Area T row "...the client-server factories... none". The PostgreSQL pair is phase E step 9. |

## Contract suites on the client

Go runs none of these on a client-server store. Each Go case's port is the kit's (Area T) and is not re-audited here. These files are unchanged since round 1, except one comment in `lifecycle.rs`.

| Go contract | Status | Rust test (`crates/gotoes-client/tests/contracts/`) |
|---|---|---|
| `RunStartPositionContract` | ported | `suites.rs` `given_the_start_position_contract_then_the_client_keeps_it` |
| `RunTimeErasureContract` | ported | `suites.rs` `given_the_time_erasure_contract_then_the_client_keeps_it` |
| `RunFromLatestSchemaTypeContract` | ported | `suites.rs` `given_the_latest_schema_type_contract_then_the_client_keeps_it` |
| `RunReservedKeyContract` | ported | `suites.rs` `given_the_reserved_key_contract_then_the_client_keeps_it` |
| `RunSeqRefEncodingContract` | ported | `suites.rs` `given_the_seq_ref_encoding_contract_then_the_client_keeps_it` |
| `RunSnapshotAppendContract` | ported | `suites.rs` `given_the_snapshot_append_contract_then_the_client_keeps_it` |
| `RunBehindConsumerContract` | ported | `suites.rs` `given_the_behind_consumer_contract_then_the_client_keeps_it` (all four cases) |
| `RunStreamOrderingContract` | ported (kit's scope) | `suites.rs` `given_the_stream_ordering_contract_then_the_client_keeps_it`. The cases that need `SequenceControl` are left out of the kit itself (Area T), not by this slice. |
| `RunStoreLifecycleContract` | recorded; Go runs it on no client | `lifecycle.rs` `given_the_store_lifecycle_contract_then_the_client_fails_only_where_the_wire_has_no_stream_closed` (`#[should_panic]` with the whole message). See F1. |
| `RunStreamLifecycleContract`, `RunPayloadDecodeContract`, `RunPayloadIsolationContract`, `RunExternalRegistryContract` | not applicable | Area T row "...`RunStreamLifecycleContract`, `RunPayloadDecodeContract`, `RunPayloadIsolationContract`, `RunExternalRegistryContract`, `ExternalRegistry` ... none". |

## The client's own ports (`tests/client/reserved_key.rs`, `snapshot.rs`)

Against `4937d00`, only doc comments changed; neither file changed between `5f67c5e` and `9222bba`. No assertion, input or test was added, removed or changed. Status: still ported, unweakened.

## Protocol suite (`crates/gotoes-server/tests/protocol/`)

There are no Go tests for this suite. I rechecked every assertion against `PROTOCOL.md` and the Go source at `9222bba`, including the round 2 changes:

- **Field checks.** Each defined field is compared on its own.
  - `event_object` compares each defined `metadata` field. It also checks that `erasure` is absent, that `origin.actor` is `""` and that `origin.agent` is absent: sections 3 and 8, and Go's `event.Origin` tags.
  - `query_lines` requires the last line to have `done: true` and no `event`.
  - `nothing_stored` counts lines; `query_lines` has already checked that the last line is the end line.
  - `Content-Type` is read by its media type.
- **Strictness in the stream `query`.** `named_in_the_query` refuses an undefined field and `7.0`, `1e0` and `-0`, naming the field. Section 7's `query` is section 6's object, so section 2's strictness applies to it.
- **No `query` at all.** This check was removed because section 7 does not say what the request gets. It is recorded in TIDY B5 item 7.
- **Heartbeat.** It must come within three stated intervals plus 500 ms (section 7's rule for a client, plus a margin the code explains). This is tighter than round 1's margin of 5 s, and still supported.

No check now asserts something that neither `PROTOCOL.md` nor the Go source supports, apart from the two deliberate records F1 and F3.

## Round 1 findings and their resolution

| Finding (round 1, at `5f67c5e`) | Resolution at `9222bba` |
|---|---|
| Gap: `TestWaitForSequence` on the memory store was neither ported nor recorded | **Resolved.** `all_stores.rs` `waits` runs on the memory store and the client, and the B5 row lists the test (row 1 above). |
| F1: `lifecycle.rs` asserts that the client yields `Other` where Go's contract wants `StreamClosed` | **Open, by design.** It is a deliberate record, not a port. Go runs no contract on a client, so no Go check is lost. It waits on the founder's answer to TIDY "2026-12-07, slice B5" item 1, and the comment now cites the item number. |
| F2: exact sets of response fields (`event_object`, `event_lines`, `assert_event`'s length), against section 2's "a server may add response fields" | **Resolved.** Only defined fields are compared: per field in `event_object`; the `["event"]` key check is removed from `event_lines`; `assert_event` finds `id`, `event` and `data` by name, each once, and ignores other lines. The protocol row in `MAPPING.md` states the rule. |
| F3: `batches.rs` `given_a_batch_refused_with_409_then_the_rust_server_leaves_out_the_position` asserts that the Rust server breaks section 5 | **Open, by design.** It is a deliberate record (TIDY B5 item 3, B1 item 5), to be turned round when the position is sent. |
| F4: `any_refusal` required a non-empty `message` | **Resolved.** It now checks only that `message` is a string. |
| F5: `other_methods` required status 400 or above for a method a path does not serve | **Resolved.** It checks the error body only when the status is 400 or above; the comment cites TIDY "2026-12-05, slice B1" item 7. |
| F6: the frame parser required `name: value` with one space | **Resolved.** It reads fields in the event stream format: the name up to the first colon, the value after it less one leading space, and a line with no colon as a name with an empty value. |
| Recorded weakening: `reads.rs` `waits` accepts any refusal where section 9 says 408 | Unchanged and still recorded (TIDY B5 item 4; MAPPING B5 protocol row). It is weaker than `PROTOCOL.md`, but no Go test is involved. |
