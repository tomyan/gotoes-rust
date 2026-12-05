Commit: 28a47c93d5f831a60329e5bc5a4cc6c22ae02550
Verdict: pass

# Slice C2: test fidelity review

Second round. The first round reviewed `2c14824` and failed on F1. This round reviews `5c3fc20` (`git diff 2c14824 5c3fc20`). Changes since the first round:
- TIDY.md item 3 now sends the stream's skip to the client slice (F1 below).
- `write_scope/tests.rs` gains four tests (see "Tests added in round 2" below).
- A doc example loses an unused import.

Third round, at `b71e9fb`. Outside `reviews/`, the only change since `5c3fc20` is one line in TIDY.md item 3 (`git diff 5c3fc20 b71e9fb -- . ':!reviews'`): the citation of Go's `continue` changes from `filter_map.go:65-67` to `filter_map.go:67-69`. I checked it against Go at `d9c89c7`: lines 67-69 are `if !include { continue }`, so the new citation is correct. This report now cites the same lines. No code or test changed, and every finding below holds at `b71e9fb`.

Fourth round, at the merge `2d129ca`. Its parents are `3c43d33` (slice-C2: `b71e9fb` plus the round-3 reports, changes to `reviews/C2/` only) and `31008eb` (origin/main, slice E2b). Checks:
- `git diff b71e9fb 2d129ca -- crates/gotoes-authorise` is empty.
- After the conflict resolution, TIDY.md's "2026-12-05, slice C2" section and MAPPING.md's "Write scope, origin, read scope and filter/map (slice C2)" section are the same at `2d129ca` as at `b71e9fb`. I compared each section's text.
- The merge changes `crates/gotoes` and `crates/gotoes-postgres`, which come from slice E2b. `CARGO_BUILD_JOBS=4 timeout 600 cargo test -p gotoes-authorise` at `2d129ca` passes with the same counts as at `5c3fc20`: 100 unit tests, then 10, 4 and 18 in the remaining test targets, and 4 doc tests, including both `compile_fail` examples on `EventFilterMap` (lines 60 and 87). So E2b's changes to the core crate change no result of this slice's tests.

Every finding below holds at `2d129ca`.

Re-stamp, at the merge `28a47c9` (parents `9a70292` and origin/main `2b013f6`). `git diff 9a70292 28a47c9` changes one line, in PLAN.md. `git diff 2d129ca 28a47c9 -- . ':!reviews'` is the same single line. No code, test, MAPPING.md or TIDY.md line changed, so the findings and the verdict hold at `28a47c9`. I did not run the tests again.


Base `8fa936d`, Go reference `/home/user/gotoes` at `d9c89c7`. Go files read: `authorise/write_scope_test.go`, `read_scope_test.go`, `filter_map_test.go`, `filter_map_isolation_test.go` and `client_write_test.go`, with `write_scope.go`, `read_scope.go`, `filter_map.go` and `client.go`. Rust tests read: `crates/gotoes-authorise/src/{write_scope,read_scope,resolvers,filter_map,error}/tests.rs`, `src/support_tests.rs`, `tests/public_api_resolvers.rs` and the doc examples on `EventFilterMap`.

`CARGO_BUILD_JOBS=4 timeout 600 cargo test -p gotoes-authorise` at `5c3fc20`: every test passes, including both `compile_fail` examples on `EventFilterMap` (lines 60 and 87 of `src/filter_map.rs`, codes E0594 and E0596).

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
| `TestClient_GivenFilterMap_WhenEventIncludedUnchanged_ThenDeliversOriginalEvent` | ported (per-event step) | `filter_map::tests::given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered`. It asserts the subscriber, the metadata and the data. Reading the event through the stream goes to the client slice (TIDY item 3, "the included and transformed events read through the stream"). |
| `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` | ported (per-event step); remainder deferred | `filter_map::tests::given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it` asserts that the per-event step returns `None` for seq 1 and returns seq 2 unchanged. The stream-level assertion (the first `Next` returns the second event) goes to the client slice: TIDY.md item 3 now names this test, and its adapter bullet says the adapter skips an event left out and reads the next one (`filter_map.go:67-69`). This was weakened in round 1 (F1) and is resolved at `5c3fc20`. |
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
- Tests added in round 2:
  - `given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent` follows `client.go:122-125`: the grant's non-empty namespace replaces whatever the caller sent, including `""` or none.
  - `given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept` follows `client.go:121`: `authoritative.Origin = origin` replaces the whole origin.
  - `given_an_actor_of_white_space_then_it_is_stored_as_given` follows `client.go:115`: Go refuses only `origin.Actor == ""`.
  - `given_white_space_then_the_intent_and_the_grant_keep_it` follows Go's empty-string checks only, at `client.go:96-100` and `123`, and the rows for `WriteIntent` and `WriteGrant`.
- The `Debug` output of the adapters, the `ReadScope` constructors, `with_filter_map` replacing an earlier filter/map, and the resolver and filter/map types written with `async fn` are API shape from the approved rows. They assert no behaviour of their own.

## Findings

**F1: resolved at `5c3fc20`.** The round-1 finding at `2c14824` (blocking): the stream-level assertion of `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` was neither ported nor recorded as deferred. Slice C2 ported only the per-event `None`. TIDY.md item 3 did not list the test, and its adapter bullet did not say the adapter skips an event left out.

Outcome: at `5c3fc20`, TIDY.md "2026-12-05, slice C2" item 3 makes two changes:
- Its adapter bullet now says the adapter "skips an event for which it returns `None` and reads the next (the `continue` of `filterMapStream.Next`, `filter_map.go:67-69`)".
- Its list of tests ported with the client now names `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` ("whose first `Next` returns the second event") and "the included and transformed events read through the stream".

The deferral is now recorded, and the per-event part is ported.

Nothing is missing or weakened at `5c3fc20`, at `b71e9fb` or at the merge `2d129ca`.
