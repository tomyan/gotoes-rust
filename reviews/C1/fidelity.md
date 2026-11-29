Commit: 3f8b0c7be5a9d5fea94543c7b414da382b99d448
Verdict: pass

# Fidelity review of slice C1 (read-filter rules)

Base b00c5b6c97a19e7d702580185d1ef3b4e2c8c247 (slice A7's reviewed head). Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE`), source `authorise/filters.go`. The local Go checkout is at `efa2219`; `git diff 9bdd029 efa2219 -- authorise sse` is empty, so the Go tests and source read here are those of 9bdd029.

Nothing is missing or weakened. This report replaces the one written for 41922ba6c91ab49172372e1cfd0e31acbfff01c1.

## What was run

- `cargo test -p gotoes-authorise --offline` (with a timeout): 52 unit tests and 7 tests of `tests/public_api.rs` pass.
- The reference table was regenerated from a `git archive` of Go 9bdd029 in the scratchpad, with the commands in the header of `golden/gen/read_filters_gen_test.go.txt` (copied in as `authorise/zz_read_filters_gen_test.go`, run with `READ_FILTERS_GOLDEN` set to a scratchpad path). The output is byte for byte `golden/read_filters.json` (`cmp`: identical; 2514 lines, 2512 cases). The generator calls Go's own `validateReadGrant`, `validateClientFilters` and `intersectReadFilters`; `table_tests.rs` compares all three results of every case (error text in full, effective filters by equality) and fixes the counts (2512 cases, 1020 with effective filters, 2409 with an accepted grant).
- Go tests that touch these rules were found with `git grep` at 9bdd029 for the limits, the error texts, `Narrowing`, `repeatedStrings` and the function names in every `*_test.go`: `authorise/client_test.go`, `sse/handler_hardening_test.go` and `sse/handler_authorisation_test.go` (`workflows/measure_branch_cost_test.go` matched only on the words "branch limit" in a comment about a different limit).

## Changes since 41922ba

The rebase onto A7 changed no test or library code of the slice. `git diff 41922ba HEAD` on `crates/gotoes-authorise/src`, `crates/gotoes-authorise/tests`, `golden/read_filters.json` and `golden/gen/read_filters_gen_test.go.txt` is empty. The C1 rows of `MAPPING.md` are unchanged; the other changes are A7's (`golden/health.json`, `golden/reserved_keys.json`, `golden/seq_ref.json`, `golden/gen/main.go`, their MAPPING rows) and `crates/gotoes-authorise/public-surface.txt`.

Rust test names below are in `crates/gotoes-authorise/src/read_filters/tests.rs`, unless another file is named.

## authorise/client_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch`, "single-branch grant without client narrowing" | ported | `given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope` |
| same, "multi-branch OR grant" | ported | `given_a_grant_of_two_branches_and_no_client_filter_then_both_are_the_scope` |
| same, "namespace schema and aggregate selectors narrow a grant" | ported (same inputs, aggregate type `"order"`) | `given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold` |
| same, "OR sets produce matching conjunctions" | ported | `given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain` |
| same, "client owners cannot widen the resolved grant" | ported. Go checks that the text contains the message; Rust checks the exact variant `ClientFilterWithOwners { branch: 0 }`, and `error/tests.rs` fixes its text as Go's | `given_a_client_filter_with_owners_then_it_is_refused` |
| same, "empty intersection is denied" | ported (exact variant `EmptyIntersection`) | `given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused` |
| `TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore`, all 6 cases (empty grant; branch without owners; empty owner; wildcard owner; wildcard alongside concrete owner; invalid branch alongside valid branch) | ported, same inputs. Go asserts only that there is an error; Rust asserts the exact variant and branch, which is stronger | `given_an_invalid_grant_then_it_is_refused` |
| `TestClient_GivenQueryLimitExceeded_...`, "grant branch cap", "client branch cap" | ported; Go checks the text contains the message, Rust compares the whole text | `given_more_branches_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "grant selector cap", "client selector cap" | ported; whole text compared. Go's `repeatedStrings` makes 101 distinct values (`prefix` and a control character); Rust's `numbered` makes 101 distinct values (`prefix-N`). The rule counts values and does not read them, so the input is the same for the behaviour tested | `given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "intersection branch cap" (9 by 8) | ported; whole text compared | `given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused` |
| `TestClient_GivenResolverError_...`, `TestClient_GivenAppendAndWait_...`, `TestClient_GivenBatchAppend_...`, `TestClient_GivenOutOfScopeSequence_...` | not applicable: `authorise.Client`, resolvers and store, MAPPING.md row "`authorise.Client`, the resolvers, filter/map, write scope, origin: later slices of area C" | |

The raw-store call counts (`wantCalls`, `queryCount() == 0`) and the spy store in these tests are about `authorise.Client`: not applicable, the same MAPPING.md row. The Rust helper `effective_scope` does the client's two steps (validate the grant, then intersect) in Go's order.

Go compares effective filters with `reflect.DeepEqual`, which tells a nil list from an empty one. Not applicable: MAPPING.md row `intersectReadFilters` ("a Rust `Vec` has one empty form").

## sse/handler_hardening_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenOverCapGrantOrNarrowing_...`, "grant branches" (65 times `owner-a`), "grant selector values" (`owner-a` with 101 times `"schema"`) | ported, same inputs, exact variant | `given_a_grant_over_a_limit_then_it_is_refused` |
| same, "narrowing branches" (65 times schema `"schema"`), "narrowing selector values" | ported, same inputs, exact variant | `given_a_narrowing_over_a_limit_then_it_is_refused` |
| the other tests of the file (slow reader, blocked read, bounded lifetime, filter-map suffix, observer) | not applicable: the SSE handler and filter/map, MAPPING.md row "`authorise.Client`, the resolvers, filter/map, ..."; they use valid grants only | |

The 403 status, content type and `queryCount() == 0` are handler behaviour: not applicable (same row).

## sse/handler_authorisation_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_...`, "empty filters", "empty owner value", "wildcard owner", "wildcard alongside concrete owner" | ported, same inputs | `given_an_invalid_grant_then_it_is_refused` |
| same, "empty owners" (`{Namespace: "tests"}`), "invalid branch alongside valid branch" | ported; Rust uses namespace `"orders"` (as client_test.go does), which the test's comment states; `attack_tests.rs` `given_a_grant_filter_without_owners_then_no_other_field_makes_it_acceptable` covers other field values | `given_an_invalid_grant_then_it_is_refused` |
| same, "resolver denial" | not applicable: the resolver and handler (same MAPPING.md row) | |
| `TestHandler_GivenUnauthenticatedRequest_...`, `TestHandler_GivenOwnerScopedGrant_...`, `TestHandler_GivenGrantFilterMap_...`, `TestHandler_GivenInvalidLastEventID_...` | not applicable: handler, resolver, filter/map (same row); valid grants only | |

## Other Go test files of the package

`authorise/client_write_test.go`, `filter_map_test.go`, `filter_map_isolation_test.go`, `read_scope_test.go`, `write_scope_test.go`: not applicable (the client's writes, filter/map and the resolver adapters; the same MAPPING.md row). They use valid grants only and assert nothing about the rules of `filters.go`.

## Rust tests beyond Go's tests

`attack_tests.rs`, `intersection_tests.rs`, `value_tests.rs`, `property_tests.rs`, `error/tests.rs`, `table_tests.rs` and `tests/public_api.rs` assert more than Go's tests do. They are unchanged since 41922ba, and each was checked against `authorise/filters.go` at 9bdd029: the order of checks in both validations (count, then per filter selectors, owners present, owner concrete; client: owners absent, then selectors), the selector order owners, schema types, aggregate IDs, duplicates counting towards 100, intersection not validating the grant, a copy of any size of the grant with no narrowing, granted order and de-duplication in `intersectValues`, a present empty aggregate type being a value, byte-for-byte comparison of values (blank, padded, `*` outside a grant's owners), the 64 limit checked after each added conjunction so impossible pairs do not count, and every message text. The property test (an event is selected by the effective filters exactly when grant and client both select it) follows from the Go source's field-wise intersection and is consistent with the Go-generated table. No Rust test asserts behaviour that neither a Go test nor the Go source supports. The tests of `Display` with limits other than 64 and 100, or with a width and precision, test the Rust form recorded in the MAPPING.md row for `ReadFilterError` (limit as a field; `Display` writes the whole text whatever the width or precision) and claim nothing about Go.
