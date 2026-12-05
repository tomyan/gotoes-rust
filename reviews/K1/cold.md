Commit: 543ed343013a0f1f04072cfafed0f69519e99452
Verdict: pass

Confirm pass of the cold review of slice K1, the `gotoes-client` crate, on `543ed34`. The previous pass, on `aba12fe`, passed with two notes. Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7`.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` in the checkout at `543ed34`: exit 0. 1392 tests passed in 18.5 s; doc tests, docs, feature forms and dependencies passed.

## The change since `aba12fe`

`git diff aba12fe 543ed34` changes three files outside `reviews/`. The library's behaviour is unchanged.

- **`crates/gotoes-client/tests/client/append.rs`.** Two `existing_seq` assertions are added to the ported Go idempotency tests:
  - the identical retry (`TestClientAddEvent_GivenAnIdenticalRetry...`) asserts `Some(first)`;
  - the conflicting retry (`TestClientAddEvent_GivenAConflictingRetry...`) asserts `Some(seq(12345))`.

  This is what Go's `ErrIdempotencyConflict.Sequence` carries (`internal/eventclient/client.go:94-97`).
- **`crates/gotoes-client/src/refusal.rs`, the doc example.** It now reads the stored sequence through `StoreError::existing_seq` and the reason from the body. Every import is used, and it compiles as a doc test. Its introduction says what it does.
- **`TIDY.md`, K1 item 10, C2.** The test it asks for now calls `event_by_seq(12347)`.

Both notes of the pass on `aba12fe` are settled: the unused import, and the old name in item 10.

## Earlier findings

All still fixed at `543ed34`; the library's code is unchanged since `aba12fe`.

- **The first round, on `4099a5f`:**
  1. **`EncodeError`'s conversion.** It has no public `From<serde_json::Error>`.
  2. **The password in `BaseUrlError`'s text.** User information is written `<user information>`.
  3. **`append_batch`'s argument.** It takes `&BatchRequest`.
  4. **`Client::new`'s `# Errors`.** It names all four rules.
- **The pass on `13d347d`:**
  1. **`existing_seq` on the client's errors.** `Refusal::existing_seq` gives the stored sequence for `event_already_exists` and `idempotency_conflict`, and `None` for 0, a negative sequence and every other kind. `Error` passes it through to the error it holds. The rows say so.

## New findings

None.
