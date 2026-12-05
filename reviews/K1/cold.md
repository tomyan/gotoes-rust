Commit: aba12fe3075c9b2620d3121ef2d9a96904b94c9b
Verdict: pass

Confirm pass of the cold review of slice K1, the `gotoes-client` crate, on `aba12fe`. The pass on `13d347d` failed on one finding: `StoreError::existing_seq`, which slice A8 added, kept its provided `None` on the client's errors. `aba12fe` implements it. Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7`.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` in the checkout at `aba12fe`: exit 0. 1392 tests passed in 22.6 s; doc tests, docs, feature forms and dependencies passed.

## The finding of the pass on `13d347d`

1. **`existing_seq` was `None` for the client's refusals that carry a stored sequence.** Fixed.

   **`Refusal`.** `crates/gotoes-client/src/refusal.rs` implements `existing_seq`. For `ErrorKind::EventAlreadyExists` and `ErrorKind::IdempotencyConflict` it returns `Seq::try_from(sequence).ok()`; for every other kind it returns `None`. That is the trait's contract (`gotoes/src/error/store_error.rs:158-168`):
   - the sequence for those two kinds;
   - `None` for the 0 a batch sends for a key repeated inside it (`PROTOCOL.md` section 5);
   - `None` for every other error.

   A negative sequence, which `PROTOCOL.md` does not send, also gives `None`.

   **`Error`.** `crates/gotoes-client/src/error.rs` passes `existing_seq` through to the error it holds, for all six variants. The other five errors keep the provided `None`, which is right: none of them names a stored event.

   **Tests.** `tests/client/errors.rs` checks `existing_seq` on `Refusal` and on `Error`:
   - every kind of the table, with the sequence 7 for the two conflict kinds and `None` for the rest;
   - 0 for both conflict kinds;
   - a negative sequence;
   - a response that is not a refusal (`Error::Response`).

   **Rows and `TIDY.md`.** The `Refusal` and `Error` rows of `MAPPING.md` name `existing_seq` and say what it returns. The deferral is gone from the K1 section header, and `TIDY.md` "2026-12-05, slice K1" item 8 now says the method is implemented in K1.

   This matches Go: the conflict error of Go's client carries `Sequence` (`internal/eventclient/client.go:94-97`), and Go's generic callers read it (`workflows/append_result.go:30-34`, `coordination/attempt_holder.go:51-56`).

## Earlier findings

All four of the first round are still fixed at `aba12fe`. `git diff 13d347d aba12fe` touches only `error.rs`, `refusal.rs`, the error tests, `MAPPING.md`, `TIDY.md` and the review files.

1. **`EncodeError`'s conversion.** It has no public `From<serde_json::Error>`.
2. **The password in `BaseUrlError`'s text.** User information is written `<user information>`.
3. **`append_batch`'s argument.** It takes `&BatchRequest`.
4. **`Client::new`'s `# Errors`.** It names all four rules.

`event_by_seq` (the rename in `13d347d`) is unchanged.

## Notes, not findings

- **An unused import in a doc example.** The `Refusal` example in `refusal.rs` now imports `gotoes::Seq` and does not use it. Doc tests allow unused imports, so the gate passes. The example still reads the sequence by hand from `body().kind`; `existing_seq()` now does that. Tidy it when the file is next touched.
- **An old name left in `TIDY.md`.** Item 10's C2 names `event_by_seq` in its first sentence, but its "Test that would refuse it" still writes the call as `get_event_by_seq(12347)`.

## New findings

None.
