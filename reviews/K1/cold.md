Commit: 13d347dc129bbef17bba84b12181579c8d1637bf
Verdict: fail

Confirm pass of the cold review of slice K1, the `gotoes-client` crate, on `13d347d`.

- `2522af8` merges main `e162f16`, slice A8: the store and stream traits in `gotoes`.
- `13d347d` renames `Client::get_event_by_seq` to `event_by_seq`, as A8's `EventStore::event_by_seq` is named, and rewrites two sentences of the K1 section header in `MAPPING.md`.

The earlier rounds passed on `3358f31`, `af9a761` and `199ef83`. Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7`.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` in the checkout at `13d347d`: exit 0. 1390 tests passed in 14.9 s; doc tests, docs, feature forms and dependencies passed.

## The rename

`git diff 199ef83 13d347d -- crates/gotoes-client` renames the method and does nothing else. The rename is in four places:

- `read.rs`, the method;
- `client.rs`, the doc example;
- `public-surface.txt`;
- `tests/client/read.rs`, the tests.

The `§9 GET /v1/events/{seq}` row has the new name and says why: A8's name, without Go's `Get`. The row's behaviour text is unchanged. No other name in the crate or its rows still says `get_event_by_seq`. The header now says that A8 "added [the store traits] to `gotoes` while this slice was built". The rename is correct, and is the idiomatic name (C-GETTER).

## Finding

1. **`StoreError::existing_seq` gives `None` for the client's refusals that carry a stored sequence (items 1 and 5).**

   **What A8 added.** `crates/gotoes/src/error/store_error.rs:158-168` gives `StoreError` a provided method, `existing_seq(&self) -> Option<Seq>`, that returns `None`. Its contract says: "The sequence of the stored event an `EventAlreadyExists` or `IdempotencyConflict` error names: Go's `Sequence` of `ErrEventAlreadyExists` and `ErrIdempotencyConflict`, which code generic over a store reads ... Provided as `None`; a store's error returns the sequence for those two kinds."

   **What the client does.** `gotoes_client::Refusal` (`refusal.rs`, `impl StoreError for Refusal`) and `gotoes_client::Error` (`error.rs`, `impl StoreError for Error`) define only `kind`, so both inherit the default. Take a 409 `event_already_exists` with `"sequence": 12345`. Its `Error::Refused` reports `kind() == EventAlreadyExists` and `existing_seq() == None`, and the same holds for `idempotency_conflict`. `Error` does not pass `existing_seq` through to the error it holds, either.

   **Why it matters.** This merge is what makes the default reachable. The answer is wrong by the trait's own contract, and it differs from Go:
   - Go's client sets `Sequence` on the conflict error it returns (`internal/eventclient/client.go:94-97`).
   - Go's generic code reads it: `workflows/append_result.go:30-34` and `coordination/attempt_holder.go:51-56`, the callers `TIDY.md` "slice A8" item 5 names.
   - Code generic over `E: StoreError` already exists on main and wraps the client's errors without complaint: `BackoffError<E>` and `SnapshotError<S, B>`, whose rows say they pass on the wrapped error's `existing_seq`. Given a client error, they report "no stored sequence" for an identical retry.

   **Why the deferral no longer holds.** The K1 rows (section header) and `TIDY.md` "2026-12-05, slice K1" item 8 leave `existing_seq` to "the slice that implements the store traits on `Client`". That choice was made while `existing_seq` did not exist. It is a method of `StoreError`, which this slice already implements on both types, not of `EventStore`. The trait slice is not needed for it, and the data is in hand: the sequence is in `Refusal::body().kind`.

   **The fix.**
   - On `Refusal`: return `Seq::try_from(sequence).ok()` for `ErrorKind::EventAlreadyExists` and `ErrorKind::IdempotencyConflict`. That gives `None` for the 0 of a key repeated in a batch, as the contract says.
   - On `Error`: pass the method through to the error it holds.
   - Rows: add `existing_seq` to the `Refusal` and `Error` rows, and drop the deferral from the header and from TIDY item 8. That is a row change, for the lead.
   - Or, if the lead keeps the deferral: record in the `Refusal` and `Error` rows that `existing_seq` returns `None` until the trait slice, contrary to the trait's contract, and take that to the founder.

## Note, not a finding on behaviour

`TIDY.md:491` (K1 item 10, adversary survivor C2) still names `get_event_by_seq`, a method that no longer exists under that name. The test it asks for is a test of `event_by_seq`. Rename it when the item is next touched.

## Earlier findings

All four are still fixed at `13d347d`. The client's source changed in this range only by the rename.

1. **`EncodeError`'s conversion.** It has no public `From<serde_json::Error>`.
2. **The password in `BaseUrlError`'s text.** User information is written `<user information>`.
3. **`append_batch`'s argument.** It takes `&BatchRequest`.
4. **`Client::new`'s `# Errors`.** It names all four rules.

## Other effects of the merge on the client

From A8, `gotoes` gains `futures-core` and `tokio` as dependencies (`Cargo.lock`). The items the client uses keep their signatures:

- `PreparedEvent::prepare` and `BatchContext`;
- `EventParams`, `Seq` and `Event`;
- `StoreErrorKind` and its variants, now in `error/store_error.rs`, re-exported unchanged.

Apart from `existing_seq` above, nothing the client relies on changes.
