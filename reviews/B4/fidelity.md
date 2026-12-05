Commit: 1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646
Verdict: fail

# Slice B4 fidelity review

Base `9eca694`; Go reference `gotoesdev/gotoes` `d9c89c7`. Go has no server of
`PROTOCOL.md` v1, so the Go tests checked are the ones MAPPING.md Area S
("Reads by sequence, the wait and health (slice B4)", last row) names, plus
every other Go test at `d9c89c7` that exercises the prototype server's wait,
`GetEventBySeq` or `Health` over HTTP. `cargo test -p gotoes-server` passes at
the commit (229 tests, under 1 s).

## Go tests in scope

| Go test | Rust test | Status |
|---|---|---|
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence` (append, `GET /events/wait/{seq}` is 204) | `routes::wait_tests::given_an_appended_sequence_then_it_is_204_with_no_body`; `tests/reads/read.rs::given_an_appended_sequence_then_the_wait_returns` | ported |
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence_Timeout` (wait for 999999 with timeout 100 ms: 500, message contains `"sequence 999999 not yet available"`) | `routes::wait_tests::given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal`; `tests/reads/read.rs::given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal` | **weakened**: both assert only that the message contains `"999999"`. Go asserts the store's text, `sequence 999999 not yet available`, and MAPPING's wait row says the answer is 500 `internal` "with its text". A message that names the number but not the store's refusal (for example a timeout text) would pass. Fix: assert `contains("sequence 999999 not yet available")` in both. |
| `internal/eventclient/client_test.go` `TestClient_WaitForSequence` (append via client, wait returns; then wait for `seq+1000` is an error) | `tests/reads/read.rs::given_an_appended_sequence_then_the_wait_returns` (first half only) | **weakened**: the test that names it checks only the first half. The second half (after one append, a wait for `seq + 1000` = 1001 fails) is not checked with those inputs. The nearest test, `given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal`, waits for 999999 on an empty store and does not name this Go test. Fix: add the `seq + 1000` wait after the append, asserting the refusal (`Internal`, store text). |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAStoredEvent_WhenReadBySequence_ThenReturnsIt` | `routes::read_tests::given_a_stored_event_then_it_is_the_event_object_the_store_holds`; `tests/reads/read.rs::given_a_stored_event_then_the_client_reads_the_event_the_store_holds` | ported. The full event JSON or the metadata and data are compared with the store's own `event_by_seq` for that sequence. The store-level port is in `gotoes-memorystore/src/query/tests.rs:302`. |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound` (42 on an empty store, typed not-found with that sequence) | `routes::read_tests::given_a_sequence_no_event_has_then_it_is_event_not_found_with_the_sequence` (4 after three appends); `tests/reads/read.rs::given_a_sequence_no_event_has_then_the_client_has_event_not_found` (5 on an empty store) | ported. The behaviour is the same: a sequence with no event. The typed kind, the `sequence` field and Go's text are all asserted. |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound` | `routes::read_tests::given_an_expired_event_then_it_is_event_not_found` | ported (404 `event_not_found`, `sequence` 1) |
| `memorystore/health_test.go` `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose` (ok, no reasons; before start, while started, after close) | `routes::health_tests::given_a_memory_store_then_it_is_ok_with_reasons_written_as_an_empty_array`; `tests/reads/health.rs::given_a_memory_store_then_the_client_reads_ok_with_no_reasons` | **weakened**: both read only an unstarted `MemoryStore::new()`. The started and closed states are not read through the route. `MemoryStore::start` and `close` exist (`gotoes-memorystore/src/lifecycle.rs:120,148`). The store-level port (`gotoes-memorystore/src/lifecycle/tests.rs`) covers all three states at the store, but the route tests that name this Go test have one case of three. Fix: read `/v1/health` before `start`, after `start` and after `close`. |
| `internal/testutil/eventstore_test.go` `TestWaitForSequence`, subtest `memory-client-server` (eventclient over eventserver over a started memory store: wait for the appended seq succeeds; wait for `seq+1000` within 100 ms is an error) | none names it | **missing**: no Rust test names it, and MAPPING.md has no row for it (`grep eventstore_test MAPPING.md` finds nothing). It runs the prototype wait route through the client, as `TestClient_WaitForSequence` does, with the same inputs. Port it with the fix above and name both tests, or record it in MAPPING.md. The `postgres-client-server` subtest is the PostgreSQL store (phase E). |
| `postgresstore` wait over HTTP / the store's own 5 s deadline | none | not applicable: MAPPING.md B4 last row, "Not ported: the PostgreSQL store's own wait deadline (phase E)" |

## Go tests touching the same calls, outside this slice

These are not routes of this slice. They are listed so the table is complete.

| Go test | Status |
|---|---|
| `memorystore/store_extended_test.go` `TestStore_WaitForSequence` | store-level, ported in `gotoes-memorystore/src/traits/tests.rs:27` (not this slice) |
| `memorystore/payload_unregistered_test.go` `TestGetEventBySeq_GivenASchemaTypeTheRegistryCannotDecode_...` | not applicable: MAPPING.md row at line 231 ("no Rust form at the store") |
| `internal/eventclient/unsupported_test.go` `TestClientGetEventBySeq_GivenNoHTTPEndpoint_...` | client slice K1 (MAPPING.md line 896), not this slice |
| `internal/eventserver/flexible_store_test.go` `TestFlexibleStore_WaitForSequence`; `flexible_store_infrastructure_test.go` (`GetEventBySeq` through `FlexibleStore`) | `FlexibleStore` has no Rust form (MAPPING.md line 325: "no `FlexibleStore`"). No MAPPING row records its tests as not ported. This gap predates B4 and is noted, not counted against the slice. |
| `authorise/client_test.go` `TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound` | authorisation, phase C (MAPPING B4 preamble) |

## Rust assertions with no Go test or Go source behind them

Each of these is new behaviour that the slice's MAPPING rows or TIDY.md "2026-12-05, slice B4" record. None contradicts Go. Some of it departs from the Go prototype, and those cases are listed:

- 408 `wait_timeout` when the route's time passes (`given_a_wait_that_does_not_end_...` and the default, cap, zero and empty-value tests). Go's prototype answers 408 with no body. The JSON error body and its kind come from the protocol, not from Go.
- The exact message texts `sequence 7 was not visible to queries within 250 ms`, `timeout_ms must be 0 or above; it is -250`, `timeout_ms "-0" is not an integer` and `the sequence to wait for must be 1 or above`. No Go source, MAPPING row or TIDY item fixes this wording. The texts are the route's own, and the tests lock them in. This is a note, not a failure.
- A wait for a sequence below 1 is 400. Go's stores disagree here: the memory store returns at once and PostgreSQL times out. Recorded as TIDY B4 item 2, for the founder.
- `{seq}` below 1 on the read is 404 without asking the store (TIDY B4 item 4). `-0` is refused (decision 33, TIDY item 7). `timeout_ms` above `i64::MAX` is read as the cap, where Go's `ParseInt` would refuse it (TIDY item 5). `timeout_ms` given twice is refused, where Go's prototype took the first value (TIDY item 5). `HEAD` is 404 (TIDY item 6).
- Health status codes 200 and 503, `reasons` written `[]`, and times written in UTC: these come from protocol section 9, per the MAPPING health row.
- The snapshot append end to end (`tests/reads/snapshot.rs`): recorded in the MAPPING row for K2's `ConsistentSnapshotStore for Client`.

## What to change for a pass

1. `wait_tests.rs` and `tests/reads/read.rs`: assert the store's text `sequence 999999 not yet available`, not only `999999`.
2. `tests/reads/read.rs`: after the append, wait for `seq + 1000` and assert the refusal. Name `TestClient_WaitForSequence` and `internal/testutil/eventstore_test.go` `TestWaitForSequence` (memory-client-server), or record the latter in MAPPING.md.
3. `health_tests.rs` (or `tests/reads/health.rs`): read the route before start, while started and after close.
