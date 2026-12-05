Commit: 1c47b1f5b3c605f4e5882a05a7786fb5e46a025d
Verdict: pass

# Fidelity review, slice I6

Base a2189b5cd3c24ec212f88ced9d5c78c834421989, Go reference `gotoes` at d9c89c7.

## Method

- I read every changed test file in `git diff a2189b5 a0e5fe7`: the gotoes, gotoes-authorise and gotoes-postgres unit tests, the `tests/public_api*.rs` files, and the one gotoes-protocol change.
- I listed every `func Test*` in the Go files named in the brief and found the Rust test that names each one in a `// Go:` comment. I counted those references at the base and at the commit. Every Go test name has the same number of Rust references at both commits, so no ported test was removed or lost its Go link.
- Three test functions were renamed. Each one keeps its assertions or adds to them: `given_an_empty_agent_when_encoded…` became `given_no_agent_or_an_empty_one_when_encoded…`, `given_each_refusal_of_a_marker_source_then_its_text_is_gos` became `given_each_failure_of_a_marker_source_then_its_text_is_gos`, and `…the_refusal_holds_its_text` became `…the_refusal_holds_its_error`.
- No golden file changed. I ran `cargo test` for gotoes, gotoes-authorise and gotoes-protocol, and the gotoes-postgres unit tests for filter_sql, internal_row, append::tests and buffer. All passed.

## Go tests and their status

| Go test (file) | Status | Rust test |
|---|---|---|
| TestMatchesFilters_GivenTheFilterContract_WhenEachFixtureIsTested_ThenItSelectsTheContractsEvents (store/filter_match_test.go) | ported | gotoes `filter::tests::given_the_filter_contract_when_each_fixture_is_tested_then_it_selects_the_contracts_events`. The golden filters are read as Go reads them: `[]` is `Owners::Any` and `""` is namespace `None`. |
| TestMatchesFilter_GivenOneFilter, every table case (store/filter_match_cases_test.go) | ported | `filter::tests::given_an_empty_filter_or_a_namespace_when_matched_then_the_namespace_decides` and the tests beside it (owners, wildcard, schema types, aggregate type/ids, every field but one, list positions in `list_tests.rs`). The only changes are types. Every case and expected result is the same. |
| TestMatchesFilters_GivenSeveralFilters (same file) | ported | `filter::tests::given_several_filters_when_matched_then_any_one_matching_is_enough` |
| TestFindSeqRefMarkers_* (6 tests, store/seq_ref_find_test.go) | ported | `seq_ref::find_tests::{given_two_markers_in_nested_data…, given_a_marker_encoded_beside_other_keys…, given_a_marker_missing_from_the_data…, given_the_marker_digits_elsewhere…, given_the_only_occurrence_inside_a_longer_token…, given_no_markers_when_found…}`. These are unchanged. |
| TestRandomSeqRefMarker_GivenManyDraws… (store/seq_ref_markers_test.go) | ported | `seq_ref::markers_tests::given_many_draws_when_drawn_then_each_is_sixteen_digits_inside_the_range` |
| TestSeqRefMarkers_GivenASourceThatRepeatsOnce… | ported | `markers_tests::given_a_source_that_repeats_once_when_two_are_taken_then_the_repeat_is_skipped` (`next` became `draw`) |
| TestSeqRefMarkers_GivenASourceStuckOnOneValue… | ported | `markers_tests::given_a_source_stuck_on_one_value_when_a_second_is_taken_then_refuses_after_the_bounded_draws`. It still asserts the exact variant, Go's text and the draw count. |
| TestSeqRefMarkers_GivenASourceOutsideTheRange…, every case | ported | `markers_tests::given_a_source_outside_the_range_when_taken_then_refuses` |
| TestSeqRefMarkers_GivenASourceThatFails… | ported | `markers_tests::given_a_source_that_fails_when_taken_then_returns_its_error` |
| TestPatchSeqRefMarkers_* (5 tests, store/seq_ref_patch_test.go) | ported | `seq_ref::patch_tests::{given_two_markers_in_nested_data…, given_no_markers…, given_a_marker_naming_a_position_without_a_sequence…, given_a_span_not_holding_the_marker…, given_a_span_past_the_data…}`. Inputs and expected results are the same, with the sequences built as `Seq`. |
| golden/seq_ref.json `patch` cases (79) | ported, all 79 | `seq_ref::table_tests::given_each_patch_case_when_patched_then_the_result_is_gos`. Every case runs through the private `patch` that `patch_seq_ref_markers` delegates to, and the refused count is still asserted at 54. The 76 cases whose sequences are all 1 or more also run through public `patch_seq_ref_markers`, which must give the same result; that count is asserted at 76. The 3 cases with a sequence below 1 have no `Seq` form. That is not applicable at the public level, as MAPPING.md's `store.PatchSeqRefMarkers` row records. I checked the counts with golden/seq_ref.json: 79 cases, 76 with every sequence at least 1, and 54 refused. |
| golden/seq_ref.json byte-quoting rows (256) | ported | `table_tests::given_each_byte_in_a_span_when_patched_then_the_refusal_quotes_it_as_go_does`. The only change is that the sequences are now `Seq`. |
| store.SeqRefsAsWritten (store/seq_ref_patch.go; no Go test of its own) | ported through its callers | Go's only test of it is TestPrepareBatchEvent_GivenReferencesToTwoPositions…AsWritten… (postgresstore/append_statement_as_written_test.go). Its Rust test is gotoes-postgres `append::tests::prepare_tests::given_references_to_two_positions_when_prepared_then_as_written_is_the_payload_as_the_caller_encoded_it`, which now calls `seq_refs_as_written`. The new tests in `patch_tests.rs` and `public_api_seq_ref.rs` check Go's rule: positions `0..position` stand for the sequences, and a later reference is `NoSequence { assigned: position }`, which matches Go's `%d sequences are assigned`. |
| TestPrepareBatchEvent_* (4 tests, store/prepare_batch_event_test.go) | ported | `prepare::reference_tests::{given_nested_and_list_references…, given_a_reference_to_the_events_own_position_or_later…, given_a_payload_carrying_a_markers_digits…, given_a_marker_source_that_fails_when_prepared_then_refuses_naming_the_event}`. They now call the shared `prepare_using`, with the same owner (`shipper-1`) and the same time. The one difference is that `reference_tests` used the default owner `"default"` and now uses `shipper-1`, which none of their assertions read. |
| TestIdempotencyConflictReason_GivenStoredAndPreparedContent…, every case (store/idempotency_test.go) | ported | `idempotency::tests` (the cases following the `// Go:` comment) and `idempotency::table_tests::given_each_case_of_the_table_when_classified_then_the_reason_is_gos` (golden/idempotency.json). The inputs are now passed as `EventContent`, with the same values and the same expected reason. |
| TestEvent_JSONMarshaling (event/event_test.go) | ported | `event::tests::given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept` and the golden/events.json tests. The expected agent is now `Some("cli/1.2")`. |
| TestEvent_TypeSafety | ported | `registry::tests::given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` and `…given_an_event_of_another_type_when_matched…` |
| TestStreamState_BufferOperations | not applicable | MAPPING.md row "`StreamState.BufferedEvents`, …", which is left out |
| TestEventMetadata_WithErasureConfig (event/erasure_test.go) | ported | `event::tests::given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept` and `given_no_erasure_when_encoded_then_the_erasure_field_is_absent` |
| TestEventSeqRef_JSONMarshaling, _InStruct, _ZeroValue (event/event_seq_ref_test.go) | ported | `payload::tests::{given_a_reference_when_encoded_and_decoded…, given_a_reference_in_a_struct…, given_the_default_reference…}`. `TransitionCompleted` moved to `fixture_tests.rs` and its fields are unchanged. |
| TestCloneSharesNoPointer (event/clone_test.go) | not applicable | MAPPING.md row "`EventMetadata.Clone`" |
| TestResolveSeqRefs_* (7) and TestResolveSeqRefsWith_GivenThreeReferences… (registry/seq_ref_test.go) | ported | `prepare::resolve_tests` (each names its Go test). These are unchanged except that they use the shared fixture and `prepare_using`. |
| TestResolveSeqRefsWith_GivenAResolverThatRefuses… | ported | `resolve_tests::given_a_marker_source_that_refuses_when_prepared_then_the_walk_stops_at_its_first_error`. The source's refusal is now `MarkerSourceRepeats` instead of a `Draw` string. The test still asserts the full text passed through unchanged and exactly one draw, which is what Go asserts (`EqualError`, `calls == 1`). |
| TestClient_GivenGrantAndClientFilters…, all six cases (authorise/client_test.go) | ported | `read_filters::tests` (one test per case, each naming its Go case). The filters are built with setters; `go_owners` maps Go's `[]` to `Any`, and `with_namespace("")` gives `None`, as Go reads `""`. |
| TestClient_GivenInvalidGrant…, all six cases | ported | `read_filters::tests::given_an_invalid_grant_then_it_is_refused`. It still asserts the exact variant for each case. `[""]` and `["*"]` stay `Owners::Only`, so they are still refused as non-concrete. |
| TestClient_GivenQueryLimitExceeded…, all five caps | ported | `read_filters::tests::given_more_branches_than_the_limit…`, `given_more_selector_values_than_the_limit…`, `given_nine_granted_and_eight_requested_branches…` |
| golden/read_filters.json, every case | ported | `read_filters::table_tests`. The golden filters are converted through `go_owners` and `with_namespace`, which is Go's reading. |
| Other authorise tests (resolver error, append, batch, get by sequence, client_write_test.go, filter_map*_test.go, read_scope_test.go, write_scope_test.go) | not applicable | MAPPING.md row "`authorise.Client`, the resolvers, filter/map, write scope, origin", which is not yet mapped. These have had no Rust form since before the base. |
| Go's filterConditions (postgresstore/query_builder.go) as replayed by the filter_sql tests (golden/filter_contract.json and the 3000 generated filters) | ported | gotoes-postgres `filter_sql::tests`. The generator now builds a Go-shaped `GoFilter`, computes Go's expected conditions from that, and converts it with Go's reading. This is a stronger check than before, when Go's expectation was computed from the Rust filter. |
| TestQueryBuilder_SingleFilter, TestQueryBuilder_MultipleAggregateIDs, TestBuildQuery_GivenFromTime…, TestBuildQuery_GivenPerBranchBoundaries… (postgresstore/query_builder*_test.go) | not applicable | MAPPING.md row "the rest of `query_builder.go` …", which is not yet ported. These have had no Rust form since before the base. |
| TestFilterContract_GivenAPostgresStore_* (postgresstore/filter_contract_test.go) | not applicable | MAPPING.md rows "`matchesQuery` …" and the query-builder row (none yet). The SQL text is checked by `filter_sql::tests`. |
| TestWatermark_GivenAnUndecodableCheckpoint…, …IdAndPayloadDisagree… (postgresstore/reserved_key_test.go) | ported | `gotoes-postgres checkpoint::tests::{a_payload_that_does_not_decode_fails_the_read_naming_the_row, an_id_and_a_payload_that_disagree_fail_the_read_naming_the_row}`. These are untouched by this slice. |
| TestWatermark_GivenARowOfAnotherSchemaType… (same file) | not touched by this slice | It had no Rust reference at the base and has none now. It concerns watermark reads, not `check_reserved_key`. |
| Reserved key rule (golden/reserved_keys.json; Go has no `internal/store/reserved_key_test.go`) | ported | `reserved_key::tests` and `generated_tests::check_key`. The only change is the rename `refuse_reserved_key` to `check_reserved_key`, with the same cases and results. |

## Changed assertions I checked for weakening

None asserts less than before.

- **Assertions moved off `SeqRefError::MarkerSourceRepeats`.** That variant moved to `DrawMarkerError`, so several assertions now use `SeqRefError::MarkerMissing`: in `append/tests/text_tests.rs`, `prepare/error_tests.rs` and `error/tests.rs`. Each now asserts the exact text where it used `format!("{}", …)` before. `MarkerSourceRepeats` is asserted as a `DrawMarkerError` alongside these.
- **The `Draw(String)` refusal became `RandomSource(RandomSourceError)`.** The tests assert Go's text `draw a sequence reference marker: <cause>`. They also now assert that `source()` is the kept error, which Go's `%w` gives.
- **The public test no longer builds a `Draw` refusal.** `public_api_seq_ref.rs` cannot build one, because `RandomSourceError` has no public constructor. The variant is still matched by name in `draw_fields`, and its text and source are asserted in the unit tests.
- **`intersection_tests.rs::given_no_client_filter_then_the_result_is_the_grant_unshared` pushes through `if let Owners::Only`.** Without a guard that would skip silently for `Any`. Here the copy was asserted equal to a grant holding `Only` of three owners just before, so the push always runs.

## Rust tests asserting behaviour that no Go test supports

Each of these has a MAPPING.md row that records it, so none counts against the verdict.

| Test | Behaviour | Row |
|---|---|---|
| `filter::owners_tests::*`, `authorise read_filters::owners_tests::*`, `filter_sql::tests::given_an_empty_list_of_owners…` | `Owners::Only(vec![])` matches no owner. A grant refuses it as having no owner, a client filter refuses it as naming owners, and its SQL is `FALSE`. | `Filter.Owners` / `Owners` (A-3) |
| `filter::owners_tests::given_an_empty_namespace_written_in_the_field…`, `authorise owners_tests::given_an_empty_namespace_value_then_it_intersects_as_a_value`, `filter_sql::tests::given_an_empty_namespace_value…` | `namespace: Some("")` is a value. | `gotoes.Filter` (A-2) |
| `filter::owners_tests::given_each_setter…`, `…called_twice…`, `…empty_namespace_to_the_setter…`, `…empty_lists_from_the_setters…` | The filter setters | "building a `Filter`" |
| `event::tests::given_no_agent_or_an_empty_one…`, `given_an_empty_agent_or_none_when_decoded…`, `given_an_origin_built_with_an_agent…` | Agent `""` and `None` are one value, and `null` is refused. Go accepts `null` as the zero value. | `Origin`; "decoding JSON with a field absent or `null`" |
| `event::builder_tests::*` | `EventMetadata::new`, `with_erasure` | "building an `EventMetadata`" |
| `idempotency::reason_tests::*`, `public_api_idempotency::given_only_public_items_then_a_reason_is_read_from_its_text`, `error::tests::given_a_wrapped_reason_refusal…` | `FromStr`, `as_str`, padding `Display` and `ParseConflictReasonError` | `store.IdempotencySchemaTypeReason…`; `ParseConflictReasonError` |
| `error::tests::given_a_wrapped_draw_failure…`, `seq_ref::error_tests::given_each_failure_of_a_marker_source…` | `DrawMarkerError` / `RandomSourceError` source and kind | "the errors of drawing a marker" and the `gotoes::Error` row |
| `seq::data_model_tests::given_an_i64_of_the_data_model_when_decoded…` | `Seq` decodes only from an `i64` of at least 1 | `EventMetadata` (seq is `Seq`); TIDY "2026-12-03, slice I1" item 8 |

## Second round (dd367a71cb905a682e12074e5eb43e6ca8a9ee83)

Change since a0e5fe76a69dc1e45c2b22d133bf5a82f1f2d2bf, outside `reviews/`: the doc comment of `PrepareCause::MarkerSource` in `crates/gotoes/src/prepare/error.rs`, and the `DrawMarkerError` and `ParseConflictReasonError` rows of `MAPPING.md` (each now says why the type is not `#[non_exhaustive]`). No test file, golden file or library behaviour changed, and no `MAPPING.md` row used above as a reason for "not applicable" changed in substance. Every status in the table above stands; nothing is missing or weakened.

## Third round (64c0d22ceee2228b22c7fa30af8cf8f57d3ed463)

This commit merges origin/main at e2e18a6 (slices I3 and tidy T5) into slice-I6 at dd367a7. Two files conflicted: `TIDY.md` and `crates/gotoes-postgres/src/append/prepared.rs`.

- **Main's tests are unchanged.** I compared `git diff dd367a7 64c0d22 -- crates golden` with `git diff a2189b5 e2e18a6 -- crates golden`. Both cover the same 67 files with the same line counts. Apart from blob hashes and hunk offsets, they differ in one line, the import in `prepared.rs`: the merge has `use gotoes::{EventKey, PreparedEvent, seq_refs_as_written};` where main has `use gotoes::{EventKey, PreparedEvent, patch_seq_ref_markers};`. That line combines I6's rename with main's import list. The call at line 87 is I6's `seq_refs_as_written(…, position)`. No test file main brought was changed by the merge.
- **No slice-I6 test was lost or weakened.** I compared `git diff a2189b5 dd367a7 -- crates golden` with `git diff e2e18a6 64c0d22 -- crates golden`. Both cover the same 70 files, with 2289 insertions and 936 deletions. They differ only in blob hashes, the context of that one import line, and hunk offsets in `prepared.rs` and `database_tests/append_tests/order_tests.rs`, which both sides edit. The edits themselves are the same, so every test I6 added or changed is in the merge byte for byte.
- **Main's tests still hold against I6's changes.** `cargo nextest run --workspace` at 64c0d22, with the PostgreSQL setup script, ran 1069 tests and all passed, including the database tests and the gotoes-protocol, gotoes-server and gotoes-postgres tests brought by I3 and T5.
- **The reasons for "not applicable" are still in place.** Each `MAPPING.md` row cited above is still present at 64c0d22 (`StreamState.BufferedEvents`, `EventMetadata.Clone`, `authorise.Client`, `query_builder.go`, `matchesQuery`, `store.PatchSeqRefMarkers`), and the merge did not change any of them.

Every status in the table above stands. Nothing is missing or weakened.

## Fourth round (1c47b1f5b3c605f4e5882a05a7786fb5e46a025d)

Commits since 64c0d22: cc2415b and 1c47b1f, both documentation. `git diff 64c0d22 1c47b1f -- . ':!reviews'` changes two files, one line each:

- `MAPPING.md`, row `ErasureConfig`: the reason it stays exhaustive now says that slice I6's brief kept its change to `gotoes-protocol` to one list, because slice I3 was changing that crate at the time. The signature, derives and the rest of the reason are unchanged.
- `TIDY.md`, "2026-12-05, slice I6", item 4: the same reason, and the line references are corrected to `src/append.rs:117,136` and `src/time_text.rs:66`. I checked that the `ErasureConfig { … }` literals are at those lines in `crates/gotoes-protocol`.

No `.rs`, golden or `Cargo.toml` file changed (`git diff --name-only 64c0d22 1c47b1f -- '*.rs' '*.json' '*.toml'` is empty), so no test was added, removed or changed. The `ErasureConfig` row is not cited as a reason for "not applicable" in the table above. The TIDY item cited above ("2026-12-03, slice I1", item 8) is unchanged. I did not run the test suite for this round, as instructed; the code under test is the same as at 64c0d22, where it passed.

Every status in the table above stands. Nothing is missing or weakened.
