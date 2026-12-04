Commit: d7c532f5d0f996d488a4e46b17903b71a8bf1060
Verdict: pass

Confirm pass, cold review of slice I4, `gotoes-authorise`, at d7c532f. Earlier passes:
- 291bd5d: fail, F1.
- f3a049a: pass.
- 5a5e240: fail, F2. This was after `main` at f3bf678 (slice I1) was merged in and `gotoes::StoreError` was implemented.

The whole slice is `git diff f3bf678 d7c532f`. Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go`, `authorise/client.go:55-84` and `errors.go`.

Gate: I ran `scripts/check full` at d7c532f. It exited 0 ("full gate passed").

Between 5a5e240 and d7c532f, outside `reviews/`, only two things changed (`git diff 5a5e240 d7c532f -- . ':!reviews'`): one row note in `MAPPING.md`, and three lines of doc comment in `crates/gotoes-authorise/src/read_filters/refusal.rs`. No code changed and the public surface is unchanged.

## Earlier findings, checked against d7c532f

- **F1 (the row said the tests check every result of `narrow` against the grant rules), resolved at f3a049a, still holds.** The checks in `table_tests.rs` (`narrowed`) and in `tests.rs` (`effective_scope` and `narrow`) are unchanged.
- **F2 (the row compared `ReadFilterError`'s kind with `gotoes::ReservedKeyError`, and gave "untyped" as the reason for `Other`), resolved.**
  - The row (`MAPPING.md:137`) now says: "No value of Go's `errors.go` stands for a refusal, so its `StoreError` kind is `Other`, as for `gotoes::SeqOutOfRange` and `gotoes::ParseHealthError`." Both of those types return `StoreErrorKind::Other` (`crates/gotoes/src/seq.rs:123-127`, `crates/gotoes/src/health.rs:137-141`), so the comparison is true.
  - The reason now matches main's rule for `Other`: "every error Go has no value for" (`crates/gotoes/src/error.rs:16-18`).
  - The doc comment at `refusal.rs:13-15` gives the same reason. It matches the impl's own doc (`refusal.rs`, `impl StoreError for ReadFilterError`) and the code.

## Still holds from the earlier passes

- **Behaviour against Go:** the rules, their order, Go's texts, the intersection and the golden comparisons.
- **The `StoreError` impls:** `ReadFilterError` is `Other` for every variant, `Error` takes its variant's kind, and every `is_*` is false, as `errors.Is` is in Go for the untyped errors of `filters.go`.
- **Public surface:** it matches the rows.
- **Idiom and decision 19:** no findings.
- **Lints and documentation:** no `#[allow]` or `#[expect]`, and the documentation matches the code.
- **Scope:** the `gotoes` crate, `golden/` and the Cargo files are untouched by the slice.

## Observations (no change asked)

- The slice that ports `QueryEventsWithError` must build the `ReadGrant` before the `ClientFilters`, so that refusals come in Go's order (`client.go:67`, then `:70`). It must also give Go's `read authorisation failed: ...` texts. Both are recorded in `TIDY.md`, "2026-12-03, slice I4".
