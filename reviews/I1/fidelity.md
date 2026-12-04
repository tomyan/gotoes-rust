Commit: 34f288f5e59cd0ae4de9cc7ad719d2d3324f2ef9
Verdict: pass

# Slice I1, test fidelity review, confirm pass

Fourth round, at `34f288f`, documentation only. Outside `reviews/`, `git diff 647199c 34f288f -- . ':!reviews'` adds only `handover/I1.md`, a new note. `git diff --quiet 647199c 34f288f` over `crates`, `scripts`, `golden`, `MAPPING.md`, `TIDY.md`, `PLAN.md`, `FACTORY.md`, `Cargo.toml` and `Cargo.lock` reports no change. The note's account of this review (fail at `52b805e` with F-1 and F-2, pass at `8a9e75f`) and of the test counts agrees with this report. The verdict stands for `34f288f`.

Third round, at `647199c`, documentation only. `git diff 8a9e75f 647199c -- . ':!reviews'` changes only `TIDY.md`: it adds item 8 to "2026-12-03, slice I1" (the adversary's capped survivors on `Seq` decoding, with the test to add in a later slice) and names that item in the section's opening line. No test, code, golden file or `MAPPING.md` row changed, so the verdict and everything below, checked at `8a9e75f`, stand for `647199c`.

This round reviews `8a9e75f` against my first-round findings, which were raised against `52b805e` (verdict fail). I read `git diff 52b805e 8a9e75f`. Base `6fbc6a0` (origin/main); Go reference `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`). Ran at `8a9e75f` with a timeout:
- `cargo test -p gotoes -p gotoes-server`: all pass, including `event::tests::given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`.
- `cargo nextest run -p gotoes-postgres`: 413 pass, 0 skipped. `scripts/test-postgres` started the cluster for the database tests. In the first round I did not run those tests because I wrongly thought they needed a URL set by hand.

The scripted check from the first round still holds; this round changes no test it depends on. Every `golden/sse_internal.json` case that `table_tests.rs` skips as "no form" has a configuration mask that Go's `NewHandler` refuses in `golden/sse.json` for every heartbeat above zero.

## First-round findings

F-1, `golden/events.json` case "zero metadata" (weakened at `52b805e`): **resolved**.
- `event/tests.rs` still asserts that "zero metadata" and "negative sequence" are refused, with an error naming "is below 1".
- It then writes each case's `"seq":0,` or `"seq":-1,` as `"seq":1,`, decodes the result, and asserts that it encodes to exactly those bytes. Every other field of "zero metadata" is compared with Go's bytes again: the empty strings, `created` `0001-01-01T00:00:00Z`, `origin` `{"actor":""}` and `"data":null`.
- The substrings `"seq":0,` and `"seq":-1,` occur in no other case.
- The test still asserts the list of refused cases: `["zero metadata", "negative sequence"]`.
- The `EventMetadata` row in `MAPPING.md` now states this.

F-2, wrong Go reference for `TestResolveTimeStart` case FromTime: **resolved**. The comment now sits on `given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc`, and `given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other` no longer carries it.

Note from the first round (no change asked): the `stream_options` tests assert the difference that `MAPPING.md` (`sse.streamOptions`) records. They stay listed below because `TIDY.md` item 5 is open; the founder's answer will change them.

## Changes since the first round

- `seq/data_model_tests.rs` (new) asserts that `Seq` serialises as an `i64` in serde's data model and not as a `u64`. Go's sequence is `int64`, so this is consistent with Go. It adds a test and weakens none.
- Doc comment changes in `error.rs` and `seq.rs`, and the `Seq` row of `MAPPING.md` (which now names `BufferStats` and the protocol as later slices), change no test.
- `crates/` has no other changes.

## Go tests and their status

### internal/store/query_options_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant` / FromTime | ported (F-2 resolved) | `query_options::tests::given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc`: same times (05:30 -7, query 12:00 +2), expects 12:30 UTC and asserts the UTC offset. Go's `FromInterval == nil` holds by type (one `Start`). |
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
| "negative sequence" | ported, with `seq` 1 (`MAPPING.md` `EventMetadata` row; `TIDY.md` item 3) | refused; then compared byte for byte with Go with `seq` written as 1 |
| "zero metadata" | ported (F-1 resolved) | refused; then compared byte for byte with Go with `seq` written as 1 |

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
- `seq/tests.rs`, `seq/data_model_tests.rs`, `error/tests.rs`, `tests/public_api_errors.rs` and the `HistoricalRead`/`with_*` tests test items with no Go counterpart. `MAPPING.md` rows marked "none" / "Not in Go" approve them. None of them claims a Go behaviour.
