Commit: a55275fe237283c5dc9e095b0e7b3833541d246a
Verdict: pass

# Slice C3: test fidelity review

Base `2da75c8`, reviewed commit `a55275f` (first passed at `54fea90`; the changes since are
reviewed in "Changes since 54fea90" below), Go reference `gotoesdev/gotoes` at `d9c89c7`.
Run: `CARGO_BUILD_JOBS=2 timeout 580 cargo test -p gotoes-server -p gotoes-authorise -p gotoes-dev-server`
at `a55275f`: every suite passes (gotoes-server unit 250, gotoes-authorise unit 100,
gotoes-dev-server 3 and 1, integration and doc tests all ok).

Paths are shortened as follows: `srv/` = `crates/gotoes-server/src/routes/`,
`wt/` = `crates/gotoes-server/src/write_timeout/`, `auth/` = `crates/gotoes-authorise/src/`.

## `sse/handler_authorisation_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_..._ThenRejectsBeforeQuery` "empty filters" | ported | `srv/stream/authorised_tests.rs::given_a_grant_go_refuses_when_connecting_then_it_is_refused_before_a_query` (stream route: 403, JSON body, Go's text, no query); also `srv/authorised_read_tests.rs::given_a_grant_go_refuses_when_querying_then_it_is_refused_without_a_query` |
| same, "empty owners", "empty owner value", "wildcard owner", "wildcard alongside concrete owner", "invalid branch alongside valid branch" | ported | `srv/authorised_read_tests.rs::given_a_grant_go_refuses_when_querying_then_it_is_refused_without_a_query` (all six, 403, exact text, no query), through the query route; the stream route uses the same `read_access` gate (`srv/authorised.rs`), whose stream path is checked by the "empty filters" test above. Rules: `auth/read_filters/tests.rs::given_an_invalid_grant_then_it_is_refused` |
| same, "resolver denial" | ported | `srv/authorised_read_tests.rs::given_a_resolver_that_refuses_when_querying_then_its_text_is_answered_without_a_query`; on the stream route by `srv/stream/hardening_tests.rs::given_a_bounded_lifetime_when_the_grant_is_revoked_...` (resolver error at reconnect, 403, no second query) |
| `TestHandler_GivenUnauthenticatedRequest_..._ThenRejectsBeforeResolvingScopeOrQuerying` | ported | `srv/stream/authorised_tests.rs::given_no_caller_when_connecting_then_it_is_refused_before_the_scope_the_header_or_a_query` (401, no resolution, no query; asserts more) |
| `TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered` | ported | `srv/stream/authorised_tests.rs::given_an_owner_scoped_grant_when_a_shared_store_streams_then_only_its_events_are_delivered` |
| `TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData` | ported | `srv/stream/authorised_tests.rs::given_a_filter_map_when_an_event_is_delivered_then_the_frame_holds_its_data` |
| `TestHandler_GivenInvalidLastEventID_..._ThenRejectsBeforeQuery` "not-a-sequence", "-1" | ported | `srv/stream/authorised_tests.rs::given_an_invalid_last_event_id_when_a_caller_connects_then_it_is_refused_before_a_query` (both values, 400, no query) |

## `sse/handler_hardening_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses` | ported, recorded difference | `wt/tests/slow_reader.rs::given_a_client_that_stops_reading_when_the_write_timeout_passes_then_the_connection_and_the_stores_stream_close` (store's stream dropped within deadline, close reason `WriteTimeout`). Go's "at most 2 pulls" is "fewer than all 400": MAPPING area S C3 row "Go's tests at `d9c89c7`" and `TIDY.md` C3 item 10 (hyper buffers frames). |
| `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` | ported | `srv/stream/hardening_tests.rs::given_a_waiting_stream_when_the_client_goes_away_then_the_stores_stream_is_dropped` (stream dropped with the response; `RequestCancelled` observed) |
| `TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_ThenReconnectResolvesScopeAndIsDenied` | ported | `srv/stream/hardening_tests.rs::given_a_bounded_lifetime_when_the_grant_is_revoked_then_the_reconnect_resolves_it_again_and_is_refused` (first frame, `MaxDuration`, 403, 2 resolutions, 1 query) |
| `TestHandler_GivenOverCapGrantOrNarrowing_...` "grant branches" | ported | `srv/authorised_read_tests.rs::given_a_grant_or_request_over_the_filter_limits_when_querying_then_it_is_refused_without_a_query` (403, exact text, no query); rules `auth/read_filters/tests.rs::given_a_grant_over_a_limit_then_it_is_refused` |
| same, "grant selector values" | ported | same route test (403, no query); exact variant in `auth/read_filters/tests.rs::given_a_grant_over_a_limit_then_it_is_refused` |
| same, "narrowing branches", "narrowing selector values" | ported, recorded difference | same route test: 400 `invalid_request`, before the scope is resolved, no query. Go's 403 is 400 here: MAPPING area S C3 ("Go's 403 for narrowing over the limits is a 400 here"), `TIDY.md` C3 item 8 (settled by `PROTOCOL.md` section 3) |
| `TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain` | ported | `srv/stream/hardening_tests.rs::given_a_filter_map_that_rejects_a_suffix_when_reconnecting_then_the_suffix_is_read_again` (a heartbeat read polls the body: `TIDY.md` C3 item 15) |
| `TestHandler_GivenObserver_WhenEventHeartbeatAndLifetimeCloseOccur_ThenObservationsAreReported` | ported | `srv/stream/hardening_tests.rs::given_an_observer_when_an_event_a_heartbeat_and_the_lifetime_pass_then_each_is_observed_in_order` (first three exact and in order, last `ConnectionClosed`/`MaxDuration`, exactly one close; asserts more than Go's subsequence) |

## `sse/config_test.go` (cases in scope)

| Go test / case | Status | Reason |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_...` "missing subscriber resolver" | not applicable | MAPPING area S C3 row of `Server::with_authorisation` and the row of `sse.Config[C]`: `with_authorisation` takes all four resolvers or none |
| same, "missing read-scope resolver" | not applicable | same rows |

## `authorise/client_write_test.go` (through `POST /v1/events`)

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenResolvedOrigin_..._ThenPersistsActorAndOptionalAgent` "actor and agent", "actor without agent" | ported | `srv/authorised_write_tests.rs::given_a_resolved_origin_when_appending_then_its_actor_and_agent_are_stored`; `auth/write_scope/tests.rs::given_a_resolved_origin_then_its_actor_and_optional_agent_are_stored` |
| `TestClient_GivenCallerSuppliedAuthority_..._ThenOverwritesOwnerOriginAndNamespace` | ported | `srv/authorised_write_tests.rs::given_an_owner_and_namespace_in_the_request_when_appending_then_the_grant_and_origin_replace_them` (the protocol's append request refuses an `origin` field, so the spoofed origin is checked in `auth/write_scope/tests.rs::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_t...`) |
| `TestClient_GivenGrantWithoutNamespace_..._ThenRetainsAuthorisedRequestedNamespace` | ported | `srv/authorised_write_tests.rs::given_a_grant_without_a_namespace_when_appending_then_the_requested_namespace_is_kept` |
| `TestClient_GivenOriginWithoutActor_..._ThenRejectsWithoutStoringEvent` | ported | `srv/authorised_write_tests.rs::given_an_origin_without_an_actor_when_appending_then_it_is_refused_and_nothing_is_stored` |
| `TestClient_GivenDuplicateKeyWithDifferentResolvedOrigin_..._ThenReturnsOriginalSequenceAndOrigin` | ported | `srv/authorised_write_tests.rs::given_a_repeated_id_with_another_origin_when_appending_then_the_original_sequence_and_origin_stand` (409 with sequence 1, original origin, one event) |
| `TestClient_GivenReadGrantForOwnerScope_WhenOriginDiffers_ThenEventRemainsVisible` | ported | `srv/authorised_write_tests.rs::given_an_origin_unrelated_to_the_scope_when_reading_the_appended_event_then_it_is_visible` |
| `TestClient_GivenAppendRequest_WhenResolvingWriteScope_ThenSuppliesWriteIntent` | ported | `srv/authorised_write_tests.rs::given_an_append_when_resolving_the_write_scope_then_the_intent_is_the_requests_routing` |

## `authorise/client_test.go` (cases the routes apply)

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenGrantAndClientFilters_..._ThenIntersectsEveryORBranch`, all six cases | ported | exact expected filters and errors in `auth/read_filters/tests.rs` (one test per case, slice C2/I4); through the route: `srv/authorised_read_tests.rs::given_a_grant_and_the_requests_filters_when_querying_then_the_store_reads_their_intersection` (store queried with the intersection) and `::given_a_request_filter_naming_owners_or_an_empty_intersection_when_querying_then_it_is_refused` (403, no query) |
| `TestClient_GivenInvalidGrant_..._WithoutCallingRawStore`, six cases | ported | `srv/authorised_read_tests.rs::given_a_grant_go_refuses_when_querying_then_it_is_refused_without_a_query`; `auth/read_filters/tests.rs::given_an_invalid_grant_then_it_is_refused` |
| `TestClient_GivenResolverError_..._WithoutCallingRawStore` | ported | `srv/authorised_read_tests.rs::given_a_resolver_that_refuses_when_querying_then_its_text_is_answered_without_a_query` |
| `TestClient_GivenQueryLimitExceeded_...` "grant branch cap" | ported | route test above (exact text); `auth/read_filters/tests.rs::given_more_branches_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "grant selector cap" | ported | `auth/read_filters/tests.rs::given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit` (owners, exact text); route: 403 for a selector over the cap |
| same, "client branch cap", "client selector cap" | ported, recorded difference | route: 400 before the scope (MAPPING area S C3; `TIDY.md` C3 item 8); exact texts in `auth/read_filters/tests.rs` |
| same, "intersection branch cap" | ported | `auth/read_filters/tests.rs::given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused` (exact text); the route's handling of a refused narrowing is the empty-intersection route test |
| `TestClient_GivenAppendAndWait_..._ThenAppendsAuthoritativelyAndWaits` | ported | `srv/authorised_write_tests.rs::given_an_append_when_waiting_for_its_sequence_then_the_wait_returns_and_needs_a_caller` |
| `TestClient_GivenBatchAppend_..._ThenRefusedToPreventAuthorisationBypass` | ported | `srv/authorised_write_tests.rs::given_a_batch_when_appending_then_it_is_refused_before_its_body_is_read` (403 with Go's text; asserts more than Go's "an error") |
| `TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound` | ported | `srv/authorised_read_tests.rs::given_an_event_outside_the_scope_when_read_by_sequence_then_it_is_answered_as_a_missing_one` |

## `authorise/filter_map_test.go` (through the routes)

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` | ported | `srv/authorised_read_tests.rs::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data`; `srv/authorised_read_tests.rs::given_an_event_outside_the_scope_...` (seq 3 dropped is 404); `auth/filter_map/tests.rs` |
| `TestClient_GivenFilterMapTransformation_..._ThenDeliversChangedDataWithOriginalMetadata` | ported | same route test (data replaced; owner and schema type kept); full metadata equality in `auth/filter_map/tests.rs` (line 56) |
| `TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError` | ported | `srv/authorised_read_tests.rs::given_a_filter_map_that_fails_when_querying_then_the_read_ends_with_its_error` (error line is the last, store's stream dropped); stream: `srv/stream/authorised_tests.rs::given_a_filter_map_that_fails_on_a_live_event_then_the_stream_ends_with_its_error` |

Nothing is missing or weakened.

## Notes (not blocking)

1. Go's `TestHandler_GivenInvalidReadGrant` and `TestHandler_GivenOverCapGrantOrNarrowing`
   test the stream handler. The Rust port checks all their cases on the query route and only
   "empty filters" (and the resolver error, through revocation) on the stream route. Both
   routes call the same `read_access` gate, and the stream route's own limit check
   (`check_filter_limits` in `read_request`) is covered by slice B3's
   `srv/stream/request_tests.rs` (65 filters). A stream-route loop over the six grants would
   tie the port more closely to Go's subject.
2. `srv/authorised_read_tests.rs::given_a_request_filter_naming_owners_...` checks only the
   prefix `read authorisation failed: ` for the owners refusal, where Go checks for
   `client filter 0 must not contain owners`. The exact refusal is checked in
   `auth/read_filters/tests.rs`, so the Go case stays covered, but the route's text is checked
   less closely than for the other 403s.
3. The slow-reader test does not check that the client's socket is closed; it checks that the
   store's stream is dropped and that `WriteTimeout` is observed. The blocked-read test does not
   check that the store's stream was being polled when the client went away (Go's
   `nextStarted`).

## Rust tests asserting behaviour Go does not have

None of these is unsupported: each is a protocol rule or a recorded choice in MAPPING area S
C3 or `TIDY.md` "2026-12-07, slice C3". At `a55275f` the founder has decided items 2, 4, 5, 9
and 12 as built.

- Start frame under a grant and a filter/map (`srv/stream/authorised_tests.rs`: the
  `latest_n` doubling, the reads stopping once the scope is read, the newer of two kept events,
  below the first kept event, 500 when the filter/map fails in the start reads): protocol start frame, `TIDY.md` C3 item 5 (decided).
- 403 for a failed write-scope or origin resolver
  (`given_a_write_scope_or_origin_resolver_that_fails_...`): `TIDY.md` C3 item 2 (decided). Empty scope text `scope is required` matches `authorise/client.go:106`.
- 401 on every route before the body is read; health without a caller; wait with no scope
  (`TIDY.md` C3 items 4 and 6).
- `wt/tests.rs`: the deadline held from the first stalled write until a flush completes
  (`given_a_reader_that_takes_a_few_bytes_at_a_time_...`), which differs from Go's per-frame
  deadline (`sse/writer.go`): `TIDY.md` C3 item 9 (decided). The task-id record of a timed
  out write and `srv/stream/hardening_tests.rs::given_a_connection_ended_by_the_write_timeout_...`:
  `TIDY.md` C3 item 14.
- Filter/map failure on the first event of a query answered 500 rather than an error line
  (`given_a_filter_map_that_fails_on_the_first_event_when_querying_...`): MAPPING area S C3,
  "Reads" paragraph.

## Changes since 54fea90

`git diff 54fea90 a55275f` changes no test that ports a Go test listed above; every row of the
tables stands. The changes:

- Removed: `srv/stream/hardening_tests.rs::given_the_end_of_the_stores_stream_or_its_error_then_the_close_reason_says_so`
  (not a port of a Go test). Its behaviour, `StreamEnded` at the end of the store's stream, is
  asserted by `srv/stream/close_reason_tests.rs::given_the_stores_stream_ends_then_the_connection_closes_as_stream_ended`.
  Nothing is lost.
- Added, `srv/stream/close_reason_tests.rs`: `StreamEnded`, `StreamError`, `MarshalError`
  (sequence above the maximum, schema type with a line break), `MaxDuration` when a write timeout
  follows the maximum duration (Go's `contextOrStreamCloseReason` reads the deadline first,
  `sse/handler.go`), the observer kept when stream settings are given after it, and frames handed
  over whole. Supported by MAPPING area S C3, the `CloseReason` and `with_observer` rows.
- Added, `srv/stream/authorised_tests.rs`: the reads of a start from now stop once the scope is
  read (`latest_n` 1, 2, 4, then the live query), and the start frame is the newer of two kept
  events. MAPPING area S C3 "GET /v1/events/stream" (rewritten in this diff) and `TIDY.md` C3
  item 5 (decided).
- Added, `srv/authorised_read_tests.rs`: a read by sequence that the store answers with another
  event is 404. Supported by Go: `authorise/client.go:155` (`event.Metadata.Seq != sequence`).
- Added, `wt/tests.rs`: the record list (old records removed, only the task's own record taken,
  once), a shutdown that cannot complete fails `TimedOut` at the timeout, and
  `is_write_vectored` passed through. MAPPING's `WriteTimeoutListener` row (now naming shutdown)
  and `TIDY.md` C3 item 14.
- Added, `crates/gotoes-dev-server/src/tests.rs`: the binary's listener times out writes at the
  default write timeout. MAPPING's `sse.DefaultWriteTimeout` row.
- Added, `srv/visible/tests.rs`: a store's error that holds a Go error is passed through as it is
  (`event with sequence 9 not found`). Store error passthrough of earlier slices.

No added test asserts behaviour that no Go test, Go source, MAPPING row or TIDY item supports.
