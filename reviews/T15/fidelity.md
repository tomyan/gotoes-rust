Commit: 7ad23398df5fb0c3e11da99faa2f20b048db4a70
Verdict: pass

# T15 fidelity review

Base `1d3b20eb6df5c2ca3f50e8a4d46e928de1337162`, commit `7ad23398df5fb0c3e11da99faa2f20b048db4a70`, Go reference `/home/user/gotoes` at `d9c89c7`.

## What the slice changes in tests

`git diff BASE COMMIT -- crates` was read in full. No test function was added, removed or edited. The test-side changes are these:

- `routes/authorised_read_tests.rs`, `authorised_write_tests.rs`, `stream/authorised_tests.rs`: one `use` line each, `crate::gate::` to `crate::authorisation::`. The constants they import (`UNAUTHENTICATED`, `BATCH_REFUSED`) have the same text.
- `routes/visible/tests.rs`: `BoxError`, `BoxFuture` and `FilterMap` are now imported from `crate::authorisation`. The type definitions and the trait signature (`apply(&self, Event) -> BoxFuture<Result<Option<Event>, BoxError>>`, now spelt `Answer`) are the same.
- `tests/support/loopback.rs` (new): the bind/spawn code that `serve.rs`, `protocol/target.rs` and `gotoes-client/tests/contracts/remote.rs` each held is moved here, unchanged apart from one `expect` message (`"a port"` to `"a loopback port"`).
- `tests/support/serve.rs`: calls `serve_on_loopback`, then builds the client as before.
- `tests/protocol/target.rs`: calls `serve_on_loopback`; the store, clock and heartbeat setting are unchanged. The protocol suite still does not depend on `gotoes-client`.
- `gotoes-client/tests/contracts/remote.rs`: uses `serve_router`. The served list now records `client.base_url().clone()` instead of a separately parsed `Uri`; `Client::new` stores the `Uri` it is given, so the key is the same value, and the lookup in `served()` compares against `client.base_url()`, which is now the same object by construction.

Library-side moves (`LONGEST_WAIT`/`after` to `longest_wait.rs`, `FilterMap`/`BoxFuture`/`BoxError`/`Answer` to `authorisation.rs`, `forbidden` made crate-wide and used for `BATCH_REFUSED`) keep the same values and bodies. `forbidden(BATCH_REFUSED)` builds `ErrorBody::new(ErrorKind::Forbidden, BATCH_REFUSED)`, the same as before.

## Test counts

`cargo nextest list -p gotoes-server -p gotoes-client` at base and at commit: 501 tests in 12 binaries each; the sorted name lists are identical.

`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server -p gotoes-client` at the commit: 501 run, 501 passed, 0 skipped.

## Tests of the moved items

| Item | Rust test | Status |
|---|---|---|
| `LONGEST_WAIT` / `after` (heartbeat, connection deadline, write timeout capped) | `routes/stream/timing_tests.rs` `given_the_longest_durations_then_a_stream_is_served`; `routes/wait_tests.rs` longest-wait case | unchanged, passes |
| `forbidden` / `BATCH_REFUSED` | `routes/authorised_write_tests.rs` (asserts 403, kind `forbidden`, message equal to `BATCH_REFUSED`) | unchanged, passes |
| `FilterMap` / `Visible` | `routes/visible/tests.rs` | import line only, passes |
| `serve_router` / `serve_on_loopback` | `tests/errors`, `tests/reads`, `tests/stream` support; `tests/protocol/target.rs`; `gotoes-client` contracts `remote.rs` | same router served the same way, passes |

## Go tests covering the behaviour

Each Go test name was searched for in the Rust crates and `MAPPING.md` at the commit. Because no Rust test changed, the status at the commit is the status at the base.

| Go test | Status |
|---|---|
| sse/config_test.go `TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError` | ported (named in a Rust test comment) |
| sse/config_test.go `TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError` | ported |
| sse/handler_authorisation_test.go `TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery` | ported |
| sse/handler_authorisation_test.go `TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying` | ported |
| sse/handler_authorisation_test.go `TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered` | ported |
| sse/handler_authorisation_test.go `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | ported |
| sse/handler_authorisation_test.go `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_ThenReconnectResolvesScopeAndIsDenied` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain` | ported |
| sse/handler_hardening_test.go `TestHandler_GivenObserver_WhenEventHeartbeatAndLifetimeCloseOccur_ThenObservationsAreReported` | ported |
| sse/handler_resume_test.go `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` | ported |
| sse/handler_stream_test.go `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported |
| sse/handler_stream_test.go `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported |
| sse/handler_stream_test.go `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported |
| sse/handler_stream_test.go `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | ported |
| sse/handler_stream_test.go `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported |
| sse/handler_unstarted_store_test.go `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError` | ported |
| authorise/client_test.go `TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch` | ported |
| authorise/client_test.go `TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore` | ported |
| authorise/client_test.go `TestClient_GivenResolverError_WhenQuerying_ThenSurfacesErrorWithoutCallingRawStore` | ported |
| authorise/client_test.go `TestClient_GivenQueryLimitExceeded_WhenQuerying_ThenReportsTheLimitWithoutCallingRawStore` | ported |
| authorise/client_test.go `TestClient_GivenAppendAndWait_WhenCalled_ThenAppendsAuthoritativelyAndWaits` | ported |
| authorise/client_test.go `TestClient_GivenBatchAppend_WhenCalled_ThenRefusedToPreventAuthorisationBypass` | ported (`authorised_write_tests.rs`, unchanged) |
| authorise/client_test.go `TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound` | ported |
| authorise/filter_map_test.go `TestClient_GivenFilterMap_WhenEventIncludedUnchanged_ThenDeliversOriginalEvent` | ported |
| authorise/filter_map_test.go `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` | ported |
| authorise/filter_map_test.go `TestClient_GivenFilterMapTransformation_WhenReading_ThenDeliversChangedDataWithOriginalMetadata` | ported |
| authorise/filter_map_test.go `TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError` | ported |
| authorise/filter_map_test.go `TestClient_GivenFilterMapChangesImmutableMetadata_WhenReading_ThenRejectsMappedEvent` | not applicable: `MAPPING.md` row "`errMetadataChanged` ... and the copy and comparison of `filterMapStream.apply`" (compile_fail examples in `gotoes-authorise`, not touched by T15; see `reviews/C2/fidelity.md`) |
| authorise/filter_map_isolation_test.go `TestClient_GivenFilterMapChangesNestedMetadata_WhenReading_ThenRejectsAndLeavesStorageUnchanged` | not applicable: same `MAPPING.md` row |
| authorise/filter_map_isolation_test.go `TestClient_GivenFilterMapReadsNestedMetadataWithoutChangingIt_WhenReading_ThenDeliversTheEvent` | ported (`gotoes-authorise`, not touched) |

The protocol and contract suites served over HTTP (`gotoes-server/tests/protocol`, `gotoes-client/tests/contracts`) keep the same case lists; only the code that opens the loopback port moved.

## Rust tests without Go support

None added by this slice.

## Findings

None. Nothing missing or weakened.
