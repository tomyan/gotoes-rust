Commit: 6929e5fb8d1b64cec3cc1788cc1dfefc91506957
Verdict: pass

# Fidelity review, slice K2 (`gotoes-client`, the streams and the store traits), second confirm pass, re-confirmed on the merges e3a6183 and 6929e5f

Base `ad52644`. Go reference `gotoesdev/gotoes` at `d9c89c7`; protocol reference `PROTOCOL.md` at gotoes-meta `fa21491`. Earlier rounds:
- `8496193`: first review, fail (F1, F2, F3).
- `abd87e8`: first confirm pass, fail (F1 to F3 resolved; new finding F4).

This pass reviews `a089d04`. Since `abd87e8` it adds:
- `8d7f388`, which adds `tests/client/reserved_key.rs` for F4;
- `2b7aef4`, a test for the adversary's survivor n03;
- `a089d04`, a merge of origin/main `8cea228` (slice E2c).

`git diff abd87e8 a089d04 -- crates/gotoes-client` touches only `tests/client/live_errors.rs` (+45), `tests/client/main.rs` (+2) and `tests/client/reserved_key.rs` (new). It removes no line, so no test was removed or loosened. The merge changes nothing in `gotoes-client`.

`CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client` at `a089d04`: 153 tests run, 153 passed, 0 skipped (3.7 s).

## Re-confirmation at `e3a6183`

`e3a6183` merges origin/main `6a5cd28` (tidy-T8 and a factory commit) into `a089d04`.
- `git diff a089d04 e3a6183 -- crates/gotoes-client MAPPING.md` is empty.
- Every change it makes in `crates`, `TIDY.md`, `FACTORY.md` and `scripts` is main's. I compared `git diff 8cea228 6a5cd28` with `git diff a089d04 e3a6183` over those paths: they differ only in blob hashes and in the diff context around the K2 section of `TIDY.md`, which exists only on this branch.
- In `gotoes` it changes only test files. Its other crate changes are in `gotoes-memorystore`, which `gotoes-client` does not use.
- In `TIDY.md`, main edits some existing items and adds sections. The K1 and K2 sections are unchanged.
- No `Cargo.toml` or `Cargo.lock` change.

`gotoes-client` at `e3a6183`: 153 tests passed.

## Re-confirmation at `6929e5f`

`6929e5f` merges origin/main `f891219` (T9: `scripts/public-surface`, every crate's `public-surface.txt`, and `FACTORY.md`) into `e3a6183`.
- `git diff e3a6183 6929e5f -- crates/gotoes-client` changes only `public-surface.txt`, and only by removing 27 lines. All 27 are `#[derive]` and `impl` lines of private types (`Outgoing`, the private query types, `Body`, `Connection`, `Frame`, `Fields`, `Historical`, `Lines`, `Live`, `Reader`), which T9's script no longer records.
- No test file and no source file of any crate changes. Outside `crates/gotoes-client`, the merge's changes match main's (`git diff 6a5cd28 f891219`).

`CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client` at `6929e5f`: 153 tests run, 153 passed, 0 skipped (3.6 s). The verdict of `a089d04` stands, and the table below holds at `6929e5f`.

## F4 (resolved at `8d7f388`)

`tests/client/reserved_key.rs` ports `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`) over the client's three append paths. Each test loops over `["system", "watermark"]` with owner and namespace `system`, as Go's `params.Owner, params.Namespace, params.AggregateType`. Each checks kind `ReservedKey` and Go's two `ErrorContains`: `reserved` and `namespace "system", aggregate type "<type>"`. "Nothing is written" takes the client's form, that no append is sent:
- `given_add_event_under_a_reserved_key_then_it_is_refused_and_not_sent`: no request is received.
- `given_a_batch_whose_second_event_is_under_a_reserved_key_then_it_is_refused_and_not_sent`: an ordinary event first and the reserved one second, as in Go's `AddEventBatch` case. The refusal is `Error::Prepare` at position 1, and no request is received.
- `given_a_snapshot_append_under_a_reserved_key_then_it_is_refused_and_not_sent`: Go's `nil` filters, and `SnapshotError::Store`. The only request received is `/v1/events/query`.

The `AddEvent` case is no longer weakened, and the `AddEventBatch` case is no longer missing. F3's `snapshot.rs` test is unchanged.

The n03 test, `live_errors.rs::given_a_5xx_whose_body_is_not_read_then_it_is_made_again`, checks a rule of `PROTOCOL.md` section 7: a 5xx is reconnected without end. That rule is in the K2 §7 MAPPING row; it is not a Go test. It adds an assertion and loosens none.

## Earlier rounds (unchanged at `a089d04`)

## Findings of the first review

- **F1 (resolved).** `query.rs::given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields` now gives the events `delivery-1`..`delivery-3` (`support.rs::event_object_of`) and asserts `metadata.aggregate_id == format!("delivery-{expected}")` for each, in order, as Go does (`client_test.go:96`).
- **F2 (resolved).** `snapshot.rs::given_a_builder_running_then_an_ordinary_append_completes_before_it_returns` ports `RunSnapshotAppendContract`'s only case. From inside the builder, an `add_event` on the same `Client`, to the snapshot's scope (`delivery-1`), must complete within 2 s, Go's `snapshotWaitBound`. The test asserts its sequence (4), the built event's sequence (5) and the order of the requests (query, append, append).
- **F3 (resolved for `AppendEventFromSnapshot`).** `snapshot.rs::given_a_built_event_under_a_reserved_key_then_it_is_refused_and_not_sent` covers both of Go's aggregate types, `system` and `watermark`, with owner and namespace `system`, as Go's `params.Owner, params.Namespace, params.AggregateType`. It asserts `SnapshotError::Store` of kind `ReservedKey`. Its text contains `reserved` and `namespace "system", aggregate type "<type>"`, Go's two `ErrorContains`. Only the query is sent, which is the client's form of "nothing is written".

## F4 as found at `abd87e8`

**F4 (missing and weakened): the other two append paths of `RunReservedKeyContract`, for `Client`.** I missed this in the first review. Go's `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`) is one contract over three append paths, `AddEvent`, `AddEventBatch` and `AppendEventFromSnapshot`, each with both reserved aggregate types. In each case the refusal must name the key and nothing may be written. Slice K2 makes `Client` a `ConsistentSnapshotStore` and moves the batch append onto the trait, with the batch prepared in the client (`EventBatch::prepare`), so all three paths are now the client's. The same reasoning that made F3 a finding applies to the other two:
- `AddEventBatch` cases: **missing.** No `gotoes-client` test sends a batch that holds a reserved-key event. `batch.rs::given_a_batch_a_store_refuses_then_the_refusal_names_the_event_and_nothing_is_sent` refuses a self-reference, not a reserved key. Go's case puts an ordinary event first and the reserved one second, so a client that refused only at position 0, or sent the first event, would not be caught.
- `AddEvent` cases: **weakened.** `append.rs::given_an_event_a_store_refuses_then_it_is_refused_before_sending` covers aggregate type `system` only, with no owner, and asserts kind and nothing sent. It does not cover `watermark`, and it does not assert that the text names the key (`reserved`, `namespace "system", aggregate type "..."`). That test came from K1 and does not cite the contract. MAPPING.md:196 and :226 record the contract as ported for the memory store only.

To fix: port the `AddEvent` and `AddEventBatch` cases for `Client`, for both aggregate types, with Go's text assertions and nothing sent. One table test over the three paths, as Go's, would do. Alternatively, add a MAPPING row saying why they are not applicable. I see no reason they would be: the client refuses before sending, so it shows them.

## Go tests and their status at `a089d04`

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
| `RunReservedKeyContract`, `AppendEventFromSnapshot` x {`watermark`, `system`} | ported | `snapshot.rs::given_a_built_event_under_a_reserved_key_then_it_is_refused_and_not_sent` (F3) and `reserved_key.rs::given_a_snapshot_append_under_a_reserved_key_then_it_is_refused_and_not_sent`. |
| `RunReservedKeyContract`, `AddEventBatch` x {`watermark`, `system`} | ported | `reserved_key.rs::given_a_batch_whose_second_event_is_under_a_reserved_key_then_it_is_refused_and_not_sent` (F4 resolved). |
| `RunReservedKeyContract`, `AddEvent` x {`watermark`, `system`} | ported | `reserved_key.rs::given_add_event_under_a_reserved_key_then_it_is_refused_and_not_sent` (F4 resolved). |

## Other changes to tests between `8496193` and `abd87e8`

(Between `abd87e8` and `a089d04` there is only the n03 test, above.)

Nothing was removed or loosened:
- `exchange/tests.rs` renames a constant only.
- `lines/tests.rs::given_bytes_left_at_the_end_then_they_are_the_last_line` replaces `..._waits_until_the_end_is_marked`. It now asserts `More` before `end()` and `Line(b"x\r")` after it, where the old test asserted `More` after `end()`. This is a change of behaviour: bytes left when the body ends are its last line. That rule comes from `PROTOCOL.md` and the adversary's finding, not Go, and it adds an assertion.
- The rest are added cases and tests: `query.rs`, `query_request.rs`, `live.rs`, `live_errors.rs`, the new `live_timing.rs`, `frame/tests.rs`, and `connection/tests.rs`. Their basis is `PROTOCOL.md` sections 6 and 7 and the K2 MAPPING rows. None asserts behaviour that no Go source or protocol row supports.

## TIDY.md "2026-12-05, slice K1", item 10

Unchanged since the first review. Both survivors are tests from `37a1ea3`:
- `settings.rs`, the `REFUSED_URLS` row `http://user:p@ss@quotes.internal`, which checks the exact text.
- `read.rs::given_an_event_below_the_sequence_asked_for_then_it_is_a_response_error`.
