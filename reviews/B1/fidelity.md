Commit: d50391953f7243fcdc9392be65db7b360c811a9c
Verdict: pass

# Fidelity review, slice B1

The reviewed tree is bfed106f7f01c570a5eb56495d16ac8eb98330ae. Commit 16eb9b1 rewords 9df21e8 as a `slice(B1):` commit, and its tree is identical to 226ac44's, which is the tree reviewed below (`git diff 226ac44 16eb9b1` is empty).

From 16eb9b1 to 8cae22d (`git diff 16eb9b1 8cae22d -- . ':!reviews'`), no test changed and no code changed. The changes are:
- MAPPING.md: in the `store.ValidateQueryOptions` (internal) row, a citation is corrected to say that `query_options_test.go` holds only `TestResolveTimeStart`, and a cross-reference is renamed. The `ErrorKind::store_error_kind` row moves below the server's error-mapping row, with its text unchanged.
- TIDY.md: three lines added.
- `crates/gotoes-protocol/src/error_body/kind.rs`: one doc comment on `store_error_kind` is reworded.

The MAPPING.md rows this report cites as not applicable are unchanged. The findings below therefore hold for 8cae22d.

From 8cae22d to c8209b9 (`git diff 8cae22d c8209b9 -- . ':!reviews'`), only the test helper `crates/gotoes-server/src/routes/support_tests.rs` changed.
- `send` now reads the response body frame by frame and panics after 1000 frames (`MOST_FRAMES`), instead of using `collect().to_bytes()`.
- It keeps the data frames and skips every other frame, as `to_bytes` does. For every response under the bound the result is therefore the same bytes.
- No assertion and no other test changed.

In a worktree at c8209b9, `cargo test -p gotoes-server` passes (every test result ok). The findings below hold for c8209b9.

6437239 merges origin/main f891219 (slice E2c, tidy-T8, a factory commit, and regenerated `public-surface.txt` files) into slice-B1. Its first parent is 1d6164a, a docs-only commit on top of c8209b9.
- **B1's own tests:** the merge changed none of them. Since c8209b9, the only files changed under `gotoes-server`, `gotoes-protocol` and `gotoes-dev-server` are the regenerated `public-surface.txt` files. `gotoes/src/encoded_payload`, `gotoes/src/filter` and `golden/` are unchanged. `git diff origin/main 6437239` shows the same B1 test files as before.
- **The ports from earlier slices this report relies on:**
  - `gotoes/src/query_options/tests.rs` and `fixture_tests.rs` now take the `seq` helper from `tests/support/seq.rs`, with the same body (`Seq::try_from(value).expect(..)`). No assertion changed.
  - `gotoes-memorystore` changes from main: `traits/tests.rs` gained tests, with no lines removed, and `lifecycle/tests.rs`, `live/start_tests.rs` and `query/latest_schema_tests.rs` changed (net additions). Every Go test cited in the tables below is still named by its Rust port.
- **MAPPING.md:** the rows cited as not applicable are still present.

In a worktree at 6437239, `cargo test -p gotoes -p gotoes-protocol -p gotoes-server -p gotoes-memorystore` passes (exit 0, no failures). The findings below hold for 6437239.

## Since 6437239: latest_n, and two merges of main (b230813)

The merges bf8de20 (slice K2) and b230813 (tidy-T9) changed none of the ports this report relies on. Since 6437239, nothing changed in `gotoes-memorystore`, `gotoes/src/filter`, `gotoes/src/query_options`, `gotoes/src/encoded_payload` or `golden/`, and in `gotoes-server` only `routes/query_tests.rs` changed, by additions. The not-applicable MAPPING.md rows are unchanged.

520d182 makes `QueryRequestOptions::latest_n` an `i64` (PROTOCOL.md v1 section 6: "0 or below is unset, as the stores treat it"). I checked each test against Go:

| Rust test | Go reading | Status |
|---|---|---|
| `options_tests::given_a_latest_n_of_0_or_below_then_it_starts_at_the_beginning` (0, -1, `i64::MIN`, historical and live; `u32::MAX` is `LatestN`) | `memorystore/store.go:121` (historical: only `*LatestN > 0` trims), `:232` (live cursor: only `> 0`); `postgresstore/query_builder.go:60` and `live_start.go:44` the same | supported by Go |
| `options_tests::given_a_latest_n_of_0_or_below_with_a_start_selector_then_they_cannot_be_combined` (0 and -5 with `from_now`) | `ValidateQueryOptions` counts `LatestN != nil` whatever its value (`query_options.go`, `explicitStarts == 1 && options.LatestN != nil`) | supported by Go |
| `table_tests::given_every_combination_...` | the value set's `latest` is now `i64`, with the same values as Go's generator (2, 0, 2; Go's `int`), so the replay is unchanged. The test still checks Go's text for every Go refusal and Go's target for every acceptance, and the same 70 port-only refusals | ported, unchanged in strength |
| `decode_tests::given_a_latest_n_of_any_integer_then_it_is_read` (-1, 0, `i64::MIN`, 2^32, `i64::MAX`), and `WRONG_VALUES` now refuses 2^63 | wire decoding (PROTOCOL.md section 6). Go's `LatestN` is an `int` (64-bit), so every `i64` value has a Go form | supported by PROTOCOL.md and Go's type |
| `gotoes-server` `query_tests::given_filters_and_options_then_only_the_events_they_select_are_sent`: `latest_n: -1` returns all four events | `memorystore/store.go:121`: a non-positive `LatestN` does not trim | supported by Go |
| `options_tests::given_a_latest_n_above_u32_max_then_it_is_refused_with_this_ports_text` (2^32, `i64::MAX`; historical and live) | Go accepts such a value and asks the store for that many. `LatestNTooLarge` and its text are this port's own | **not supported by Go**; recorded in MAPPING.md (area B, the conversion row and the `QueryOptionsError` row) and `TIDY.md` "2026-12-05, slice B1" item 3 for the founder (see "Rust assertions that no Go test or Go source supports", item 1) |

The refusal is ordered after Go's four rules and after the existing to_sequence refusal (`convert`: `validate`, then `to_sequence`, then `delivery`, then `LatestNTooLarge`), so wherever Go refuses, the port gives Go's error first. The value -1, the one case removed from `WRONG_VALUES`, is now accepted as unset, as Go's stores read it. No assertion on Go behaviour was removed.

In a worktree at b230813, `cargo test -p gotoes -p gotoes-protocol -p gotoes-server -p gotoes-memorystore` passes (exit 0, no failures).

From b230813 to d503919 (`git diff b230813 d503919 -- . ':!reviews'`), no test changed:
- **`gotoes-protocol/src/query/options.rs`:** the `LatestNTooLarge` condition `u32::try_from(v).is_err() && v > 0` becomes `v > i64::from(u32::MAX)`. Both are true for exactly the same values: a positive value fails `u32::try_from` only when it is above `u32::MAX`. Behaviour is the same for every input.
- **The merge of main cf56590:** it touches only `gotoes-client`, which this report does not rely on.
- **`TIDY.md`:** edited.

In a worktree at d503919, `cargo test -p gotoes-protocol -p gotoes-server` passes (exit 0, no failures). The findings hold for d503919.

Go reference: `gotoesdev/gotoes` at d9c89c7. Reviewed: `git diff 846a26c c868a96`, with the docs commits 0280ac7, 4e7f4ee and cd4a99f (first round, pass at c868a96). This round also reviews `git diff c868a96 226ac44`: 68b5415 (the review fixes and `ErrorKind::store_error_kind`), 675fe03 (the merge of origin/main), and 9df21e8 and 226ac44 (added tests). Go has no server for this protocol, so the Go tests below are the ones for the behaviour the routes and the query conversion expose. Ports that earlier slices made, which the worktree at 226ac44 still holds, count as ported. Since c868a96, none of `crates/gotoes-memorystore`, `crates/gotoes/src/filter` or `crates/gotoes/src/query_options` has changed. The MAPPING.md rows cited below as not applicable are unchanged. In a worktree at 226ac44, `cargo test -p gotoes -p gotoes-protocol -p gotoes-server -p gotoes-memorystore` passes (every test result ok).

## `internal/store/query_options_at_least_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestValidateQueryOptions_GivenANegativeAtLeastSequence_ThenItIsRefusedNamingTheFieldAndTheValue` (-1) | ported | `gotoes-protocol` `query::options_tests::given_a_negative_at_least_then_it_is_refused_with_gos_text_and_zero_with_this_ports` asserts the variant and Go's exact text, using -3 rather than Go's -1. `query::table_tests::given_every_combination_of_options_then_the_conversion_refuses_as_go_does_with_gos_text` also asserts the text Go wrote for -3 in `golden/query_options.json`. The formatting path is the same. |
| `TestValidateQueryOptions_GivenAnAtLeastSequenceOfZeroOrMoreWithEachStartSelector_ThenItIsAccepted`, value 7, cases no selector, SinceSequence, LatestN, FromNow, FromLatestSchemaType, ToSequence, FromPrimary (7) | ported | `table_tests::given_every_combination_...`: the "typical" value set has `at_least_sequence` 7 and every mask of the other options. Each mask Go accepts is accepted, and `at_least_target` equals Go's `AtLeastTarget`. The ToSequence case is also covered by `options_tests::given_a_historical_read_then_from_primary_and_at_least_are_kept`. |
| the same test, value 0, the 7 cases | not applicable | MAPPING.md area A, the `QueryOptions.Stream, FromPrimary, AtLeastSequence` row: a Go `AtLeastSequence` of 0 has no Rust form (`TIDY.md` "2026-12-03, slice I1", item 1). The area B rows `store.ValidateQueryOptions, and Go's stores' reading of the options` and `the errors ValidateQueryOptions returns` record that the conversion refuses it (`AtLeastSequenceZero`) and leave the choice to the founder (`TIDY.md` "2026-12-05, slice B1", item 2). `table_tests` pins these cases: 70 combinations that Go accepts are refused only here, and only for this reason or for `to_sequence` < 1. |
| `TestValidateQueryOptions_GivenAtLeastSequenceOnALiveQuery_ThenItIsRefusedNamingTheOption` | ported | `options_tests::given_a_live_query_then_from_primary_and_at_least_are_refused_with_gos_texts` (exact text and variant; it also shows the live rule comes before the negative rule, as in Go), and `table_tests` (mask with `stream` and `at_least_sequence`, Go's text) |

## `internal/store/query_options_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant`, case FromTime | ported (earlier slice) | `gotoes` `query_options::tests::given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc`: same instants, asserts the UTC value and the UTC offset |
| the same test, case FromInterval | ported (earlier slice) | `query_options::tests::given_a_start_by_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc`. Go's `FromInterval == nil` after resolution holds by type: `Start::Interval` becomes `Start::Time`. |

## `golden/query_options.json` (Go's `ValidateQueryOptions` and `AtLeastTarget`, 3 value sets x 1024 masks)

| Cases | Status | Rust test |
|---|---|---|
| every case Go refuses | ported | `table_tests::given_every_combination_...`: the conversion refuses each one (`into_live` when the `stream` bit is set) with Go's exact text |
| every case Go accepts with `to_sequence` >= 1 and `at_least_sequence` != 0 | ported | the same test: accepted, and `at_least_target` equals Go's target or none |
| the 70 cases Go accepts with `to_sequence` < 1 or `at_least_sequence` 0 | not applicable | MAPPING.md area A, the `QueryOptions.ToSequence` row and the `AtLeastSequence` row (no Rust form), with area B's conversion row (refused, for the founder). The test asserts the exact refusal and the exact count. |

The table reproduces Go's generator (`golden/gen/main.go` `queryOptionCases`/`optionsFor`): same bit order and the same three value sets, with `latest` 2 in the negative set, as in Go.

## `internal/store/filter_match_test.go`, `filter_match_cases_test.go` (filter matching; ported by earlier slices, which B1's wire filter reaches through `Filter::from(QueryFilter)`)

| Go test / case | Status | Rust test |
|---|---|---|
| `TestMatchesFilters_GivenTheFilterContract_WhenEachFixtureIsTested_ThenItSelectsTheContractsEvents` | ported | `gotoes` `filter::tests::given_the_filter_contract_when_each_fixture_is_tested_then_it_selects_the_contracts_events` (5 fixtures, 15 cases, against `golden/filter_contract.json`) |
| `TestMatchesFilter_GivenOneFilter`: Empty filter matches all; Namespace match; Namespace mismatch | ported | `filter::tests::given_an_empty_filter_or_a_namespace_when_matched_then_the_namespace_decides` (Go's case names; values translated to the delivery-quote domain) |
| Schema type match; Schema type mismatch | ported | `filter::tests::given_schema_types_when_matched_then_the_events_must_be_listed` |
| Aggregate type match; Aggregate type mismatch | ported | `filter::tests::given_an_aggregate_type_when_matched_then_it_must_equal_the_events` |
| Aggregate ID match; Aggregate ID mismatch | ported | `filter::tests::given_aggregate_ids_when_matched_then_the_events_must_be_listed` |
| Combined filter all match (AND logic); Combined filter partial match (AND logic) | ported | `filter::tests::given_several_fields_in_one_filter_when_matched_then_all_must_match` |
| `TestMatchesFilters_GivenSeveralFilters`, all 5 cases | ported | `filter::tests::given_several_filters_when_matched_then_any_one_matching_is_enough` |

B1's `query::filter_tests` (wire filter to `Filter`): an empty namespace matches all, a present empty aggregate type is a value, and `*` stays a listed owner that matches every owner. Each of these follows `filter_match.go` (lines 33-45).

## Memory store tests the routes expose

| Go test / case | Status | Rust test |
|---|---|---|
| `store_test.go` `TestMemoryStore_BasicOperations` | ported | store: `gotoes-memorystore` `append::tests` (MAPPING.md row "store_test.go: TestMemoryStore_BasicOperations, ..."); route: `routes::append_tests::given_an_event_when_appended_then_the_answer_is_its_sequence_and_the_store_holds_it`, `routes::query_tests::given_stored_events_when_queried_then_each_is_an_event_line_and_the_last_line_is_done` |
| `store_test.go` `TestMemoryStore_Idempotency` | ported | store: `append::tests`; route: `append_tests::given_an_identical_retry_then_it_is_event_already_exists_with_the_stored_sequence` (409 with the stored sequence, the protocol's form of Go's error plus sequence) |
| `store_test.go` `TestMemoryStore_LiveStreaming` | not applicable to B1 | live; MAPPING.md row of live tests (ported by slice M2); B1 has no stream route |
| `store_extended_test.go` `TestStore_EventMatchesSingleFilter`, 9 cases | ported | store: `gotoes-memorystore` `query::tests` (MAPPING.md same row) |
| `store_extended_test.go` `TestQueryEvents_MultipleFilters` | ported | store: `query::tests`; route: `query_tests::given_filters_and_options_then_only_the_events_they_select_are_sent` (ns1 or ns2 selects only those events; ns3 excluded) |
| `store_extended_test.go` `TestHistoricalStream_GetChannel` | ported (slice M2) | `gotoes-memorystore` `traits::tests`; MAPPING.md row "TestHistoricalStream_GetChannel ..." |
| `store_extended_test.go` `TestStore_AddEvent_Errors` | not applicable | MAPPING.md row "TestStore_AddEvent_Errors": no Rust form (a payload without a schema name does not compile) |
| `store_extended_test.go` `TestStore_WaitForSequence`, `TestLiveStream_GetChannel`, `TestLiveStream_GetChannelWithOptions` | not applicable to B1 | live / wait; MAPPING.md live-tests row (slice M2); not exposed by B1's routes |
| `batch_test.go` `TestAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences` | ported | store: `append::batch_tests`; route: `batch_tests::given_an_empty_batch_then_the_answer_has_no_sequences` |
| `batch_test.go` `TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged` | ported | store: `append::batch_tests` (Go's missing aggregate ID); route: `batch_tests::given_a_later_event_the_store_refuses_then_nothing_is_stored_and_the_next_sequence_is_unchanged` (uses a reserved key, because the wire refuses a missing aggregate ID before the store) |
| `batch_test.go` `TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing` | ported | store: `append::batch_tests`; route: `batch_tests::given_a_key_repeated_with_other_content_inside_the_batch_then_it_is_a_conflict_at_sequence_0` |
| `batch_test.go` `TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing` | ported | store: `append::batch_tests`; route: `batch_tests::given_a_key_stored_with_other_content_then_it_is_a_conflict_with_the_stored_sequence` (also checks that the next sequence is 2) |
| `batch_test.go` `TestAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence` | ported | store: `append::batch_tests`; route: `batch_tests::given_a_reference_to_an_earlier_event_then_the_stored_data_holds_its_sequence` |
| `batch_test.go` `TestAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_ThenStoresEquivalentEvents` | ported | store: `append::batch_tests` |
| `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`, run by `memorystore` `TestReservedKeyContract`): AddEvent and AddEventBatch x {watermark, system} | ported | store: `gotoes-memorystore` `append::seq_ref_tests` (the AddEvent and AddEventBatch cases) and `traits::tests` (AppendEventFromSnapshot); `gotoes` `reserved_key::tests` (the text naming the key); route: `append_tests::given_a_reserved_key_then_it_is_reserved_key_naming_it_and_nothing_is_stored`, which covers both keys (`system` and `watermark`) and asserts that the message contains `namespace "system", aggregate type "<key>" is reserved`, Go's `RefuseReservedKey` text naming the key (`internal/store/reserved_key.go:25`); also `batch_tests::given_a_later_event_the_store_refuses_...` |
| `idempotency_conflict_test.go` `TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch` (the reason) | ported | store: MAPPING.md same row (4 tests); route: `append_tests::given_a_retry_with_other_content_then_it_is_idempotency_conflict_with_the_reason` (`payload differs`, `schema type differs`) |

Result: no Go test or table case is missing or weakened.

## Rust assertions that no Go test or Go source supports

1. **Refusal of `at_least_sequence` 0 and of `to_sequence` below 1.** Go's `ValidateQueryOptions` accepts both. These tests assert this port's refusals (`AtLeastSequenceZero`, text `QueryOptions.AtLeastSequence of 0 is not accepted`; `ToSequenceBelowOne(n)`, text `QueryOptions.ToSequence must be 1 or above; it is n`, answered 400 `invalid_query_options`):
   - `options_tests::given_a_negative_at_least_then_it_is_refused_with_gos_text_and_zero_with_this_ports`
   - `options_tests::given_a_to_sequence_below_one_then_it_is_refused_and_one_is_kept`
   - `options_tests::given_a_live_query_then_its_start_and_to_sequence_are_read_as_for_a_historical_one` (its last assertion)
   - `table_tests` (the 70 `RefusedHereOnly` cases)
   - `gotoes-server` `query_tests::given_a_to_sequence_of_0_then_it_is_invalid_query_options_with_this_ports_text` (its comment says no Go test covers it and that Go accepts the value)

   Since 520d182 the same holds for a `latest_n` above `u32::MAX` (`LatestNTooLarge`, text `QueryOptions.LatestN must be at most 4294967295; it is n`, in `options_tests::given_a_latest_n_above_u32_max_then_it_is_refused_with_this_ports_text` and the kinds list of `options_tests::given_a_refusal_then_its_store_kind_is_other_and_it_has_no_source`); `TIDY.md` "2026-12-05, slice B1" item 3.

   MAPPING.md (area B conversion and error rows) records this as the port's choice. `TIDY.md` "2026-12-05, slice B1" item 2 leaves the decision to the founder. Go's two stores disagree on a `ToSequence` of 0, so no Go behaviour can be ported as it stands. This does not fail the review, but the assertions will change if the founder decides otherwise.

2. **Misleading test name: resolved.** In the first round, `query_tests::given_options_go_refuses_...` included `{"to_sequence": 0}`. That case is now a separate test named for the port's refusal (above), and `given_options_go_refuses_...` holds only Go's two refusals, each with Go's exact text.

3. **Wire and protocol behaviour** (`query::decode_tests`, `routes::error_body_tests`, `gotoes-protocol` `error_body::tests` (`ErrorKind::store_error_kind`, MAPPING.md section 10 row, factoring findings 64 and 86), `routes::scripted_tests` / `scripted_answer_tests`, `append_tests::given_a_body_that_breaks_then_it_is_invalid_request_not_body_too_large`, `query_tests::given_an_event_that_cannot_be_written_then_its_internal_line_is_the_last`, `gotoes-dev-server` `tests/serving.rs`, the body and batch-size limits, 404 for an unknown path or method, NDJSON line framing, the `MAX_SEQUENCE` checks, `gotoes::encoded_payload::tests`) comes from PROTOCOL.md (W2's copy of section 6) and the approved MAPPING.md rows, not from Go. The test files say so. No Go behaviour is contradicted. `EncodedPayload`'s order of checks follows Go's `PrepareBatchEvent`. `MarkerRepeated` is this port's (MAPPING.md, the `push_encoded` row).

## Notes

- First round's note on the route reserved-key test: resolved at 226ac44 (both keys, the store's text asserted).
- `append_tests.rs` cites `TestReservedKeyContract`, the Go test function that runs `RunReservedKeyContract`. The citation is correct.
- The header comments of `options_tests.rs` and `table_tests.rs` now correctly say that `query_options_test.go` holds only `TestResolveTimeStart`, which is ported in `gotoes`.
- The tests added in `encoded_payload/tests.rs` (the batch position of `MarkerRepeated`; a store error that gives only its kind; a marker repeated after another reference) test this port's `EncodedPayload` and `StoreError` defaults (MAPPING.md rows), not Go behaviour. None contradicts Go.
