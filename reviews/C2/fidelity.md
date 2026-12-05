Commit: 2c1482472034b55578e8bba7040fe28ac122842e
Verdict: fail

# Slice C2: test fidelity review

Base `8fa936d`, Go reference `/home/user/gotoes` at `d9c89c7`. Go files read: `authorise/write_scope_test.go`, `read_scope_test.go`, `filter_map_test.go`, `filter_map_isolation_test.go` and `client_write_test.go`, with `write_scope.go`, `read_scope.go`, `filter_map.go` and `client.go`. Rust tests read: `crates/gotoes-authorise/src/{write_scope,read_scope,resolvers,filter_map,error}/tests.rs`, `src/support_tests.rs`, `tests/public_api_resolvers.rs` and the doc examples on `EventFilterMap`.

`CARGO_BUILD_JOBS=4 timeout 600 cargo test -p gotoes-authorise` at the reviewed commit: every test passes, including both `compile_fail` examples on `EventFilterMap` (lines 62 and 89 of `src/filter_map.rs`, codes E0594 and E0596).

The Rust tests use carrier and delivery values in place of some of Go's literals (`orders`/`order-1` becomes `delivery`/`delivery-1`), as `CLAUDE.md` asks. The values have the same role and the comparisons are the same, so this review does not count that as a change of input.

## Go tests and their status

### `authorise/write_scope_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestWriteScopeResolverFunc_GivenActorAndIntent_WhenResolved_ThenCallsAdaptedFunction` | ported | `resolvers::tests::given_a_write_scope_closure_then_it_is_called_with_the_actor_and_the_intent`. It asserts the actor, that the intent equals the one given, and the grant's scope. Go's `ctx == nil` check has no Rust form: the MAPPING section's "Async methods" note says Go's `ctx` has no parameter. |
| `TestOriginResolverFunc_GivenActor_WhenResolved_ThenCallsAdaptedFunction` | ported | `resolvers::tests::given_an_origin_closure_then_it_is_called_with_the_actor`. It compares the whole origin (actor and agent). There is no `ctx` check, as above. |

### `authorise/read_scope_test.go`

| Go test | Status | Rust test / reason |
|---|---|---|
| `TestReadScopeResolverFunc_GivenSubscriber_WhenResolved_ThenCallsAdaptedFunction` | ported | `resolvers::tests::given_a_read_scope_closure_then_it_is_called_with_the_subscriber`. It asserts the `called` flag and the subscriber, and compares the whole scope with an `owner-a` grant. That is more than Go's check of `Filters[0].Owners[0]`. |

### `authorise/filter_map_test.go`

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `TestClient_GivenFilterMap_WhenEventIncludedUnchanged_ThenDeliversOriginalEvent` | ported (per-event step) | `filter_map::tests::given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered`. It asserts the subscriber, the metadata and the data. The stream only passes the event through, and the adapter is the client's (MAPPING row "`filterMapStream.apply`'s call ...", TIDY item 3). |
| `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` | **weakened** | `filter_map::tests::given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it` asserts that the per-event step returns `None` for seq 1 and returns seq 2 unchanged. Go's test asserts more: the stream skips the dropped event and the **first `Next` returns the second event** (the `continue` in `filterMapStream.Next`, `filter_map.go:65-67`). No Rust test checks that. No record defers it either. TIDY item 3's list of Go tests "ported with the client" names only `TestClient_GivenFilterMapError_...` and the isolation test's stored-event check. Its adapter bullet says the adapter calls `filter_map_event` on each event and ends after an error, but not that it skips an event left out and reads the next. As written, the client slice would not port this assertion. See finding F1. |
| `TestClient_GivenFilterMapTransformation_WhenReading_ThenDeliversChangedDataWithOriginalMetadata` | ported | `filter_map::tests::given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata`. It compares the full metadata and the redacted data. |
| `TestClient_GivenFilterMapChangesImmutableMetadata_WhenReading_ThenRejectsMappedEvent`, cases `sequence`, `ID`, `owner`, `created time`, `schema type`, `erasure added` | not applicable | MAPPING row "`errMetadataChanged` ... and the copy and comparison of `filterMapStream.apply`": none. The callback gets `&EventMetadata` and returns only data, so it cannot write a metadata change. TIDY item 2 records the difference for the founder. The `compile_fail,E0594` example on `EventFilterMap` covers every case: each is an assignment to a field through `&EventMetadata`, and the example assigns `owner`. The transformation test asserts that the delivered metadata equals the metadata read. |
| `TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError` | ported (per-event part); remainder deferred | `filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source`. It asserts Go's text (`event filter/map failed: ...`) and that the source is the callback's error (Go's `errors.Is`). Ending the stream after the error, and `Done` on the next `Next`, go to the client slice: TIDY item 3 names this test, and the MAPPING row refers to it. |

### `authorise/filter_map_isolation_test.go`

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `TestClient_GivenFilterMapChangesNestedMetadata_...`, 9 cases (`expiry through its pointer`, `expiry replaced through the erasure pointer`, `expiry pointer cleared` × `included`, `excluded`, `callback error`) | not applicable (refusal); deferred (stored event unchanged) | The refusal falls under the same MAPPING row as above. An `EventMetadata` holds no shared pointer, and the `compile_fail,E0596` example shows the erasure cannot be reached mutably. For the `callback error` ending, the callback's error is still the one returned; the error test above covers that. `assertStoredErasureUnchanged` goes to the client slice (TIDY item 3, "the stored event unchanged after a read"). |
| `TestClient_GivenFilterMapReadsNestedMetadataWithoutChangingIt_WhenReading_ThenDeliversTheEvent` | ported | `filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one`. It asserts the expiry the callback saw (2026-12-01 12:00 UTC, Go's `storedExpiry`), the full delivered metadata, the redacted data, and that the metadata seen equals the stored metadata. |

### `authorise/client_write_test.go` (the parts this slice ports; the whole file goes to the client slice, TIDY item 3)

| Go test / case | Status | Rust test / reason |
|---|---|---|
| `TestClient_GivenResolvedOrigin_WhenAppending_ThenPersistsActorAndOptionalAgent`, cases `actor and agent`, `actor without agent` | ported (stamping) | `write_scope::tests::given_a_resolved_origin_then_its_actor_and_optional_agent_are_stored`. It uses both origins and compares the whole origin. Storing the event and reading it back is the client's. |
| `TestClient_GivenCallerSuppliedAuthority_WhenAppending_ThenOverwritesOwnerOriginAndNamespace` | ported (stamping) | `write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them`. It compares the whole parameters, which covers owner, namespace, origin and every other field kept. |
| `TestClient_GivenGrantWithoutNamespace_WhenAppending_ThenRetainsAuthorisedRequestedNamespace` | ported (stamping) | `write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept`. |
| `TestClient_GivenOriginWithoutActor_WhenAppending_ThenRejectsWithoutStoringEvent` | ported (refusal); remainder deferred | `write_scope::tests::given_an_origin_without_an_actor_then_the_append_is_refused_with_go_s_text`. It asserts the text `origin actor is required` (the client writes Go's prefix, TIDY item 3). Sequence 0 and the empty store are the client's. |
| `TestClient_GivenDuplicateKeyWithDifferentResolvedOrigin_WhenAppending_ThenReturnsOriginalSequenceAndOrigin` | deferred | Client behaviour: store duplicate handling through `AddEvent`. Goes to the client slice with `client_write_test.go` (TIDY item 3; MAPPING row for `authorise.Client`, "not yet mapped"). |
| `TestClient_GivenReadGrantForOwnerScope_WhenOriginDiffers_ThenEventRemainsVisible` | deferred | Client `GetEventBySeq` through the authorised query (TIDY item 3). |
| `TestClient_GivenAppendRequest_WhenResolvingWriteScope_ThenSuppliesWriteIntent` | ported (intent built) | `write_scope::tests::given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id`. It compares the whole intent and asserts no schema type, as Go's `want` has none. Handing the intent to the resolver is the client's. |

## Rust tests with no Go test or Go source behind them

None found. Each extra Rust test follows from Go source or from an approved row:
- An empty string set on `WriteIntent` or `WriteGrant` becomes `None`, and `from_params` reads `None` and `Some("")` alike. Go uses `""` for both (`client.go:96-100,123-125`; rows `WriteIntent`, `WriteGrant`).
- `WriteGrant::new` accepts `" "` and `"*"`. Go refuses only `""` (`client.go:105`).
- An agent `Some("")` is kept. Go keeps `""`.
- `Origin::default()` is refused. Its actor is `""`.
- `EmptyScope` has the text `scope is required` and kind `Other` (`client.go:106`; row `EmptyScope`).
- A closure's error is returned unchanged. Go's `...Func` adapters return `f`'s result.
- The `Debug` output of the adapters, the `ReadScope` constructors, `with_filter_map` replacing an earlier filter/map, and the resolver and filter/map types written with `async fn` are API shape from the approved rows. They assert no behaviour of their own.

## Findings

**F1 (blocking): the stream-level assertion of `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` is neither ported nor recorded as deferred.** The Go test checks that the read skips an event the filter/map leaves out and returns the next one. Slice C2 ports only the per-event `None`. TIDY.md "2026-12-05, slice C2" item 3 lists the Go filter/map tests the client slice ports, and this test is not on the list. The adapter bullet does not say an event left out is skipped and the next one read. Fix: in TIDY item 3, add `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` (the skip) to the tests ported with the client, and state in the adapter bullet that it skips an event for which `filter_map_event` returns `None` and reads the next. For completeness, the bullet could also list `TestClient_GivenFilterMap_WhenEventIncludedUnchanged_...` and `TestClient_GivenFilterMapTransformation_...` through the stream, as the other Go tests that read through a client. No Rust code change is needed.

Nothing else is missing or weakened.
