Commit: 5a5e2400cf6d34630781141da8d52c6c2af4ac39
Verdict: fail

Confirm pass, cold review of slice I4, `gotoes-authorise`, at 5a5e240. Earlier passes: 291bd5d (fail, F1) and f3a049a (pass). The branch now leaves `main` at f3bf678, which has slice I1, so the whole slice is `git diff f3bf678 5a5e240`. Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go`, `authorise/client.go:55-84` and `errors.go`.

Gate: `scripts/check full` at 5a5e240, run by me, exit 0 ("full gate passed").

## The merge leaves the slice as reviewed

I compared the slice diff on its old base (`git diff 6fbc6a0 f3a049a -- crates golden`) with the slice diff on its new base (`git diff f3bf678 5a5e240 -- crates golden`). The two differ only in the `StoreError` additions of 5a5e240:
- `use gotoes::{StoreError, StoreErrorKind}` in `error.rs` and `read_filters/refusal.rs`;
- the two `impl StoreError` blocks and a sentence of doc on each type;
- the tests in `error/tests.rs` and `tests/public_api.rs`;
- two lines more in `public-surface.txt`.

The rules, the intersection, the texts, the golden comparisons (including F1's checks) and the `compile_fail` examples are unchanged. The slice does not touch the `gotoes` crate or `golden/`, nor any `Cargo.toml` or `Cargo.lock`.

## Findings

### F2. A row says `ReadFilterError`'s kind is `Other` "as for `gotoes::ReservedKeyError`"; `ReservedKeyError`'s kind is `ReservedKey`

`MAPPING.md:137` (the `ReadFilterError` row) says: "Go returns untyped errors, so no Go error value stands for a refusal and its `StoreError` kind is `Other`, as for `gotoes::ReservedKeyError`." That is not true. Both the code and the row for `ReservedKeyError` give it the kind `ReservedKey`, not `Other`:
- `crates/gotoes/src/reserved_key.rs:65-69` returns `StoreErrorKind::ReservedKey`.
- `MAPPING.md`'s row for `RefuseReservedKey`'s error says "implements ... `StoreError` (kind `ReservedKey`)".
- The `StoreErrorKind` row says "`ReservedKey` and `InvalidSeqRef` for the refusals of this crate a store passes on (Go's untyped errors of `RefuseReservedKey` and the marker functions)".

The same row also gives a reason that does not hold: that the kind is `Other` *because* Go's error is untyped. The doc comment at `crates/gotoes-authorise/src/read_filters/refusal.rs:13-14` gives the same reason: "Go returns an untyped error, so its [`StoreError`] kind is [`StoreErrorKind::Other`]". But on `main` two of Go's untyped errors have kinds of their own (`ReservedKey`, `InvalidSeqRef`), so being untyped in Go does not by itself decide `Other`.

The rule `main` states for `Other` is "every error Go has no value for" (the `StoreErrorKind` row, `crates/gotoes/src/error.rs:16-18`). Under that rule `Other` is right for the read-filter refusals: no value in Go's `errors.go` stands for them, and `errors.Is` against any of Go's sentinels is false for the untyped errors of `authorise/filters.go`. So the kind is correct and only the stated reason is wrong. The doc comment on `impl StoreError for ReadFilterError` (`refusal.rs:144-145`, "none of Go's error values stands for a refusal of the read-filter rules") states it correctly.

The fix: in the row, drop "as for `gotoes::ReservedKeyError`", or compare instead with a type of kind `Other` that Go has no value for (for example `gotoes::SeqOutOfRange` or `ParseHealthError`). Give the reason as "no Go error value stands for it" rather than "untyped", in the row and at `refusal.rs:13-14`.

## Checked, no finding

- **The new impls against Go.** `impl StoreError for ReadFilterError` (`refusal.rs:143-150`) returns `Other` for every variant. `impl StoreError for Error` (`error.rs:55-61`) returns its variant's kind. Each `is_*` method is the trait's provided default. So every `is_*` is false for every refusal, which matches Go: none of `errors.go`'s sentinels or `Is*` functions reports true for an error built with `errors.New` or `fmt.Errorf` without `%w` (`filters.go:21-97`). The tests check this for all eight refusals, both directly and through `Error` (`error/tests.rs`, and `tests/public_api.rs`, `given_a_refusal_then_its_kind_as_a_store_error_is_other`).
- **The new impls against the rows.** `public-surface.txt` adds exactly the two `impl StoreError` lines. The rows for `ReadFilterError` and `Error` (`MAPPING.md:137-138`) now list `gotoes::StoreError`. The `Error` row says its kind is the variant's, which matches the code. The `Error` row's earlier sentence that the trait is "not on `main` yet" has been replaced, so it is no longer out of date.
- **Idiom.** The impls follow the pattern I1 set for `gotoes`'s own errors: each per-operation error implements the trait, and the crate's `Error` delegates to them. No new public items beyond the two impls. The `# Examples` on `Error` still runs, and its doc names the kind.
- **`TIDY.md`.** The I4 plan entry now says the slice was merged with `main` and implements `StoreError`. That is true. The merge kept both sides' entries. The new item ("A test for `ClientFilters`' private field") describes a test gap. It does not claim the test exists, and it is accurate: the field is private, and only `public-surface.txt` would catch a `pub` field. Per `TIDY.md`, `Filter`'s `#[non_exhaustive]` moves to slice I6. That is why the struct literals in this crate still compile, and the gate passes.

## Observations (no change asked)

- The `StoreError` additions to the rows for `ReadFilterError` and `Error` were made in the slice commit, not in a separate rows commit. The earlier row for `Error` said it would implement the trait once I1 landed. The `ReadFilterError` impl follows how I1 treats `gotoes`'s per-operation errors. I reviewed both here against items 2 to 4 and found no issue besides F2.
- The points carried over from earlier passes still stand (`TIDY.md`, "2026-12-03, slice I4"): the order of grant and client refusals, and Go's `read authorisation failed: ...` texts, which the slice porting `QueryEventsWithError` must keep.
