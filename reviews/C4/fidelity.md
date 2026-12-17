Commit: 6c20441755090176579a6622abe3fa456664bd0a
Verdict: pass

# Slice C4: fidelity review

Base `c82bcf6`, Go reference `gotoesdev/gotoes` at `d9c89c7`. The Go
behaviour in scope: `filterMapStream.apply` (`authorise/filter_map.go:83-98`)
and `Client.AddEvent`'s intent (`authorise/client.go:96-100`). The tests
below are the Go tests of that behaviour. I ran them with
`cargo test -p gotoes-authorise -p gotoes-server` in a scratch worktree of
`6c20441` with its own target directory. Every test and doctest passed.

## What the commit changes in tests

- No Rust test was removed or renamed. `git diff c82bcf6 6c20441` touches
  only `crates/gotoes-server/src/routes/visible/tests.rs` among the existing
  test files, and adds `crates/gotoes-authorise/tests/public_api_steps.rs`.
- `visible/tests.rs` (ec34585). The stand-in `Odd`, which implemented the
  server's `FilterMap` itself, is replaced by `odd(fail)`. That function builds
  a `filter_map_fn` and wraps it with `authorisation::scoped`, so the test now
  runs through `gotoes_authorise::filter_map_event` as production does.
  Both stream tests keep their inputs and expected results: sequences
  `[1, 3]`, the error text `event filter/map failed: the quote cannot be
  read`, and an empty read with no error for `[2, 4]`.
  `given_a_filter_maps_failure_as_a_served_error_then_its_kind_is_other_with_no_details`
  used to build `Served::FilterMap(FilterMapFailure(..))` by hand. It now gets
  the served error from a `Visible` stream. It still makes every assertion it
  made before: kind `Other`, no existing seq, no conflict reason, no batch
  position, no detail, no held error, and source text `the quote cannot be
  read`. It also adds a check of Go's full error text. The assertions are
  stronger, not weaker. `Served::source` gives `failure.source()`, so the
  source is the callback's error and not the `FilterMapError` wrapper. The
  source assertion therefore still checks the same thing.

## Go tests and their status

### authorise/filter_map_test.go

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenFilterMap_WhenEventIncludedUnchanged_ThenDeliversOriginalEvent` | ported | `gotoes-authorise` `filter_map::tests::given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered` (subscriber checked, metadata and data equal) |
| `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` | ported | `filter_map::tests::given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it`; server side `routes::authorised_read_tests::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data`, `routes::visible::tests::given_a_filter_map_then_left_out_events_are_skipped_and_its_first_error_ends_the_stream` |
| `TestClient_GivenFilterMapTransformation_WhenReading_ThenDeliversChangedDataWithOriginalMetadata` | ported | `filter_map::tests::given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata`; `public_api_steps::given_only_public_items_then_the_step_delivers_the_callbacks_data_with_the_events_metadata`; server `authorised_read_tests::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data` |
| `TestClient_GivenFilterMapChangesImmutableMetadata_WhenReading_ThenRejectsMappedEvent`, cases sequence, ID, owner, created time, schema type, erasure added | not applicable | `MAPPING.md` row "`errMetadataChanged` ... and the copy and comparison of `filterMapStream.apply`": the callback gets `&EventMetadata` and returns only data, so no callback can change the metadata. These tests are `compile_fail` doctests (E0594, E0596) on `EventFilterMap`. The test that the delivered event keeps its metadata is the transformation test above |
| `TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError` | ported | per-event step: `filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source` and `public_api_steps::given_only_public_items_then_a_callbacks_failure_is_wrapped_and_can_be_taken_back`. The stream ending after the error: server `authorised_read_tests::given_a_filter_map_that_fails_when_querying_then_the_read_ends_with_its_error` (two lines, then the store's stream dropped) and `visible::tests::given_a_filter_map_then_left_out_events_are_skipped_and_its_first_error_ends_the_stream`. The client's stream adapter is a later slice (`MAPPING.md` row for `filter_map_event`, last sentence) |

### authorise/filter_map_isolation_test.go

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenFilterMapChangesNestedMetadata_WhenReading_ThenRejectsAndLeavesStorageUnchanged`, 3 changes x 3 endings (9 cases) | not applicable | same `MAPPING.md` row as above (an `EventMetadata` holds no shared pointer, and no callback can write to it); `compile_fail` doctests on `EventFilterMap` |
| `TestClient_GivenFilterMapReadsNestedMetadataWithoutChangingIt_WhenReading_ThenDeliversTheEvent` | ported | `filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one` |

### authorise/client_write_test.go

| Go test | Status | Rust test |
|---|---|---|
| `TestClient_GivenAppendRequest_WhenResolvingWriteScope_ThenSuppliesWriteIntent` | ported | `write_scope::tests::given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id`, `write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none`, `public_api_steps::given_only_public_items_then_an_intent_is_built_from_the_parameters`; server `routes::authorised_write_tests::given_an_append_when_resolving_the_write_scope_then_the_intent_is_the_requests_routing` (unchanged, and now runs through `WriteIntent::from_params`) |
| `TestClient_GivenResolvedOrigin_...`, `..._GivenCallerSuppliedAuthority_...`, `..._GivenGrantWithoutNamespace_...`, `..._GivenOriginWithoutActor_...`, `..._GivenDuplicateKeyWithDifferentResolvedOrigin_...`, `..._GivenReadGrantForOwnerScope_...` | outside this slice | Origin, stamping and visibility, not the intent. C4 does not change the code these tests cover (`WriteGrant::stamp`, origin resolution) or the Rust tests of them |

### sse handler filter/map tests

| Go test | Status | Rust test |
|---|---|---|
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` (`sse/handler_authorisation_test.go`) | ported | `routes::stream::authorised_tests` (line 89, unchanged); also `authorised_read_tests::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data` |
| `TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain` (`sse/handler_hardening_test.go`) | ported | `routes::stream::hardening_tests` (line 214, unchanged) |

## Missing or weakened

None.

## Rust tests that go beyond Go

- `public_api_steps.rs` checks `Debug` text, `Clone`/`PartialEq` and
  `into_inner` on `FilterMapError`. These are Rust API properties with no Go
  counterpart, and the approved `MAPPING.md` row for `filter_map_event` /
  `FilterMapError` lists them (derives, `into_inner`). It also checks that the
  future is `Send` (`sendable`), which the same row puts in the signature.
  None of these asserts behaviour that contradicts Go.
- `visible::tests` now checks the full text of the served filter/map error.
  Go supports this: `authorise/filter_map.go:89` writes `event filter/map
  failed: %w`.
