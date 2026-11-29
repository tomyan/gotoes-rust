Commit: 42dfd39ef1ca60bd3d82f6de40050c55a8879148
Verdict: pass

Slices A2 (event model JSON), A3 (filters and filter matching) and A4 (query options and their validation), reviewed together.
Base commit: b9690d5651bb93369c0a19cb133e331034eb542d. Go reference: `/home/user/gotoes` (HEAD efa22193a5ac, tree f46304e7, the same tree as 9bdd029, which `golden/SOURCE` records).
Rust tests: `crates/gotoes/src/event/shape_tests.rs`, `crates/gotoes/src/{event,filter,query_options,rfc3339}/tests.rs`, `crates/gotoes/src/filter/list_tests.rs`, `crates/gotoes/src/query_options/resolve_tests.rs`, `crates/gotoes/src/query_options/table_tests.rs` and the integration test `crates/gotoes/tests/public_api.rs`; 105 tests (96 in the crate, 9 in the integration test), all pass at f599af3, whose `crates/` this commit has unchanged (`cargo test -p gotoes`).
Reference files: at f599af3 I ran `golden/gen/main.go` in a fresh scratch copy of the Go checkout. All four files, `events.json` (16 cases), `filter_contract.json`, `times.json` (48 cases) and `query_options.json` (3,072 cases), come out byte for byte as committed. `golden/` is unchanged between f599af3 and this commit, and the files were not regenerated again.

This report replaces the reviews of ba800c7, f69e374, 5e1b1c6, 441bd13, cef9c81, f5de904, 6050335, 0920ec6, c9f86f4, d5e3a29 and e7ad7e3. Since ba800c7 no ported Go test was removed or changed: every Rust test named in the three tables of Go tests below is as it was. The edits to existing test lines are these. In `rfc3339/tests.rs` the pinned count went from 39 to 48, the list of strings refused though Go accepts them grew from three to five, and one test was renamed to match. In `query_options/tests.rs` the helper `with` became `pub(super)`, and one test with no Go counterpart, added after ba800c7, was removed in c3022a4 (see "Tests added since ba800c7"). Everything else is added tests. Between 5e1b1c6 and this commit the test files have additions only (seven tests), and no golden file changed. Between 441bd13 and this commit one commit, cef9c81, adds four tests and changes no existing test line, no library code and no golden file. Between cef9c81 and this commit one commit, f5de904, adds eleven tests; the only changes to existing test lines make eight helpers in `filter/tests.rs` `pub(super)`, and the only change to library code declares the new test module `list_tests`. Between f5de904 and this commit, 841bd25 changes library code (the event types decode from a JSON object only, through `object_only.rs`, and their `Serialize` and `Deserialize` are now written by hand over the derived functions) and adds four tests; no existing test line changed. The ported tests still pass over the changed code, and so does the byte-for-byte comparison with the 16 cases of `golden/events.json`, which exercises the new encoding and decoding path. Between 6050335 and this commit, f7d00da adds three tests and one `use` line in `filter/list_tests.rs`; no other test line, no library code and no golden file changed. Between 0920ec6 and this commit, ac35a80 adds four tests and one `use` line in `query_options/resolve_tests.rs`; no other test line, no library code and no golden file changed. Between c9f86f4 and this commit, 2c971c7 adds `table_tests.rs` (two tests), one test in `resolve_tests.rs`, the generator code for `golden/query_options.json` and that file; the only library change declares the new test module. No existing test line changed. Between d5e3a29 and this commit, e7ad7e3 adds `event/shape_tests.rs` (two tests) and makes the helpers `full_event` and `decode` in `event/tests.rs` `pub(super)`; the only library change declares the new test module. No golden file changed. Between e7ad7e3 and this commit, f599af3 adds one test and one more value (a string of digits) to the wrong-type table in `event/shape_tests.rs`, adds two strings to the times table (the pinned count goes from 46 to 48), and rewords one `MAPPING.md` row; no library code changed.

This commit is f599af3 plus three commits that change only `.claude/agents/test-adversary.md`, `FACTORY.md` and the reports under `reviews/A4/`. `git diff --stat f599af3 42dfd39 -- crates golden` is empty, and so is the same diff for `MAPPING.md` and `scripts/`: no code, test, golden file or mapping row changed. The findings below are those of the review of f599af3 and hold for this commit unchanged; the tests were not run again.

Nothing is missing or weakened. Nine Go tests or subtests are out of scope, each by a row in `MAPPING.md`. One ported case differs from Go in one input field that does not decide the result (observation 1).

## A2: event model JSON

| Go file | Go test or case | Status | Rust test, or reason |
|---|---|---|---|
| `event_test.go` | `TestEvent_TypeSafety` | later slice (A2c) | Its assertions go through `AssertEventType`. `MAPPING.md` row `AssertEventType`: not yet mapped, slice A2c. |
| `event_test.go` | `TestStreamState_BufferOperations` / `TakeEvent` | not applicable | `MAPPING.md` row `StreamState.BufferedEvents, TakeEvent, TakeEvents, PeekEvents`: left out; the row names this test. |
| `event_test.go` | `TestStreamState_BufferOperations` / `TakeEvents` | not applicable | Same row. |
| `event_test.go` | `TestStreamState_BufferOperations` / `PeekEvents` | not applicable | Same row. |
| `event_test.go` | `TestEvent_JSONMarshaling` | ported | `given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept`. Seq 1, id `evt-123`, created 2024-01-01T12:00:00Z, payload of two strings and the float 45000.0; domain names renamed. Compares the whole metadata and payload, where Go compares three fields. |
| `erasure_test.go` | `TestEventMetadata_WithErasureConfig` / "should serialize erasure config when present" | ported | `given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept`. A fixed UTC expiry in place of `time.Now().Add(time.Hour)`; one equality covers Go's three checks (erasure present, expiry present, expiry equal). |
| `erasure_test.go` | `TestEventMetadata_WithErasureConfig` / "should omit erasure field when nil" | ported | `given_no_erasure_when_encoded_then_the_erasure_field_is_absent`. |
| `clone_test.go` | `TestCloneSharesNoPointer` | not applicable | `MAPPING.md` row `EventMetadata.Clone`: `#[derive(Clone)]`; the row names this test as having no Rust form. See observation 2. |
| `event_seq_ref_test.go` | `TestEventSeqRef_JSONMarshaling` | later slice (A6) | `MAPPING.md` row `EventSeqRef`: not yet mapped, slice A6. |
| `event_seq_ref_test.go` | `TestEventSeqRef_InStruct` | later slice (A6) | Same row. |
| `event_seq_ref_test.go` | `TestEventSeqRef_ZeroValue` | later slice (A6) | Same row. |

## A3: filters and filter matching

The Go event is seq 1, id `test-1`, schema type `order_placed_v1`, aggregate `order` / `order-123`, namespace `orders`. The Rust event is the same with `quote_received_v1`, `quote` / `quote-123`, `delivery`, and an owner `team:demo` (Go's is empty; no case below sets `owners`, so the owner does not bear on any of them).

| Go file | Go test or case | Status | Rust test |
|---|---|---|---|
| `filter_match_test.go` | `TestMatchesFilters_GivenTheFilterContract_...` over `filtercontract.Cases()`: no filters; empty filter; one owner; two owners; owner wildcard; owner and wildcard; owner matching nothing; empty owners with namespace; namespace; aggregate type; aggregate IDs; schema types; owner and schema type in one filter; owner and namespace in one filter; either of two filters (15 cases, 5 fixtures) | ported | `given_the_filter_contract_when_each_fixture_is_tested_then_it_selects_the_contracts_events`. Reads `golden/filter_contract.json`, which the generator writes from `filtercontract.Fixtures()` and `Cases()`; the counts 5 and 15 are pinned; the selected IDs are compared in order with `want_ids`, a stricter comparison than Go's `fmt.Sprint` of both. |
| `filter_match_cases_test.go` | `TestMatchesFilter_GivenOneFilter` / Empty filter matches all | ported | `given_an_empty_filter_or_a_namespace_when_matched_then_the_namespace_decides` |
| | / Namespace match | ported | same test |
| | / Namespace mismatch | ported | same test (`billing` for `payments`) |
| | / Schema type match | ported | `given_schema_types_when_matched_then_the_events_must_be_listed` (two listed, the event's first) |
| | / Schema type mismatch | ported | same test |
| | / Aggregate type match | ported | `given_an_aggregate_type_when_matched_then_it_must_equal_the_events` |
| | / Aggregate type mismatch | ported | same test |
| | / Aggregate ID match | ported | `given_aggregate_ids_when_matched_then_the_events_must_be_listed` (`-123`, `-456`) |
| | / Aggregate ID mismatch | ported | same test (`-456`, `-789`) |
| | / Combined filter all match (AND logic) | ported | `given_several_fields_in_one_filter_when_matched_then_all_must_match` (namespace, schema type, aggregate type, aggregate ID) |
| | / Combined filter partial match (AND logic) | ported | same test. See observation 1. |
| `filter_match_cases_test.go` | `TestMatchesFilters_GivenSeveralFilters` / No filters matches all | ported | `given_several_filters_when_matched_then_any_one_matching_is_enough` |
| | / Single filter match | ported | same test |
| | / Multiple filters, first matches (OR logic) | ported | same test |
| | / Multiple filters, second matches (OR logic) | ported | same test (namespace mismatch, then schema type match) |
| | / Multiple filters, none match | ported | same test (namespace mismatch, aggregate type mismatch) |

## A4: query options and their validation

| Go file | Go test or case | Status | Rust test |
|---|---|---|---|
| `query_options_test.go` | `TestResolveTimeStart_..._ThenItUsesOneUTCInstant` / FromTime | ported | `given_from_time_when_resolved_then_it_is_the_same_instant_in_utc`. Same times (05:30 at -7, query start 12:00 at +2); asserts the instant 12:30 UTC, the UTC offset, and `from_interval` cleared. |
| | / FromInterval | ported | `given_from_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc`. 45 minutes; asserts 09:15 UTC, the UTC offset, and `from_interval` cleared. |
| `query_options_at_least_test.go` | `TestValidateQueryOptions_GivenANegativeAtLeastSequence_ThenItIsRefusedNamingTheFieldAndTheValue` | ported | `given_a_negative_at_least_sequence_then_it_is_refused_naming_the_field_and_the_value`. Value -1; the variant and Go's exact text. |
| | `TestValidateQueryOptions_GivenAnAtLeastSequenceOfZeroOrMoreWithEachStartSelector_ThenItIsAccepted` (no selector, SinceSequence 3, LatestN 2, FromNow, FromLatestSchemaType, ToSequence 3, FromPrimary; each with 0 and 7) | ported | `given_an_at_least_sequence_of_zero_or_more_with_each_start_selector_then_it_is_accepted`. The same 7 cases and both values. |
| | `TestValidateQueryOptions_GivenAtLeastSequenceOnALiveQuery_ThenItIsRefusedNamingTheOption` | ported | `given_at_least_sequence_on_a_live_query_then_it_is_refused_naming_the_option`. Stream with 3; the variant and Go's exact text. |

### Other Go tests that assert the behaviour of the three functions

Found by searching the Go repository for the function names and the four error texts. Each reaches the function through a store or the SSE handler; only the assertion about the function is in scope, and how the error is surfaced (from `Next`, from `NewHandler` with the prefix `SSE QueryOptions:`) belongs to later slices.

| Go file | Assertion about the function | Status | Rust test |
|---|---|---|---|
| `internal/testutil/start_position_contract.go`, `runStartSelectorRejectionContract` | each pair of the five start selectors: "start selectors cannot be combined" | ported | `given_two_start_selectors_when_validated_then_it_is_refused` (every ordered pair, the same selector values) with the text in `given_the_other_refusals_when_displayed_then_the_text_is_gos` |
| same | LatestN with each of the five selectors: the same error | ported | `given_latest_n_when_validated_then_it_is_accepted_alone_and_refused_with_a_start_selector` (LatestN 2 for Go's 1) |
| `internal/testutil/from_latest_schema_type_contract.go` | FromLatestSchemaType with SinceSequence, FromNow, FromTime, FromInterval, LatestN: the same error | ported | the two tests above |
| `sse/config_test.go`, `TestNewHandler_GivenConflictingStartSelectors_...` | FromNow and LatestN; FromNow and SinceSequence; FromTime and FromInterval: error contains the conflict text | ported | the two tests above |
| `internal/testutil/store_lifecycle_cases.go` | Stream, FromNow and SinceSequence are invalid | ported | `given_several_broken_rules_when_validated_then_the_first_in_gos_order_is_returned` (first assertion: the same three with more set) |
| `postgresstore/primary_reads_test.go`, `memorystore/from_primary_test.go` | Stream with FromPrimary: error contains "QueryOptions.FromPrimary applies to historical queries only" | ported | `given_from_primary_when_validated_then_it_is_refused_only_on_a_live_query`, and the whole text in `given_the_other_refusals_when_displayed_then_the_text_is_gos` |
| `postgresstore/at_least_sequence_test.go`, `memorystore/at_least_sequence_test.go` | AtLeastSequence -1: the negative-value text; Stream with AtLeastSequence 1: the live-query text | ported | the two A4 `at_least_sequence` tests above |
| `memorystore/at_least_sequence_test.go` and `postgresstore/at_least_sequence_test.go`, ToSequence below AtLeastSequence | the read is checked against ToSequence (through `AtLeastTarget`) | later slice | A store's action on the options. The function itself is checked by `given_at_least_sequence_when_the_target_is_asked_then_it_is_the_lower_of_it_and_to_sequence`. |
| `postgresstore/query_match_test.go` | calls `ResolveTimeStart` to prepare options; asserts nothing about it | not a test of the function | |

None has an assertion about the three functions without a Rust equivalent.

## Rust tests with no Go test

| Rust test | Supported by |
|---|---|
| event: `given_the_json_go_encodes_...`, `given_go_json_when_decoded_...`, `given_raw_data_...`, `given_an_empty_agent_...`, `given_json_with_a_field_this_type_does_not_have_...`, `given_a_sequence_when_decoded_...`, the two "not RFC 3339" tests | Go source and `golden/events.json` (16 cases, pinned). Go also ignores unknown fields, refuses a sequence above the int64 range and refuses a time that is not RFC 3339. |
| event: `given_json_with_a_required_field_absent_...`, `given_null_for_a_metadata_field_...`, `given_a_field_written_twice_...`, `given_an_optional_payload_type_when_data_is_absent_...`, `..._is_null_...` | **Not Go's behaviour.** Go leaves an absent or `null` field at its zero value and takes the last of a repeated field. Each is a recorded divergence with a `MAPPING.md` row (status: proposed). |
| rfc3339: the four tests over `golden/times.json` | `golden/times.json` (48 cases, pinned). Five strings Go's decoder accepts are refused: **not Go's behaviour**, recorded in the `MAPPING.md` row "times in JSON: decoding", and a test checks that Go accepts each of the five. |
| filter: `given_owners_when_matched_...` | Go source (`MatchesFilter`, `OwnerWildcard`) and the contract's owner cases. |
| query options: `given_no_options_or_one_start_selector_...`, `given_from_primary_...` (historical accepted), `given_the_other_refusals_when_displayed_...`, `given_several_broken_rules_...`, `given_no_time_selector_when_resolved_...`, `given_at_least_sequence_when_the_target_is_asked_...` | Go source, `internal/store/query_options.go`: the rules, their order, the texts and `AtLeastTarget` read the same. |

## Tests added since ba800c7

None is contradicted by a Go test or by the Go source, except where a `MAPPING.md` row with status "proposed" records the difference.

| Rust test | Supported by |
|---|---|
| event: `given_null_for_a_metadata_field_...`, two added assertions (`erasure: null` refused, `origin.agent: null` refused) | **Not Go's behaviour** (Go leaves a `null` field at its zero value). `MAPPING.md` row "decoding JSON with a field absent or `null`", which now says `null` is refused for the fields that may be absent. |
| filter: `given_every_field_set_when_one_field_alone_differs_...`, `given_a_value_that_is_a_prefix_...`, `given_a_value_that_differs_only_in_case_...`, `given_an_owner_that_contains_the_wildcard_character_...`, `given_an_empty_aggregate_type_that_is_set_...`, `given_three_filters_when_only_the_last_matches_...` | Go source, `internal/store/filter_match.go`: every comparison is `==` or `slices.Contains` on whole strings, the wildcard is the string `"*"` and nothing else, and a non-nil `AggregateType` is compared even when empty. |
| query options: `given_a_selector_holding_a_zero_or_empty_value_then_it_still_counts_as_set` | Go source: `ValidateQueryOptions` counts a selector by `!= nil`, and `LatestN` likewise, whatever the value. |
| query options: `given_latest_n_on_a_live_query_then_it_is_accepted`, `given_from_primary_on_a_live_query_with_other_options_...`, `given_another_negative_at_least_sequence_...` (-42) | Go source: no rule joins `LatestN` and `Stream`; one start selector with `FromPrimary` and `Stream` reaches the `FromPrimary` rule; the text is formatted with `%d`. |
| query options: `given_an_interval_with_a_fraction_of_a_second_...`, `given_both_time_selectors_when_resolved_then_the_interval_is_used` | Go source: `ResolveTimeStart` subtracts the interval as it is, and tests `FromInterval` first. |
| query options: `given_an_interval_reaching_before_the_earliest_time_...`, `given_a_time_whose_utc_form_is_out_of_range_...` | **No Go counterpart**: the inputs are values Go's types cannot hold or the `time` crate cannot convert. `MAPPING.md` row `store.ResolveTimeStart` (proposed) records the nearest-time result. |
| rfc3339: the count 48 and the five refused strings | `golden/times.json` as the generator writes it: Go's decoder accepts `+24:00` and `-24:00` and then fails to encode them (`encoded` is empty). Refusing them is **not Go's behaviour**; `MAPPING.md` row "times in JSON: decoding". |
| rfc3339: the added reference time `2060-01-01T00:00:00Z` | `golden/times.json`: Go accepts it and encodes the same text. |
| rfc3339: `given_a_number_for_a_time_when_decoded_then_it_is_refused` | Go: `Time.UnmarshalJSON` refuses input that is not a JSON string. |
| rfc3339: `given_a_string_that_is_not_a_time_when_decoded_then_the_error_quotes_it` | Go refuses the string too. The error's wording is this port's; no Go test fixes one. |
| event: `given_a_field_name_in_another_case_when_decoded_then_the_field_is_absent_and_refused` (`Seq`, `ID`, `Owner`) | **Not Go's behaviour** (Go matches field names without regard to case). `MAPPING.md` row "decoding JSON whose field names differ in case" (proposed). |
| filter: `given_the_matching_value_as_the_third_of_a_list_then_the_filter_matches`, `given_an_event_with_an_empty_field_then_a_filter_naming_a_value_does_not_match` | Go source, `internal/store/filter_match.go`: `slices.Contains` over the whole list, the wildcard at any position, and an empty event field compared like any other string. |
| resolve_tests: `given_every_other_field_set_when_an_interval_is_resolved_...`, `given_every_other_field_set_when_from_time_is_resolved_...` | Go source: `ResolveTimeStart` changes `FromTime` and `FromInterval` only. The times are those of the ported Go cases (45 minutes giving 09:15 UTC; 05:30 at -7 giving 12:30 UTC). |
| resolve_tests: `given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_...` | Go source: the same instant in UTC. |
| resolve_tests: `given_an_interval_of_centuries_whose_start_is_in_range_...` (300 and 11,000 years) | The interval is subtracted exactly, as Go does for intervals it can hold; both are longer than Go's `Duration` holds. `MAPPING.md` row `store.ResolveTimeStart` (proposed). |
| resolve_tests: `given_a_query_start_before_the_earliest_time_in_utc_...`, `given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping` | **No Go counterpart**: the inputs are outside what the `time` crate converts to UTC. `MAPPING.md` row `store.ResolveTimeStart` (proposed), which now says the interval is subtracted first and the result converted. The second test replaces the removed `given_a_query_start_out_of_range_in_utc_when_an_interval_is_resolved_then_it_counts_from_the_latest_time`, which had the same input and asserted the result of clamping first; subtracting first is the order of Go's `queryStartedAt.UTC().Add(-interval)` for any value Go can hold, where the two orders agree. |
| filter: `given_a_value_with_white_space_around_it_then_it_does_not_match`, `given_a_value_that_is_a_suffix_of_the_events_or_empty_then_it_does_not_match` | Go source, `internal/store/filter_match.go`: whole-string `==` and `slices.Contains`, no trimming; a list holding only `""` is not an empty list, so it must contain the event's value. |
| query options: `given_a_negative_at_least_sequence_with_each_other_option_then_it_is_still_refused` (-5 with SinceSequence, LatestN, FromNow, ToSequence, FromPrimary) | Go source: none of the five alone breaks an earlier rule of `ValidateQueryOptions`, so the negative-value rule is reached. |
| resolve_tests: `given_an_interval_whose_result_is_just_out_of_range_...`, `given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact` | **No Go counterpart**: times at the edge of what the `time` crate holds. `MAPPING.md` row `store.ResolveTimeStart` (proposed), which now says the start is computed as an instant and is exact whenever the crate holds it. For times Go holds, the instant less the interval is what Go's `queryStartedAt.UTC().Add(-interval)` gives; the ported Go cases still pass with the new arithmetic. |
| rfc3339: `given_a_string_with_a_character_of_several_bytes_at_any_position_then_it_is_refused` | Go: none of the strings is RFC 3339, and `Time.UnmarshalJSON` refuses them. |
| rfc3339: `given_a_time_rfc_3339_cannot_write_when_encoded_then_it_is_an_error` | Negative year: Go's `Time.MarshalJSON` also refuses a year outside 0 to 9999. Offset with seconds: **not Go's behaviour** (Go truncates the seconds); `MAPPING.md` row "times in JSON: encoding" (proposed). The UTC time's text is Go's. |
| filter: `given_the_wildcard_character_in_a_field_other_than_owners_then_it_is_an_ordinary_value` | Go source, `internal/store/filter_match.go`: `OwnerWildcard` is consulted in `matchesOwners` only; the other fields compare `"*"` as any string. |
| resolve_tests: `given_a_query_start_with_nanoseconds_when_an_interval_is_resolved_then_they_are_kept`, `given_a_from_time_with_nanoseconds_when_resolved_then_they_are_kept` | Go source: `UTC()` and `Add` keep nanoseconds (`ResolveTimeStart` does not round; `postgresstore` rounds afterwards with its own `roundFromTime`, a later slice). The times are those of the ported Go cases with a fraction added. |
| rfc3339: `given_each_reference_time_when_decoded_as_created_or_as_an_expiry_then_parse_decides` | Asserts that `created` and `erasure.expires_at` are decoded by the same rule as `parse`, which the tests over `golden/times.json` hold to Go less the five recorded strings (`MAPPING.md` row "times in JSON: decoding", proposed). Go also decodes both fields with one decoder, `time.Time`'s. |
| event: `given_null_for_each_metadata_field_when_decoded_then_it_is_refused` (the nine required fields, `origin.actor`, `origin.agent`, `metadata`) | **Not Go's behaviour** (Go leaves a `null` field at its zero value). `MAPPING.md` row "decoding JSON with a field absent or `null`" (proposed). |
| list_tests: `given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches`, `given_an_event_with_each_field_empty_then_a_filter_naming_a_value_does_not_match` | Go source, `internal/store/filter_match.go`: `slices.Contains` over the whole list for owners, the wildcard, aggregate IDs and schema types; a list without the value does not match; an empty event field is compared like any string. |
| query options: `given_latest_n_with_a_start_selector_on_a_live_query_then_it_is_refused` | Go source: the conflict rule of `ValidateQueryOptions` does not look at `Stream`, and comes first. |
| resolve_tests: `given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly` | Go source: `Add(-interval)` is exact to the nanosecond. |
| rfc3339: `given_a_fraction_of_one_to_thirty_digits_then_it_is_accepted_and_cut_to_nine` | Go's time parser accepts a fraction of any length and keeps nine digits; `golden/times.json` records it for 10 and 11 digits (`.1234567891Z`, `.12345678912Z`), and the longer ones rest on Go's standard library source. |
| public_api (5 tests): an event built, encoded and decoded through public items; a filter built and matched; options validated, `at_least_target` of 12 with `to_sequence` 9 giving 9, an interval of one minute resolved; each `QueryOptionsError` variant matched and the -3 text; the defaults equal the values with every field empty | Go source for each value: the lower of `AtLeastSequence` and `ToSequence`; Go's error text; a raw payload keeps `12.5`; the zero `Filter` and `QueryOptions` are Go's zero values. The items used are those of the `MAPPING.md` rows (all proposed). |
| event: `given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused` (an array for `metadata`, `origin`, `erasure` and the event itself) | Go: `encoding/json` refuses an array for a struct (`UnmarshalTypeError`). `MAPPING.md` row "decoding a JSON array where an object is expected": as Go's decoder does (proposed). |
| resolve_tests: `given_latest_n_of_zero_alone_then_it_is_accepted_historical_and_live` | Go source: `LatestN` is not counted as a start selector, and no rule of `ValidateQueryOptions` joins it with `Stream` or looks at its value. |
| public_api: `given_each_public_type_then_it_has_the_traits_an_application_relies_on`, `given_values_of_the_documented_types_then_each_field_takes_them` | The traits and field types are this port's (`MAPPING.md` rows for the types, proposed); nothing in Go contradicts them. `at_least_target` with both at `i64::MAX` is Go's result. The first also asserts that a cloned event's metadata equals the original's (see observation 2). |
| list_tests: `given_an_event_with_a_field_empty_then_filters_that_do_not_name_that_field_still_match`, `given_an_event_with_every_text_field_empty_then_the_filters_that_match_everything_match_it` | Go source, `internal/store/filter_match.go`: no filters, the zero filter and the wildcard match every event; a field the filter leaves unset is not compared; a non-nil empty `AggregateType` equals an empty aggregate type. |
| public_api: `given_text_that_outlives_the_event_then_a_payload_can_borrow_from_it` | The borrowed payload types are this port's (`MAPPING.md` row `gotoes.Event`, proposed: the payload is generic, and the raw payload is the stored JSON). Go has no counterpart and nothing against it; the decoded values (`"north"`, seq 1) are what Go decodes from the same text. |
| resolve_tests: `given_an_interval_of_zero_when_resolved_then_the_start_is_the_query_start`, `given_an_at_least_sequence_of_zero_on_a_live_query_then_it_is_refused`, `given_zero_or_negative_sequences_when_the_target_is_asked_then_they_count_as_values` | Go source, `internal/store/query_options.go`: each option is tested by `!= nil`, not by its value. A zero `FromInterval` resolves to the query start in UTC; a zero `AtLeastSequence` with `Stream` is refused; `AtLeastTarget` takes `ToSequence` whenever it is lower, zero and negative included, and is not-ok without `AtLeastSequence`. |
| public_api: `given_a_payload_that_can_only_be_encoded_or_is_borrowed_then_the_event_encodes` | The trait bounds are this port's (`MAPPING.md` row `gotoes.Event`, proposed). The encoded text ends with the payload as the last field, as Go's field order gives, and a raw payload is written back byte for byte, as Go's `json.RawMessage` is for compact JSON. |
| table_tests: `given_every_combination_of_options_when_validated_then_the_result_is_gos`, `given_every_combination_of_options_when_the_target_is_asked_then_it_is_gos` | `golden/query_options.json`: what Go's `ValidateQueryOptions` and `AtLeastTarget` return for each of the 1,024 combinations of the ten options, with three value sets. See "The query option table" below. |
| resolve_tests: `given_a_from_time_at_the_unix_epoch_when_resolved_then_it_is_converted_to_utc` | Go source: `FromTime.UTC()` is the same instant in UTC, at the epoch as elsewhere. |
| shape_tests: `given_a_value_of_a_json_type_a_field_does_not_take_when_decoded_then_it_is_refused` (15 fields, a string, an integer, a fraction, a boolean, an array and an object for each) | Go's decoder also refuses a value of the wrong JSON type for a field (`UnmarshalTypeError`): a number, boolean, array or object for a string field; anything but an integer for `seq`, a fraction such as `7.0` included; an array for a struct; anything but an RFC 3339 string for `created` and `expires_at` (`Time.UnmarshalJSON`). Go accepts `{}` for `erasure`, as the test does. The three cases where Go differs are an empty object for `metadata`, for `origin` and for the event: Go leaves the absent fields at zero, Rust refuses. **Not Go's behaviour**; `MAPPING.md` row "decoding JSON with a field absent or `null`" (proposed). |
| shape_tests: `given_a_field_written_twice_at_any_level_when_decoded_then_it_is_refused_by_name` (`data`, `seq`, `id`, `actor`, `agent`, `expires_at`, `erasure`, `origin`) | **Not Go's behaviour** (Go takes the last). `MAPPING.md` row "decoding JSON with a field written twice" (proposed). |
| shape_tests: the string of digits `"1795947330"` added to the wrong-type table | Go: a string is refused for `seq` (the field has no `,string` tag), and `golden/times.json` now records that Go refuses `"1795947330"` and `"0"` as times. String fields take it, as in Go. |
| rfc3339: the two added reference strings `1795947330` and `0` | `golden/times.json`: Go refuses both; so does `parse`. |
| shape_tests: `given_any_field_name_in_another_spelling_when_decoded_then_the_field_is_absent_and_refused` (capitalised and camel-case spellings of the twelve required names) | **Not Go's behaviour** (Go matches field names without regard to case, so `Seq` and `Metadata` are read; a camel-case name such as `schemaType` does not match `schema_type` in Go either, and Go then leaves the field at zero). `MAPPING.md` rows "decoding JSON whose field names differ in case" and "decoding JSON with a field absent or `null`" (both proposed). |

## The query option table

I compared `options_for` and `value_sets` in `table_tests.rs` with `optionsFor` and `sets` in `golden/gen/main.go`, field by field.

| | Go generator | Rust test |
|---|---|---|
| bit 0 | `SinceSequence = &values.since` | `since_sequence: Some(values.since)` |
| bit 1 | `FromInterval = &values.interval` | `from_interval: Some(values.interval)` |
| bit 2 | `FromTime = &values.fromTime` | `from_time: Some(values.from_time)` |
| bit 3 | `FromNow` | `from_now` |
| bit 4 | `FromLatestSchemaType = &values.schema` | `from_latest_schema_type: Some(values.schema)` |
| bit 5 | `Stream` | `stream` |
| bit 6 | `LatestN = &values.latest` | `latest_n: Some(values.latest)` |
| bit 7 | `ToSequence = &values.to` | `to_sequence: Some(values.to)` |
| bit 8 | `FromPrimary` | `from_primary` |
| bit 9 | `AtLeastSequence = &values.atLeast` | `at_least_sequence: Some(values.at_least)` |
| typical | since 3, to 9, at least 7, latest 2, one minute, the epoch plus 3,600 s in UTC, `quote_received` | the same |
| zero | every number 0, interval 0, the epoch in UTC, schema `""` | the same |
| negative | since -1, to -2, at least -3, the rest as typical | the same |

The test pins the order of the ten option names, the three value-set names, the count 3 x 1,024 and the count of five distinct results, so a change to the generator's layout fails the test and cannot go unnoticed. A refusal is compared by its whole text with Go's (accepted is the empty text), and the target by value or `null`. The file holds all five results and 1,536 cases with a target. The comparison is by text, not by variant; the variants are checked by the tests ported from Go and need no second check here.

## Observations (not part of the verdict)

1. "Combined filter partial match (AND logic)": Go's filter sets namespace (match), schema types (mismatch) and aggregate type (match), and leaves aggregate IDs empty. The Rust filter also sets `aggregate_ids` to the event's ID. The one mismatching field and the expected `false` are the same, so the case tests the same thing, but the input is not field for field Go's. Building the Rust filter without `aggregate_ids` would make it exact.
2. `TestCloneSharesNoPointer` also asserts that the clone equals the original. The `MAPPING.md` row declares the whole test as having no Rust form. Since 841bd25 a Rust test does assert the equality half: `given_each_public_type_then_it_has_the_traits_an_application_relies_on` in `tests/public_api.rs` compares a cloned event's metadata (with erasure and origin set) with the original's.
3. Go has no unit test of `AtLeastTarget` and none of `ResolveTimeStart` with no time selector; the Rust tests for both rest on the Go source alone.
4. `QueryOptions.DisableNotifications` is left out by `MAPPING.md`; no Go test in the files reviewed asserts anything about it.
5. The generator's meaning of `accepted` changed after ba800c7 from "decodes and encodes" to "decodes". That is what turned `+24:00` from refused to accepted in `golden/times.json`; Go's behaviour did not change.
