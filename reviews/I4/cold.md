Commit: f3a049aa1b93f89e827d0548574c5240edaa3371
Verdict: pass

Confirm pass, cold review of slice I4, `gotoes-authorise`, at f3a049a. Earlier pass: 291bd5d (fail, F1). Base 6fbc6a0. Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go` and `authorise/client.go:55-84`. Approved rows: `MAPPING.md` Area C, "Read-filter rules" (rows review `reviews/I4/rows.md`, pass at ac3a639).

Gate: `scripts/check full` at f3a049a, run by me, exit 0 ("full gate passed").

Changes between 291bd5d and f3a049a (`git diff 291bd5d f3a049a`):
- `table_tests.rs` and `tests.rs`: each test helper now checks the result of `narrow` against the grant rules.
- `read_filters.rs`: two `compile_fail` examples.
- `MAPPING.md`: one row note reworded.
- `TIDY.md`: entries added.
- `reviews/I4/`: the review files (`adversary.md`, `fidelity.md`, and this file's earlier text).

No library code changed, and the public surface is unchanged.

## Earlier finding, checked against f3a049a

- **F1 (the row said tests check every result against the grant rules), resolved.** `table_tests.rs:96-106` (`narrowed`) now asserts `validate_read_grant` on every result, giving the case name. That covers the golden cases whose grant Go accepts. `tests.rs:78-86` (`effective_scope`) does the same, and the `narrow` helper (`tests.rs:65-75`) already did. In the unit tests, the only other direct call to `ReadGrant::narrow` is `intersection_tests.rs:41-44`. Its result is asserted equal to `largest`, which the helper call on the line before has already checked against the grant rules, so that result is checked too. The reworded row (`MAPPING.md:107`), "The crate's unit tests check every result of `narrow` they make, the cases of `golden/read_filters.json` included, against the grant rules", is true. It no longer claims anything about `tests/public_api.rs` or the doc examples.

## New in the diff, checked

- **`compile_fail` examples** (`read_filters.rs:55-64`). `ReadGrant::default()` fails because `ReadGrant` does not derive or implement `Default`. `gotoes_authorise::ReadGrant(Vec::new())` fails because the field is private: the path is fully qualified and the element type is inferred from the field, so there is no other reason for it to fail. Both match the row, and the sentence before them says what they show.
- **`TIDY.md`.**
  - Item 10 of 2026-12-01 (edab7bf) is marked done, which matches the code.
  - The I4 plan entry says the crate's `Error` does not yet implement the shared trait. That is true.
  - The new "2026-12-03, slice I4" points match what I found: Go's texts for the later client slice, the order of grant and client refusals, Go's second check that cannot fail, and the golden cases no longer intersected. The counts are consistent: 2512 - 2409 = 103 refused grants.

Everything I checked at 291bd5d and found right still holds at f3a049a, because no library code changed. That covers the rules, their order and Go's texts, the moved intersection, the ported Go tests, the surface against the rows, idiom, `#[non_exhaustive]`, lints and the documentation (see this file as committed in f3a049a, the review of 291bd5d).

## Observations (no change asked)

- The later area C slice that ports `QueryEventsWithError` must build the `ReadGrant` before the `ClientFilters` to keep Go's order of refusals (`client.go:67`, then `:70`). It must also give Go's `read authorisation failed: ...` texts. Both are recorded in `TIDY.md` (2026-12-03, slice I4, points 1 and 2).
