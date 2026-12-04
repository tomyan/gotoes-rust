Commit: d7c532f5d0f996d488a4e46b17903b71a8bf1060
Verdict: pass

# Fidelity review, slice I4 (`gotoes-authorise`)

Base 6fbc6a0. Go reference `/home/user/gotoes` at d9c89c7. Reviewed first at 291bd5d
(pass), then at the fix commit f3a049a (pass). This report is for 5a5e240: the slice with
`main` at f3bf678 (slice I1) merged in (17a658d), then 5a5e240, which implements
`gotoes::StoreError` for the crate's errors. `cargo test -p gotoes-authorise` passes at
5a5e240: 60 unit tests, 10 public-API tests, 6 doc tests and 2 `compile_fail` doc examples.

## Changes from 5a5e240 to d7c532f

`git diff 5a5e240 d7c532f -- . ':!reviews'` changes two things, and both are wording:

- the doc comment of `ReadFilterError` in `read_filters/refusal.rs`;
- the note in the `ReadFilterError` row of `MAPPING.md`.

The reason for kind `Other` is now that no value of Go's `errors.go` stands for a refusal.
The row also names `gotoes::SeqOutOfRange` and `gotoes::ParseHealthError` as the
comparison. This is accurate: `authorise/filters.go` and `client.go:65-75` wrap no
`errors.go` value. No code, test, golden file or generator changed, and the kind and the
tests that check it are as at 5a5e240. `cargo test -p gotoes-authorise` passes at
d7c532f: 60 unit tests, 10 public-API tests, 6 doc tests and 2 `compile_fail` examples.
Nothing that bears on test fidelity changed. The rest of this report holds at d7c532f.

## Changes from f3a049a to 5a5e240

- **The merge.** `main` did not touch this crate or its golden table:
  `git diff 6fbc6a0 f3bf678 -- crates/gotoes-authorise golden/read_filters.json golden/gen/read_filters_gen_test.go.txt`
  is empty. The only change to `crates/gotoes-authorise` between f3a049a and 5a5e240 is
  commit 5a5e240. Every test file under `src/read_filters/` (`tests.rs`, `table_tests.rs`,
  `intersection_tests.rs`, `attack_tests.rs`, `value_tests.rs`, `property_tests.rs`,
  `refusal/tests.rs`) is byte for byte as at f3a049a. No ported test was lost or weakened.
- **Commit 5a5e240.** It implements `StoreError` for `ReadFilterError` (kind `Other`) and
  for `Error` (the kind of the error it wraps). It only adds tests:
  - `error/tests.rs` `given_a_read_filter_refusal_then_its_kind_is_other_and_no_go_value_matches`
    runs for all 8 variants (`refusals()`). For each, as a `ReadFilterError` and wrapped in
    `Error`, it checks that the kind is `Other` and that all nine `is_*` methods return
    false.
  - `tests/public_api.rs` `given_a_refusal_then_its_kind_as_a_store_error_is_other` makes
    the same check through the public items.
  - No existing assertion changed.
- **Go tests on the new kinds.** No Go test bears on them. In Go, every read-filter refusal
  is untyped. `authorise/filters.go` builds each one with `errors.New` or `fmt.Errorf` and
  `%w` wraps nothing. `client.go:65-75` wraps them with `%w` in `read authorisation failed:`,
  which wraps no sentinel from `errors.go` and none of its error types either. So
  `errors.Is` or `errors.As` finds no `gotoes` error value in them. This is what kind `Other`
  with every `is_*` false says. The Go tests on read-filter errors only check that there is
  an error, or that its text contains a string:
  - `TestClient_GivenGrantAndClientFilters_...`
  - `TestClient_GivenInvalidGrant_...`
  - `TestClient_GivenQueryLimitExceeded_...`
  - the `sse` handler tests

  The `errors.Is` and `errors.As` checks in `authorise/*_test.go` are about other errors:
  - the resolver's error (`client_test.go:179`), owed by the `authorise.Client` row;
  - `ErrEventNotFound` (`client_test.go:294`) and `ErrEventAlreadyExists`
    (`client_write_test.go:155`), which are the client's reads and writes, owed by the same
    row;
  - the filter-map callback's error (`filter_map_test.go:119`), owed by the same row.

  The new tests therefore assert a behaviour that Go's source supports: no Go error value
  matches. MAPPING rows `ReadFilterError` and `gotoes_authorise::Error` record the kind.

## Changes from 291bd5d to f3a049a

`git diff 291bd5d f3a049a -- crates/` adds checks and removes none:

- `table_tests.rs` `narrowed`: each `Ok` result of `narrow` for the 2409 golden cases with a
  valid grant is now also checked against the grant rules (`validate_read_grant`). This is
  Go's second check at `client.go:74`. The comparison with Go's effective filters is
  unchanged, and so are the asserted counts 2512 and 2409.
- `tests.rs` `effective_scope`: the same check is added after `narrow`. Every ported
  `client_test.go` and `sse` case goes through this helper.
- `read_filters.rs`: two `compile_fail` doc examples. One shows `ReadGrant` has no
  `Default`; the other shows its field is private, so `ReadGrant(Vec::new())` does not
  compile. Each fails for the reason its comment gives, as no other error is possible in
  one line, and both pass.
- No test was removed, renamed or loosened, and no expected value changed. `MAPPING.md`
  changes only the `intersectReadFilters` row's note, to describe these checks. `TIDY.md`
  records the points for the founder. The library code is unchanged apart from the doc
  examples.

The tables below are unchanged from the first review. They hold at f3a049a, 5a5e240 and d7c532f.

The Rust paths below are relative to `crates/gotoes-authorise/src/read_filters/`. `tests.rs`
is the module's `tests.rs`. `effective_scope` is its helper. It runs `ReadGrant::try_from`,
then `ClientFilters::try_from`, then `narrow`, which is the order Go's
`QueryEventsWithError` uses (`authorise/client.go:67-70`). When both the grant and the
client's filters are invalid, it reports the grant's error first, as Go does.

## Go tests and their status

### `authorise/client_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestClient_GivenGrantAndClientFilters_...IntersectsEveryORBranch` / single-branch grant without client narrowing | ported | `tests.rs` `given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope` |
| same / multi-branch OR grant | ported | `given_a_grant_of_two_branches_and_no_client_filter_then_both_are_the_scope`; also golden case "branches: Go test, multi-branch OR grant" |
| same / namespace schema and aggregate selectors narrow a grant | ported | `given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold` |
| same / OR sets produce matching conjunctions | ported | `given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain`; also golden case |
| same / client owners cannot widen the resolved grant | ported (stronger: checks the exact variant, where Go checks that the text contains the message) | `given_a_client_filter_with_owners_then_it_is_refused` |
| same / empty intersection is denied | ported (stronger, as above) | `given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused`; also golden case |
| same / `wantCalls` (calls made to the raw store) | not applicable | MAPPING row "`authorise.Client`, the resolvers, filter/map, write scope, origin": later slices of area C. Not changed by this slice. |
| `TestClient_GivenInvalidGrant_...` / all six cases | ported (stronger: Go checks only that there is an error; Rust checks the exact variant and branch) | `tests.rs` `given_an_invalid_grant_then_it_is_refused` |
| same / no call made to the raw store | not applicable | `authorise.Client` row (later slices of area C) |
| `TestClient_GivenResolverError_...` | not applicable | `authorise.Client` row (resolvers, later slices of area C) |
| `TestClient_GivenQueryLimitExceeded_...` / grant branch cap | ported (exact text) | `given_more_branches_than_the_limit_then_the_refusal_reports_the_limit` |
| same / client branch cap | ported (exact text) | same test |
| same / grant selector cap | ported (full text; Go checks a substring) | `given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit`. Go's owners are `"owner"+rune(i+1)` and Rust's are `owner-0..owner-100`. Both are 101 distinct values, and the rule counts values only. Not changed by this slice. |
| same / client selector cap | ported (full text) | same test |
| same / intersection branch cap (9 by 8) | ported (exact text) | `given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused`; also golden case "limit: 9 by 8, Go test" and `intersection_tests.rs` (9, 8) |
| `TestClient_GivenAppendAndWait_...`, `..._GivenBatchAppend_...`, `..._GivenOutOfScopeSequence_...` | not applicable | Outside the read-filter rules: `authorise.Client` row (later slices of area C) |

### `sse/handler_authorisation_test.go`, `sse/handler_hardening_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestHandler_GivenInvalidReadGrant_...` / the six grant cases | ported (the rule part; exact variants) | `tests.rs` `given_an_invalid_grant_then_it_is_refused`. Rust uses the namespace "orders" where Go uses "tests"; the rule does not read the namespace, and the comment says so. |
| same / resolver denial; the HTTP status; no query made | not applicable | MAPPING row for `sse.NewHandler`, `handler.ServeHTTP`, ...: the handler slice owes all of `handler_authorisation_test.go` and `handler_hardening_test.go` |
| `TestHandler_GivenOverCapGrantOrNarrowing_...` / grant branches (65 x `owner-a`) | ported (exact variant) | `given_a_grant_over_a_limit_then_it_is_refused` |
| same / grant selector values (101 x `"schema"`) | ported (exact variant) | same test, through `repeated_schema_types` |
| same / narrowing branches (65 x schema `"schema"`) | ported (exact variant) | `given_a_narrowing_over_a_limit_then_it_is_refused` |
| same / narrowing selector values | ported (exact variant) | same test |
| same / 403, `Content-Type`, no query | not applicable | handler row, as above |
| Other `sse` tests that only build a grant (`test_helpers_test.go:142`, `handler_hardening_test.go:93,203`, `handler_authorisation_test.go:77,127`) | not applicable | handler row; they test streaming and not the read-filter rules |

### `golden/read_filters.json` (2512 cases, `table_tests.rs`)

| Column | Status | Rust test |
|---|---|---|
| `grant_error`, all 2512 cases | ported, as at the base | `given_every_grant_of_the_table_when_validated_then_the_result_is_gos`. The helper `tests::validate_read_grant` is `ReadGrant::try_from`. When the grant is accepted, the helper also checks that `filters()` returns the input unchanged. |
| `client_error`, all 2512 cases | ported, as at the base | `given_every_client_list_of_the_table_when_validated_then_the_result_is_gos` (through `ClientFilters::try_from`, with the same check) |
| `intersect_error` / `effective`, the 2409 cases whose grant Go accepts | ported | `given_every_case_of_the_table_with_a_valid_grant_when_narrowed_then_the_result_is_gos`. Exact comparison. The count 2409 is asserted, and it equals the number of cases whose `grant_error` is empty, which is also asserted. |
| `intersect_error` / `effective`, the 103 cases whose grant Go refuses | not applicable | MAPPING row `intersectReadFilters` -> `ReadGrant::narrow`: "an unchecked grant cannot be intersected and the cases ... whose grant Go refuses have no intersection to compare". See the judgement below. |

## Cases the new types cannot express

Go's `intersectReadFilters` does not validate the grant. Its only caller validates the grant
before it calls the function. A `ReadGrant` cannot hold a grant that fails validation, so
Rust cannot put those intersections to the test. What was lost, and what replaced it:

- **Golden table, 103 cases** (81 of them have effective filters in Go). Rust still checks
  the grant's refusal and the client's refusal in each of them against Go. The table test
  asserts that every skipped case has a non-empty `grant_error`, so no valid case can be
  skipped without the test failing. The behaviours these cases recorded were the client
  filters being refused regardless of the grant, the limit being checked as each pair is
  added, and impossible pairs not counting towards the limit. Each of them is still checked
  with valid grants: in the `client_error` column, in the valid "limit:" and "branches:"
  cases, and in the tests below.
- **`intersection_tests.rs`**:
  - `given_a_grant_that_is_not_valid_then_intersection_does_not_refuse_it` and the
    "unchecked" half of `given_no_client_filter_..._unchecked_and_unshared` are removed. They
    asserted Go's private-function behaviour, which a `ReadGrant` cannot reach.
  - In their place, `given_the_largest_grant_and_client_list_then_the_narrowed_filters_are_a_valid_grant`
    stands for Go's second validation of the result (`client.go:74`). Since f3a049a, three
    helpers check every result of `narrow` against the grant rules: `tests::narrow`,
    `tests::effective_scope` and `table_tests::narrowed`.
  - The intersection-limit case (65, 1) is replaced by (22, 3), which is 66 pairs.
  - "130 pairs, 65 possible" is replaced by 33 x 3, which is 66 possible.
  - "ten impossible pairs after 64" (a 74-branch grant) is replaced by 32+10 by 2, which
    adds twenty impossible pairs after the 64th result.
  - Each replacement checks the same rule as the case it replaces, at the largest size a
    valid grant allows.
- **`attack_tests.rs`**: client owners against an empty grant becomes client owners against
  a different valid grant, and the error is still `ClientFilterWithOwners { branch: 2 }`.
  The empty-grant case is still checked in the table's `client_error` column.
- **`value_tests.rs`**: a 200-ID grant (invalid in Go) becomes a 100-ID grant. The
  granted-order assertion is the same.
- **`property_tests.rs`**: grants are now drawn valid: 1-4 filters, each with 1-3 concrete
  owners. The "*" and "" owners are no longer drawn. The coverage thresholds are unchanged.

Judgement: each removed case can no longer be built through the public types. Each one is
replaced by the strongest case that a valid grant allows. Nothing that can still be
expressed was dropped or loosened.

## Messages and variants

The Display texts are word for word Go's (`authorise/filters.go:21-98`). The reshaped
variants are checked in two places:

- `refusal/tests.rs` checks each `BranchLimit` source, `SelectorLimit` for every
  `FilterSource` x `Selector` pair, and the words themselves. The five tests of the base
  `error/tests.rs` moved here unchanged, apart from the variant names.
- `tests/public_api.rs` matches every variant and field from outside the crate.

## Rust tests with no Go test behind them

All of the following are recorded in `MAPPING.md`, and none contradicts the Go source.
None of them is a failure.

- `given_a_width_and_a_precision_then_every_refusal_is_written_whole_and_unpadded` and
  `..._each_word_is_written_whole_and_unpadded` (`refusal/tests.rs`), and
  `error/tests.rs` `given_a_width_and_a_precision_then_the_error_is_written_whole_and_unpadded`.
  They assert that a width or precision is ignored, which departs from Go's `fmt`. The
  departure is recorded in the `ReadFilterError` row.
- `error/tests.rs` and `public_api.rs` `given_a_refusal_then_the_crate_error_holds_it_as_its_source`.
  They test `Error` (Display "read filters refused", `source()` returning the refusal). Go
  has no such type; the MAPPING row "(none: Go returns untyped errors)" records it.
- `public_api.rs` trait and type checks (`assert_value_type`, `assert_word`). These cover
  API shape, not behaviour.
- `given_a_read_filter_refusal_then_its_kind_is_other_and_no_go_value_matches` and
  `given_a_refusal_then_its_kind_as_a_store_error_is_other` (5a5e240). No Go test checks this
  kind. The Go source supports it, because no read-filter error wraps a Go error value (see
  above). MAPPING records it.
- The two `compile_fail` examples on `ReadGrant` (f3a049a). They cover API shape (no
  `Default`, a private field), which the `ReadGrant` and `narrow` rows of MAPPING record.
- `given_the_largest_grant_and_client_list_then_the_narrowed_filters_are_a_valid_grant`. The
  Go source backs it (`client.go:74`, where the check cannot fail); the `narrow` row
  records it.

Nothing is missing or weakened.
