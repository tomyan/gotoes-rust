Commit: 2ea87008167e61f6bfd27b067c9d6d7889888790
Verdict: pass

# Fidelity review of slice C1 (read-filter rules)

Base f599af3dae74907e4470c46695df016bf6da28a6. Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (a fresh clone, `main`), source `authorise/filters.go`.

Nothing is missing or weakened. One observation that does not change the verdict is under "Observations".

## What was run

- `cargo test -p gotoes-authorise --offline`: 42 unit tests and 7 tests of `tests/public_api.rs` pass.
- The reference table was regenerated from the clone with the commands in the header of `golden/gen/read_filters_gen_test.go.txt` (copied to `authorise/zz_read_filters_gen_test.go`, run with `READ_FILTERS_GOLDEN` set to a path in the scratchpad, then deleted). The output is byte for byte `golden/read_filters.json` (`cmp`: identical; 1815 lines, 922178 bytes, 1813 cases). The generator calls Go's own `validateReadGrant`, `validateClientFilters` and `intersectReadFilters`; `table_tests.rs` compares all three results of every case, error text in full and effective filters by equality.

Rust test names below are in `crates/gotoes-authorise/src/read_filters/tests.rs` unless a file is named.

## Go tests whose assertion is about the rules

### authorise/client_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch`, "single-branch grant without client narrowing" | ported | `given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope` |
| same, "multi-branch OR grant" | ported | `given_a_grant_of_two_branches_and_no_client_filter_then_both_are_the_scope` |
| same, "namespace schema and aggregate selectors narrow a grant" | ported | `given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold` |
| same, "OR sets produce matching conjunctions" | ported | `given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain` |
| same, "client owners cannot widen the resolved grant" | ported (Go: error contains the text; Rust: the exact variant, whose text `error/tests.rs` fixes) | `given_a_client_filter_with_owners_then_it_is_refused` |
| same, "empty intersection is denied" | ported | `given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused` |
| `TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore`, all 6 cases (empty grant; branch without owners; empty owner; wildcard owner; wildcard alongside concrete owner; invalid branch alongside valid branch) | ported, same inputs (Go: any error; Rust: the exact variant and branch) | `given_an_invalid_grant_then_it_is_refused` |
| `TestClient_GivenQueryLimitExceeded_...`, "grant branch cap", "client branch cap" | ported, full message compared | `given_more_branches_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "grant selector cap", "client selector cap" | ported, full message compared (101 distinct values, as Go's `repeatedStrings`) | `given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "intersection branch cap" (9 by 8) | ported | `given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused` |

In these tests Go also asserts the number of calls to the raw store (`wantCalls`, `queryCount() == 0`) and reads the filters from a spy store. Those parts are about `authorise.Client` and the store: out of scope for C1 (MAPPING.md: "`authorise.Client`, the resolvers, filter/map, write scope, origin: later slices of area C"). The Rust helper `effective_scope` does the client's two steps (validate the grant, then intersect) in Go's order.

Go compares the effective filters with `reflect.DeepEqual`, which tells a nil list from an empty one. Not applicable in Rust: MAPPING.md, row `intersectReadFilters` ("a Rust `Vec` has one empty form").

### sse/handler_hardening_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenOverCapGrantOrNarrowing_...`, "grant branches", "grant selector values" | ported, same inputs (65 times `owner-a`; `owner-a` with 101 times `"schema"`), exact variant | `given_a_grant_over_a_limit_then_it_is_refused` |
| same, "narrowing branches", "narrowing selector values" | ported, same inputs, exact variant | `given_a_narrowing_over_a_limit_then_it_is_refused` |

Out of scope (handler, HTTP, store): the 403 status, the content type, `queryCount() == 0`.

### sse/handler_authorisation_test.go

| Go test, case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_...`, "empty filters", "empty owner value", "wildcard owner", "wildcard alongside concrete owner" | ported, same inputs | `given_an_invalid_grant_then_it_is_refused` |
| same, "empty owners" (`{Namespace: "tests"}`), "invalid branch alongside valid branch" (`{owner-a}, {Namespace: "tests"}`) | ported; see Observations | `given_an_invalid_grant_then_it_is_refused`; `attack_tests.rs` `given_a_grant_filter_without_owners_then_no_other_field_makes_it_acceptable` |
| same, "resolver denial" | out of scope: the resolver and the handler | |

Out of scope: the HTTP status and `queryCount() == 0`.

## Go tests in the named files with no assertion about these rules (out of scope for C1)

- authorise/client_test.go: `TestClient_GivenResolverError_...`, `TestClient_GivenAppendAndWait_...`, `TestClient_GivenBatchAppend_...`, `TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound` (the client matching an event against a valid grant, not a rule of `filters.go`).
- authorise/client_write_test.go (all 7), filter_map_test.go (all), filter_map_isolation_test.go (all), read_scope_test.go, write_scope_test.go: the client's writes, filter/map and the resolver adapters. They use valid grants only.
- sse/config_test.go, handler_resume_test.go, handler_stream_test.go, handler_unstarted_store_test.go, and the rest of handler_authorisation_test.go and handler_hardening_test.go: handler configuration, streaming, resume, lifetime, observer. They use valid owner grants only; none sets `Narrowing` except the over-cap test above.

## Rust tests beyond Go's tests

`attack_tests.rs`, `intersection_tests.rs`, `error/tests.rs` and `tests/public_api.rs` assert more than Go's tests do. Each assertion was read against `authorise/filters.go` and is what the Go source returns: the order of checks in both validations, the selector order (owners, schema types, aggregate IDs), duplicates counting towards the 100, the intersection not validating the grant, a copy of the grant of any size when there is no narrowing, granted order and de-duplication in `intersectValues`, a present and empty aggregate type being a value, impossible pairs not counting towards the 64, and every message text. No Rust test asserts behaviour that neither a Go test nor the Go source supports. The tests that build an error with limits other than 64 and 100 (`given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`) test the Rust `Display` form of a MAPPING.md row (the limit is a field), not a Go behaviour, and claim nothing about Go.

## Observations (not blocking)

- The two sse cases above use the namespace `"tests"`; the Rust test uses `"orders"`, the literal of the identical authorise test, and the comment on `given_an_invalid_grant_then_it_is_refused` cites only the authorise test. `validateReadGrant` never reads the namespace, the Rust assertion is stricter than Go's (exact variant and branch against "status >= 400"), and the attack test covers an ownerless filter with every other field set, so the behaviour is checked. Citing the sse test in that comment would make the correspondence traceable.
