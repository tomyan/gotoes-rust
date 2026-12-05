Commit: abd87e8a794f9136ec6ff78c05f6458904b12ff9
Verdict: fail

# Fidelity review, slice K2 (`gotoes-client`, the streams and the store traits), confirm pass

Base `ad52644`. Go reference `gotoesdev/gotoes` at `d9c89c7`; protocol reference `PROTOCOL.md` at gotoes-meta `fa21491`. The first review was of `8496193` (fail: F1, F2, F3). This pass reviews `abd87e8`, which addresses those findings. `git diff 8496193 abd87e8 -- crates/gotoes-client` was read in full.

`CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client` at `abd87e8`: 149 tests run, 149 passed, 0 skipped (3.7 s).

## Findings of the first review

- **F1 (resolved).** `query.rs::given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields` now gives the events `delivery-1`..`delivery-3` (`support.rs::event_object_of`) and asserts `metadata.aggregate_id == format!("delivery-{expected}")` for each, in order, as Go does (`client_test.go:96`).
- **F2 (resolved).** `snapshot.rs::given_a_builder_running_then_an_ordinary_append_completes_before_it_returns` ports `RunSnapshotAppendContract`'s only case. From inside the builder, an `add_event` on the same `Client`, to the snapshot's scope (`delivery-1`), must complete within 2 s, Go's `snapshotWaitBound`. The test asserts its sequence (4), the built event's sequence (5) and the order of the requests (query, append, append).
- **F3 (resolved for `AppendEventFromSnapshot`).** `snapshot.rs::given_a_built_event_under_a_reserved_key_then_it_is_refused_and_not_sent` covers both of Go's aggregate types, `system` and `watermark`, with owner and namespace `system`, as Go's `params.Owner, params.Namespace, params.AggregateType`. It asserts `SnapshotError::Store` of kind `ReservedKey`. Its text contains `reserved` and `namespace "system", aggregate type "<type>"`, Go's two `ErrorContains`. Only the query is sent, which is the client's form of "nothing is written".

## New finding at this pass

**F4 (missing and weakened): the other two append paths of `RunReservedKeyContract`, for `Client`.** I missed this in the first review. Go's `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`) is one contract over three append paths, `AddEvent`, `AddEventBatch` and `AppendEventFromSnapshot`, each with both reserved aggregate types. In each case the refusal must name the key and nothing may be written. Slice K2 makes `Client` a `ConsistentSnapshotStore` and moves the batch append onto the trait, with the batch prepared in the client (`EventBatch::prepare`), so all three paths are now the client's. The same reasoning that made F3 a finding applies to the other two:
- `AddEventBatch` cases: **missing.** No `gotoes-client` test sends a batch that holds a reserved-key event. `batch.rs::given_a_batch_a_store_refuses_then_the_refusal_names_the_event_and_nothing_is_sent` refuses a self-reference, not a reserved key. Go's case puts an ordinary event first and the reserved one second, so a client that refused only at position 0, or sent the first event, would not be caught.
- `AddEvent` cases: **weakened.** `append.rs::given_an_event_a_store_refuses_then_it_is_refused_before_sending` covers aggregate type `system` only, with no owner, and asserts kind and nothing sent. It does not cover `watermark`, and it does not assert that the text names the key (`reserved`, `namespace "system", aggregate type "..."`). That test came from K1 and does not cite the contract. MAPPING.md:196 and :226 record the contract as ported for the memory store only.

To fix: port the `AddEvent` and `AddEventBatch` cases for `Client`, for both aggregate types, with Go's text assertions and nothing sent. One table test over the three paths, as Go's, would do. Alternatively, add a MAPPING row saying why they are not applicable. I see no reason they would be: the client refuses before sending, so it shows them.

## Go tests and their status at `abd87e8`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestClient_QueryEvents` (`internal/eventclient/client_test.go`) | ported | `tests/client/query.rs::given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields` (F1 resolved). |
| `TestClient_Streaming` | ported | `tests/client/live.rs::given_a_stream_from_the_beginning_then_an_event_appended_later_is_delivered`. Go's first `Next` (no event, `Online` true) is not applicable: MAPPING.md, K2 row "Go's tests of `internal/eventclient` at `d9c89c7` for streams". |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` (`unsupported_test.go`) | not applicable | Same MAPPING row: section 6 carries the option. `query_request.rs::given_a_historical_read_from_the_primary_at_least_a_sequence_then_both_are_written` checks that it is sent. |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` | not applicable | Same row and the same test. |
| `TestClient_AddEvent`, `TestClient_WaitForSequence`, the two `..._GivenNoHTTPEndpoint_...`, the two `idempotency_test.go` tests | slice K1 | K1's row. No assertion of theirs changed in K2. |
| `memorystore/snapshot_append.go`, `postgresstore/snapshot_append.go:62-90`: builder called once with the snapshot; builder's error unchanged; duplicate's sequence; failed read means no build | ported | `tests/client/snapshot.rs`: `given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended`, `given_a_builder_that_fails_then_its_error_is_returned_and_nothing_is_appended`, `given_an_append_refused_then_it_is_the_stores_error`, `given_a_snapshot_whose_read_fails_then_the_builder_is_not_called`. |
| `TestRouting_GivenAStoreWithAPrimaryAndAReplica_...`, case "AppendEventFromSnapshot, its snapshot read included" | ported (the client's form) | The first `snapshot.rs` test asserts `"from_primary": true`. |
| `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_...` | not applicable | MAPPING.md, K2 row `gotoes.ConsistentSnapshotStore` (the server's append handles it). |
| `TestDeclaredReplica_..._AppendEventFromSnapshot`, `TestSnapshotAppend_GivenABoundedPool_...`, `TestAppendEventFromSnapshot_GivenPgNotifyFails_...`, `..._GivenAStoreOnItsOwnTable_...`, `TestPostgresSnapshotAppend_...`, `projection/rollup_test.go` | not applicable | PostgreSQL and projection constructs with no client form. |
| `RunSnapshotAppendContract`, its one case | ported | `snapshot.rs::given_a_builder_running_then_an_ordinary_append_completes_before_it_returns` (F2 resolved). |
| `RunReservedKeyContract`, `AppendEventFromSnapshot` x {`watermark`, `system`} | ported | `snapshot.rs::given_a_built_event_under_a_reserved_key_then_it_is_refused_and_not_sent` (F3 resolved). |
| `RunReservedKeyContract`, `AddEventBatch` x {`watermark`, `system`} | missing | F4. |
| `RunReservedKeyContract`, `AddEvent` x {`watermark`, `system`} | weakened | F4: `append.rs::given_an_event_a_store_refuses_then_it_is_refused_before_sending` checks `system` only and does not check the text naming the key. |

## Other changes to tests between `8496193` and `abd87e8`

Nothing was removed or loosened:
- `exchange/tests.rs` renames a constant only.
- `lines/tests.rs::given_bytes_left_at_the_end_then_they_are_the_last_line` replaces `..._waits_until_the_end_is_marked`. It now asserts `More` before `end()` and `Line(b"x\r")` after it, where the old test asserted `More` after `end()`. This is a change of behaviour: bytes left when the body ends are its last line. That rule comes from `PROTOCOL.md` and the adversary's finding, not Go, and it adds an assertion.
- The rest are added cases and tests: `query.rs`, `query_request.rs`, `live.rs`, `live_errors.rs`, the new `live_timing.rs`, `frame/tests.rs`, and `connection/tests.rs`. Their basis is `PROTOCOL.md` sections 6 and 7 and the K2 MAPPING rows. None asserts behaviour that no Go source or protocol row supports.

## TIDY.md "2026-12-05, slice K1", item 10

Unchanged since the first review. Both survivors are tests from `37a1ea3`:
- `settings.rs`, the `REFUSED_URLS` row `http://user:p@ss@quotes.internal`, which checks the exact text.
- `read.rs::given_an_event_below_the_sequence_asked_for_then_it_is_a_response_error`.
