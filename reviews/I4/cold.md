Commit: 291bd5d1c83bbedf20815d424af5f345cf13969f
Verdict: fail

Cold review of slice I4, `gotoes-authorise`, at 291bd5d against base 6fbc6a0. Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go` and `authorise/client.go:55-84`. Approved rows: `MAPPING.md` Area C, "Read-filter rules" (rows review `reviews/I4/rows.md`, pass at ac3a639).

Gate: `scripts/check full` at 291bd5d, run by me, exit 0 ("full gate passed").

## Findings

### F1. A statement in `MAPPING.md` is not true of the tests: "Tests check every result against the grant rules"

`MAPPING.md:107` (row `intersectReadFilters` -> `ReadGrant::narrow`) says "Tests check every result against the grant rules." The rows review asked the cold review to confirm this (`reviews/I4/rows.md`, third observation).

It holds only for the tests that call the helper `narrow` in `crates/gotoes-authorise/src/read_filters/tests.rs:65-75`, which asserts `validate_read_grant(narrowed.filters())` on every success. It does not hold for these tests, which call `ReadGrant::narrow` directly and do not check the result against the grant rules:

- `crates/gotoes-authorise/src/read_filters/table_tests.rs:93-122` (`narrowed` and `given_every_case_of_the_table_with_a_valid_grant_when_narrowed_then_the_result_is_gos`). This is the largest set of results in the crate: 2409 cases are compared against Go, and none of their results are checked against the grant rules. The test compares each result with Go's `intersectReadFilters` output only, and the generator records no result of Go's second `validateReadGrant` (`client.go:74`). The `Case` struct at `table_tests.rs:32-44` has no field for it.
- `crates/gotoes-authorise/src/read_filters/tests.rs:80-85` (`effective_scope`, used by the tests ported from `TestClient_GivenGrantAndClientFilters_...` and `TestClient_GivenInvalidGrant_...`).
- `crates/gotoes-authorise/tests/public_api.rs` and the doc examples.

The argument in the row that the check cannot fail is correct. I checked it against `filters.go:91,96,121,155-179` and the Rust code at `read_filters/intersection.rs:462-554`, which is unchanged from the base apart from the removed `validate_client_filters` call. Still, the row states something about the tests that the tests do not do, and the rows review relied on that statement. To fix it, either check the result with `validate_read_grant` in `table_tests.rs`'s `narrowed` (and in `effective_scope`), or reword the row to name the tests that do check it.

## Checked, no finding

- **Behaviour against Go.** `validate_read_grant` (`read_filters.rs:195-216`) follows `filters.go:19-41`: empty first, then `> 64`, then for each branch the selector limits, a missing owner, and an empty or `*` owner. `OWNER_WILDCARD` is `"*"` (`crates/gotoes/src/filter.rs:11`). `validate_client_filters` (`:224-239`) follows `filters.go:43-56`: `> 64` first, then for each branch the owners check before the selector limits. `validate_selector_cardinality` (`:244-266`) checks owners, schema types and aggregate IDs in that order, as `filters.go:58-73` does. The intersection is moved unchanged (compared against `6fbc6a0:crates/gotoes-authorise/src/read_filters.rs`). It drops only the client validation, which `ClientFilters::try_from` now does. The limit is checked after each append, as `filters.go:90-93` does.
- **Error texts.** Every `Display` arm of `ReadFilterError` (`read_filters/refusal.rs:93-136`) is word for word Go's text, including `client read has N branches` for `BranchLimit { from: Client, .. }` and `client filter N ...` for `SelectorLimit`. `FilterSource` and `Selector` give Go's words. The texts are pinned in `refusal/tests.rs` and against the golden table (all 14 kinds of message).
- **Ported Go tests.** The three Go test names referenced at the base are still referenced at the commit. The tests that were changed (`intersection_tests.rs`, `property_tests.rs`, `value_tests.rs`) changed only because a grant Go refuses can no longer be built. The intersection branch-limit and impossible-pair cases were rebuilt with valid grants so that the same boundaries are still exercised (64 accepted, 65 refused, impossible pairs after 64 accepted). The golden table still compares all 2512 grant and client validations, and the 2409 intersections whose grant Go accepts. The count is asserted.
- **Public surface against the rows.** `public-surface.txt` matches `MAPPING.md:103-113`: `ReadGrant` (Debug, Clone, PartialEq, Eq, private field, `TryFrom<Vec<Filter>>`, `filters`, `narrow -> Result<ReadGrant, _>`, `MAX_BRANCHES`, `MAX_SELECTOR_VALUES`). `ClientFilters` has the same, plus `Default`, with its constants defined from `ReadGrant`'s. `ReadFilterError` is `#[non_exhaustive]`, with the eight variants and the `from` field. `FilterSource` and `Selector` are `#[non_exhaustive]` and derive Copy, Eq and Hash. `Error` is `#[non_exhaustive]`, derives Debug only, and has `From<ReadFilterError>`. Its `source()` returns the refusal and its `Display` writes `read filters refused`. I found no public item outside the rows. The `gotoes` crate and `golden/` are unchanged (`git diff --stat`).
- **Idiom.** I found no stutter or Go-style names. Validation happens in the type's constructor. The limits are associated constants. No sentinels or string-typed words are left. Each type has the traits its row lists. `#[non_exhaustive]` follows decision 19, and the two newtypes give the reason their rows state. `narrow` borrows both sides and returns an owned grant. `# Examples` are on the crate root, `ReadGrant`, `ClientFilters`, `narrow`, `ReadFilterError` and `Error`, and they use the quote domain.
- **Lints.** No `#[allow]` or `#[expect]` was added.
- **Documentation.** The doc comments on `ReadGrant`, `ClientFilters`, `narrow`, the `TryFrom` impls, `Error` and the refusal enums describe what the code does.

## Observations (no change asked)

- Go validates the grant before the client's filters (`client.go:67` before `filters.go:76` via `:70`). So when both are invalid, Go reports the grant's refusal. In Rust both types are built by the caller, so that order is no longer fixed in this crate. The later area C slice that ports `QueryEventsWithError` must build the `ReadGrant` before the `ClientFilters` (or report the grant's refusal first) to keep Go's behaviour. The table test's `narrowed` already does this.
- The observations of `reviews/I4/rows.md` about Go's `read authorisation failed: ...` texts and the decision 4 trait still apply to later slices.
