Commit: 84961930e14f6e80553ea8b19e19a69671fbffa0
Verdict: fail

# Fidelity review, slice K2 (`gotoes-client`, the streams and the store traits)

Base `ad52644` (`git merge-base 8496193 origin/main`). Go reference `gotoesdev/gotoes` at `d9c89c7`; protocol reference `PROTOCOL.md` at gotoes-meta `fa21491`. `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client` at `8496193`: 136 tests run, 136 passed, 0 skipped (3.1 s).

Go's `internal/eventclient` does not implement `AppendEventFromSnapshot` (`client.go` has `AddEvent`, `AddEventBatch`, `GetEventBySeq`, `QueryEvents`, `WaitForSequence`). The Go tests of the snapshot append are therefore the store tests and the store contracts. They are checked below for the behaviour a client can show.

## Go tests of `internal/eventclient`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestClient_QueryEvents` (`client_test.go`) | weakened | `tests/client/query.rs::given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields`. It reads three events in order and checks seq, namespace, aggregate type, schema type, created, data and state, and that the request is section 6's. Go gives each event its own aggregate ID (`order-0`, `order-1`, `order-2`) and asserts `evt.Metadata.AggregateID` for each, in order (`client_test.go:96`). The Rust test does not assert `aggregate_id`, and its fixture (`support.rs::event_object`) gives every event `delivery-1`. So a client that drops or mixes up aggregate IDs would pass it. Finding F1. |
| `TestClient_Streaming` (`client_test.go`) | ported | `tests/client/live.rs::given_a_stream_from_the_beginning_then_an_event_appended_later_is_delivered`. The event sent after the start frame is delivered with its sequence, and the stream has not ended. This checks more than Go, which asserts nothing if `Next` returns an error. Go's first `Next`, which returns no event with `Online` true, is not applicable: MAPPING.md, K2 row "Go's tests of `internal/eventclient` at `d9c89c7` for streams", gives the reason (a long-poll construct; a remote stream reports `online` false, S6). The Rust test asserts `online` false. |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` (`unsupported_test.go`) | not applicable | Same MAPPING row: section 6 carries `from_primary`. The replacement test `tests/client/query_request.rs::given_a_historical_read_from_the_primary_at_least_a_sequence_then_both_are_written` checks that it is sent (`"from_primary": true`). |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` (`unsupported_test.go`) | not applicable | Same row and the same replacement test (`"at_least_sequence": 3`, alone and with `from_primary`). |
| `TestClient_AddEvent`, `TestClient_WaitForSequence`, `TestClientAddEventBatch_GivenNoHTTPEndpoint_...`, `TestClientGetEventBySeq_GivenNoHTTPEndpoint_...`, and the two tests in `idempotency_test.go` | slice K1 | Covered by K1's row (MAPPING.md, "Go's tests of `internal/eventclient` at `d9c89c7`"). K2 moved these calls to the trait methods (`use gotoes::EventStore`) and changed no assertion in `append.rs`, `read.rs`, `errors.rs` or `retry.rs`. `batch.rs` now builds a `gotoes::EventBatch` instead of a wire `BatchRequest`. It checks the drawn marker's range and that the same marker appears in `data` and `seq_refs`, where it used to check a fixed marker, and it adds two tests. Nothing was loosened. |

## Go tests of `AppendEventFromSnapshot`, and Go source behaviour a client can show

| Go test or source | Status | Rust test / reason |
|---|---|---|
| `memorystore/snapshot_append.go`, `postgresstore/snapshot_append.go:62-90`: the builder is called once with the snapshot's events | ported | `tests/client/snapshot.rs::given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended`. The builder is called once, reads events 3 and 8 with their state, and the built event (`through: 8`) is appended and its sequence returned. |
| same source: the builder's error is returned unchanged | ported | `snapshot.rs::given_a_builder_that_fails_then_its_error_is_returned_and_nothing_is_appended` (`SnapshotError::Build(NoQuotes)`, one request only). |
| same source: an append of a duplicate returns the stored sequence | ported | `snapshot.rs::given_an_append_refused_then_it_is_the_stores_error` (kind `EventAlreadyExists`, `existing_seq() == Some(4)`). |
| `postgresstore/snapshot_append.go`: the snapshot is read before build; a failed read does not call build | ported | `snapshot.rs::given_a_snapshot_whose_read_fails_then_the_builder_is_not_called`. |
| `TestRouting_GivenAStoreWithAPrimaryAndAReplica_...`, case "AppendEventFromSnapshot, its snapshot read included" (`postgresstore/routing_test.go`) | ported (the client's form) | The first `snapshot.rs` test asserts that the query body is `{"options": {"from_primary": true}}` (section 1). |
| `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_WhenAppended_ThenItRebuildsAndSucceeds` (`postgresstore/snapshot_retry_test.go`) | not applicable | MAPPING.md, K2 row `gotoes.ConsistentSnapshotStore`: behind the protocol, the server's append handles this, so the client does not call build again. |
| `TestDeclaredReplica_GivenAWriteMethod_...`, case `AppendEventFromSnapshot` (`postgresstore/replica_writes_test.go`) | not applicable | A declared-replica store is a PostgreSQL construct with no client form. The client's nearest form, a read that fails so the builder is not called, is tested (row above). |
| `TestSnapshotAppend_GivenABoundedPool_...`, `TestAppendEventFromSnapshot_GivenPgNotifyFails_...`, `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_...`, `TestPostgresSnapshotAppend_GivenAScopeAppendBetween...` (`postgresstore`), and the rollup tests in `projection/rollup_test.go` | not applicable | These cover PostgreSQL's pool, notifications and tables, and projection fast-loading. A client cannot show any of them. |
| `TestSnapshotAppendContract` / `RunSnapshotAppendContract` (`internal/testutil/snapshot_append_contract.go`), "Given a snapshot append whose builder is running, when another writer appends to the snapshot's scope, then that append completes before the builder returns" | missing | Go runs this contract on every `ConsistentSnapshotStore`, and `Client` now is one. A client can show it: an `add_event` on the same `Client`, made from inside the builder, completes within a deadline. No `gotoes-client` test does this, and no MAPPING row says why it is left out. MAPPING.md:226 records the port for the memory store only. Finding F2. |
| `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`), the `AppendEventFromSnapshot` cases: "Given an application event under namespace system and aggregate type ..., when appended with AppendEventFromSnapshot, then it is refused naming the key and nothing is written" | missing | The client refuses a reserved key before sending. `append.rs::given_an_event_a_store_refuses_then_it_is_refused_before_sending` checks this for `add_event` only. No test builds a reserved-key event through `append_event_from_snapshot` and checks that it is `SnapshotError::Store` of kind `ReservedKey` and that only the query was sent. No MAPPING row says why not. MAPPING.md:196/226 record the port for the memory store only. Finding F3. |

## TIDY.md "2026-12-05, slice K1", item 10

Both survivors are now tests, from `37a1ea3`, an ancestor of `8496193`. Both are unchanged at `8496193` apart from an import.
- C1: `tests/client/settings.rs`, `REFUSED_URLS` row `http://user:p@ss@quotes.internal`, checked by `given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named`. It checks the reason `UserInformation` and the exact text `base URL http://<user information>@quotes.internal/: ...`, which excludes `ss@`. This matches the TIDY item.
- C2: `tests/client/read.rs::given_an_event_below_the_sequence_asked_for_then_it_is_a_response_error`. `event_by_seq(12347)`, answered with the event at 12346, is `Error::Response` with the exact text ending `the event's sequence is 12346`. This matches the TIDY item.

## Rust tests that assert behaviour no Go test or Go source supports

Go has no client of this protocol. The tests in `query.rs`, `query_request.rs`, `live.rs`, `live_errors.rs` and the unit tests in `src/query/tests.rs`, `src/stream/frame/tests.rs` and `src/stream/lines/tests.rs` check the NDJSON and SSE handling, reconnects, heartbeats, limits, and the filters the wire cannot carry. Their basis is `PROTOCOL.md` sections 6 and 7 and the K2 rows of MAPPING.md (§6, §6 request, §7, the stream, an error after the 200, `UnsupportedQuery`), not Go. I checked each one against those rows and found none that asserts behaviour outside them. `UnsupportedQuery` with kind `NotSupported` follows Go's `ErrNotSupported` in `eventclient/client.go:133-138`, as its row says.

## Findings

- **F1 (weakened).** `TestClient_QueryEvents`: the port does not assert each event's aggregate ID. To fix: give the three events distinct aggregate IDs (for example `delivery-1`..`delivery-3`) and assert `metadata.aggregate_id` for each, in order.
- **F2 (missing).** `RunSnapshotAppendContract`'s case, for `Client`: either port it (an append made from inside the builder completes within a stated deadline), or add a MAPPING row that says why it is not applicable to the client.
- **F3 (missing).** `RunReservedKeyContract`'s `AppendEventFromSnapshot` cases, for `Client`: either port them (a built event under namespace `system` with each reserved aggregate type is `SnapshotError::Store` of kind `ReservedKey`, its text names the key, and only the query is sent), or add a MAPPING row that says why not.
