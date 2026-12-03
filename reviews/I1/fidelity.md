Commit: 52b805e827af5e7c508e834d889f6c1a26346d73
Verdict: fail

# Slice I1, test fidelity review

Base `6fbc6a0` (origin/main), commit `52b805e`, Go reference `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`). Read: `git diff 6fbc6a0 52b805e`, the Go test files named in the brief, `MAPPING.md` and `TIDY.md` at `52b805e`, and the golden files the changed tests replay. Ran at `52b805e` with a timeout: `cargo test -p gotoes` (all pass), `cargo test -p gotoes-server` (all pass), `cargo test -p gotoes-postgres --lib buffer` (57 pass). The database tests of `gotoes-postgres` were not run: they need a database URL in the environment, and this slice does not change them.

Checked by script against the golden files: every `golden/sse_internal.json` case that `table_tests.rs` skips as "no form" has a configuration mask that Go's `NewHandler` refuses in `golden/sse.json` for every heartbeat above zero. Every mask that has a form is accepted. So the 2040 stream cases and 959 resume cases skipped are configurations that Go refuses before any connection, as the `sse.streamOptions` row says.

## Findings

F-1, **weakened**: `golden/events.json` case "zero metadata". `crates/gotoes/src/event/tests.rs`, `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`, now only asserts that this case is refused. At the base the test compared the case byte for byte with Go's encoding. The case holds `"seq":0`, and also every other zero value: empty `id`, `owner`, `schema_type`, `aggregate_type`, `aggregate_id` and `namespace`, `created` `0001-01-01T00:00:00Z`, `origin` `{"actor":""}` and `"data":null`. `Seq` accounts only for the `seq`. The other fields still have a Rust form, and no other test compares them with Go's bytes. Nothing in the crate checks the year-1 time or a raw `null` payload against Go any more. The `EventMetadata` row in `MAPPING.md` records that the case is refused. It does not record that the round trip of the other zero values is no longer checked. Fix: replay the case with its `seq` replaced by 1 (and compare with the case's bytes, `seq` replaced the same way), and keep the refusal check for `seq` 0. "negative sequence" differs from "minimal" only in its `seq`, so refusing it loses nothing more.

F-2, **wrong Go reference**: the comment `// Go: internal/store/query_options_test.go, TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant, case FromTime.` in `crates/gotoes/src/query_options/tests.rs` sits above `given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other`, a Rust-only test of `HistoricalRead`. The test that ports the case, `given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc`, has no comment naming the Go test. `CLAUDE.md` requires each ported test to name its Go test. The assertions match Go, so this finding does not fail the verdict on its own. It needs fixing with F-1.

## Go tests and their status

### internal/store/query_options_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant` / FromTime | ported (comment misplaced, F-2) | `query_options::tests::given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc`: same times (05:30 -7, query 12:00 +2), expects 12:30 UTC and asserts the UTC offset. Go's `FromInterval == nil` holds by type (one `Start`). |
| same / FromInterval | ported | `query_options::tests::given_a_start_by_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc`: 45 minutes, expects 09:15 UTC with the UTC offset; the interval is replaced by the `Start::Time`. |

### internal/store/query_options_at_least_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestValidateQueryOptions_GivenANegativeAtLeastSequence_ThenItIsRefusedNamingTheFieldAndTheValue` | not applicable in this crate (`MAPPING.md` rows "`store.ValidateQueryOptions`" and "the errors `ValidateQueryOptions` returns", which move the test and Go's text to slice B1's `TryFrom`; `PLAN.md` decision 17) | The rule: a negative `at_least` cannot be written (`Seq`). `go_form_tests::given_bounds_at_and_below_zero_then_they_have_no_form` covers `AtLeastSequence: -1`. The text is not checked in this slice. At the base the Rust test asserted Go's text; slice B1 must port it. |
| `TestValidateQueryOptions_GivenAnAtLeastSequenceOfZeroOrMoreWithEachStartSelector_ThenItIsAccepted` / each of 7 cases with value 7 | ported | `table_tests::given_every_combination_of_options_then_go_refuses_exactly_those_with_no_form`: each combination Go accepts has a form, including `at_least` 7 with each selector, with `to_sequence` and with `from_primary` (the golden's typical values; the Go case "ToSequence" uses `ToSequence: 3` and the golden uses 9, and acceptance does not depend on that value). `tests::given_at_least_with_each_start_and_from_primary_then_the_target_ignores_them` builds each one. |
| same / each of 7 cases with value 0 | not applicable (`MAPPING.md` row "`QueryOptions.Stream`, `FromPrimary`, `AtLeastSequence`": `AtLeastSequence` 0 has no form; `TIDY.md` "2026-12-03, slice I1" item 1, a founder question) | The table test counts these among the 70 combinations Go accepts that have no form, and checks that each one has a bound below 1. |
| `TestValidateQueryOptions_GivenAtLeastSequenceOnALiveQuery_ThenItIsRefusedNamingTheOption` | not applicable in this crate (same rows as the first test; text moves to slice B1) | The rule: `Delivery::Live` has no `at_least`. The table test checks that every `stream` + `at_least_sequence` combination Go refuses has no form. The text is not checked in this slice. At the base it was; slice B1 must port it. |
| (no Go test) `AtLeastTarget` | n/a | `golden/query_options.json` target column: `table_tests::given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos`, for every case with a form. The cases skipped are those with `at_least`/`to_sequence` below 1 (rows above). |

`golden/query_options.json` (3072 cases): at the base each case's text was compared exactly with Go's. It is now compared as accepted or refused only. That is the deferral of the texts to slice B1 under the two rows above, so it is not counted as weakened here. While B1 is not built, nothing checks the text column or Go's order of rules. The table test, through the converter in `go_form_tests.rs`, checks that each combination Go refuses has no form. The converter restates Go's rules in test code. The types make the combinations unwritable, and no test can show that directly.

### sse/handler_resume_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` / SinceSequence | ported | `resume::tests::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start`. Go's `SinceSequence: 0` is `Start::Beginning` (`MAPPING.md` `Start` row: Go's stores treat 0 as no selector). Asserts `AfterSeq(5)`, `Delivery::Live` and the configured `to_seq`. |
| same / FromNow, FromTime, FromInterval, FromLatestSchemaType, LatestN | ported | same test; one `Start` each. The Go check that no other selector is kept holds by type. |
| same / FromNow with a ToSequence upper bound | ported | same test, `to_seq` 1000 kept. |
| (frames delivered, one query made) | not applicable at base and now | handler slice. The comment at the test says so; unchanged by this slice. |

### sse/handler_stream_test.go

| Go test | Status | Rust |
|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence` | ported | `resume::tests::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor`: `AfterSeq(1)` then `AfterSeq(2)`, both `Live`. As at the base. |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor` | ported, unchanged | `frame/tests.rs` (not in the diff) |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered` | ported, unchanged | `frame/tests.rs` |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch` | ported, unchanged | `frame/tests.rs` |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` | not ported at the base or now (handler slice) | unchanged by this slice |

### sse/handler_authorisation_test.go

| Go test | Status | Rust |
|---|---|---|
| `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` / "not-a-sequence", "-1" | ported, unchanged | `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400`. The check that no query is made comes with the handler, as at the base. |
| `TestHandler_GivenInvalidReadGrant...`, `...UnauthenticatedRequest...`, `...OwnerScopedGrant...`, `...GrantFilterMap...` | not ported at the base or now (handler slice) | unchanged by this slice |

### sse/config_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError` / non-positive heartbeat | ported, unchanged | `settings::tests::given_a_heartbeat_of_zero_when_validated_then_it_is_refused` (exact text) |
| same / missing store, resolvers, marshaller; negative durations | as at the base (handler slice; a `Duration` cannot be negative) | unchanged |
| `TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError` / FromNow and LatestN, FromNow and SinceSequence, FromTime and FromInterval | not applicable (`MAPPING.md` rows `Config.validate` and the errors `Config.validate` returns: `QueryOptions` holds one `Start`, and `StreamSettingsError::QueryOptions` is removed) | At the base these asserted the text `SSE QueryOptions: start selectors cannot be combined`. Now `settings::tests::given_each_start_and_delivery_when_validated_then_it_is_accepted` covers every start that can be written. `table_tests::given_each_configuration_when_validated_then_the_result_is_gos` checks that Go refuses each of the 2916 configurations with no form: for the heartbeat when it is zero, otherwise with an `SSE QueryOptions: ` text. |

`golden/sse.json` / `golden/sse_internal.json`: 932 stream cases are compared exactly with Go and 120 with the recorded difference (below). The 2040 skipped have configurations that Go refuses, which I checked by script. Resume: every case with a form is compared exactly. Config: every case with a form is compared exactly with Go's text. Nothing is weakened beyond what the rows record.

### postgresstore buffer (`golden/postgres_buffer.json`, `crates/gotoes-postgres/src/buffer/tests/`)

| Item | Status | Rust |
|---|---|---|
| 53 scripts whose entries are all at 1 or above (1958 steps) | ported | `golden::every_script_with_entries_from_one_gives_the_stats_floor_and_reads_go_recorded_after_each_step`, counted |
| 48 scripts with an entry at 0 or below ("prefill that stopped early at the lowest sequence"; "wide random from 0/-1/-7/-1000/i64::MIN/..."), 3085 steps | not applicable (`MAPPING.md` row "Go's buffer driven with sequences of 0 and below", slice P7; `TIDY.md` item 3) | The golden comes from a Go generator over Go's buffer source, not from a Go test. The "wide random from 0" and "from -1" scripts have only one entry below 1. The kept "wide random from 1" scripts and "wide random from 0 with bound 1/40" still run floors and reads near zero with entries from 1. |
| Rust tests removed: `given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`, `given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`, `given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero` | not applicable (same row; each was based on Go source, not on a Go test) | Removed |
| Go buffer tests already ported (`buffer_stats_test.go` and others) | unchanged in what they assert; only `.seq` becomes `.seq.get()` | `buffer/tests/*.rs` |

### golden/events.json

| Case | Status | Rust |
|---|---|---|
| 14 cases with `seq` 1 or above | ported, unchanged | `event::tests::given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` |
| "negative sequence" | not applicable (`MAPPING.md` `EventMetadata` row; `TIDY.md` item 3) | refused, and the refusal is asserted; nothing else lost |
| "zero metadata" | **weakened** (F-1) | refused. The round trip of its other zero values is no longer checked. |

`given_a_sequence_when_decoded_then_it_is_a_64_bit_signed_integer` became `..._an_integer_from_one_to_the_largest_i64`. `i64::MIN` is now refused rather than decoded, as `Seq` and the row require. The test still refuses `i64::MAX + 1`.

### errors_test.go, errors_classify_test.go, errors_single_answer_test.go, replica_behind_error_test.go

| Go test | Status |
|---|---|
| `TestErrEventAlreadyExists`, `TestIsEventAlreadyExists`, `TestErrIdempotencyConflict_...`, `TestIsIdempotencyConflict_...`, `TestErrEventEvicted`, `TestErrorConstants` | not applicable in this slice (`MAPPING.md` "Errors (slice I1)", last row, status "not yet mapped": the types, the sentinel texts and these files go with the stores' error enums) |
| `TestIsEventAlreadyExists_GivenDirectWrappedOrUnrelatedErrors_...`, `TestIsIdempotencyConflict_GivenDirectWrappedOrUnrelatedErrors_...`, `TestIsEventAlreadyExists_GivenAWrappedPointer_...` | not applicable in this slice (same row) |
| `TestIdempotencyErrorsAreClassifiedOnlyByTheRootHelpers` | not applicable in this slice (same row) |
| `TestReplicaBehindError_...`, `TestSequenceNotCommittedError_...` | not applicable in this slice (same row: `ReplicaBehindError`, `SequenceNotCommittedError`) |

The row names all four files and each type they test, so it covers them.

## Rust tests asserting behaviour that no Go test or source supports

- `gotoes-server` `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`: 120 cases, and `resume::tests::given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live`. These assert that `stream_options` drops a configured `from_primary`/`at_least`. Go keeps them beside `Stream`, and its store then refuses each connection. `MAPPING.md` (`sse.streamOptions`) records the difference and `TIDY.md` item 5 leaves it open for the founder. It is a recorded difference, not a fidelity loss, but these tests fix the Rust behaviour before the founder has answered.
- `settings::tests::given_each_start_and_delivery_when_validated_then_it_is_accepted` accepts a historical read with `from_primary` and `at_least`. Go's `NewHandler` also accepts it, because it validates before `Stream` is set, so this matches Go at construction. It is noted here only because it belongs to the same open item 5.
- `go_form_tests.rs` and `table_tests.rs` (server) map `SinceSequence` and `LatestN` of 0 or below to `Start::Beginning`. They rely on Go store source cited in the `Start` row (`memorystore/store.go`, `postgresstore/query_builder.go`, `live_start.go`, `ordered_reader.go`), not on a Go test.
- `seq/tests.rs`, `error/tests.rs`, `tests/public_api_errors.rs` and the `HistoricalRead`/`with_*` tests test items with no Go counterpart. `MAPPING.md` rows marked "none" / "Not in Go" approve them. None of them claims a Go behaviour.
