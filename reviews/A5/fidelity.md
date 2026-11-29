Commit: 474246006a5f66272b5f7dc1ef66859e8fc4e04e
Verdict: pass

# Fidelity review, slice A5 (idempotency classification and JSON equality)

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (the commit in `golden/SOURCE`).

## Go tests and their Rust equivalents

Go file: `internal/store/idempotency_test.go`. Rust unit tests are in `crates/gotoes/src/idempotency/tests.rs` (`tests::`) and `table_tests.rs` (`table_tests::`).

| Go test / case | Status | Rust test |
|---|---|---|
| `TestIdempotencyConflictReason_GivenStoredAndPreparedContent_WhenCompared_ThenClassifiesTheDuplicate` / "identical JSON with different object order and numeric notation" (want `""`) | ported | `tests::given_identical_json_with_different_object_order_and_numeric_notation_then_no_reason` (same four inputs, `None`); also case 1 of `golden/idempotency.json`, checked by `table_tests::given_each_case_of_the_table_when_classified_then_the_reason_is_gos` |
| same test / "different large integer payload" (want `"payload differs"`) | ported | `tests::given_a_different_large_integer_payload_then_the_payload_differs` (same inputs; the variant and its text `payload differs`); also case 2 of the table |
| same test / "different schema type with identical payload" (want `"schema type differs"`) | ported | `tests::given_a_different_schema_type_with_identical_payload_then_the_schema_type_differs` (same inputs; the variant and its text `schema type differs`); also case 3 of the table |

Go's empty string for an identical retry is `None` in Rust, and Go's `PreparedEvent` and `StoredEventContent` arguments are the four values read from them; both are rows of `MAPPING.md` ("Idempotency (slice A5)", `store.IdempotencyConflictReason`). The comparison is exact in each ported case: the variant by `assert_eq!`, and the reason text word for word.

Nothing is missing and nothing is weakened.

## Other Go tests that assert `EqualJSON` or `IdempotencyConflictReason` directly

None. In the Go repository the two functions are named only in `internal/store/idempotency.go`, `internal/store/idempotency_test.go`, `memorystore/append.go`, `postgresstore/append.go` and `workflows/refusal.go` (`sameInput`, a wrapper with no test of its own). No Go test calls `EqualJSON`; the only test that calls `IdempotencyConflictReason` is the one in the table above.

## Out of scope for this slice (how a store or a caller uses the classification)

Listed so that later slices pick them up; not counted here.

- `memorystore/idempotency_conflict_test.go`, `memorystore/store_test.go`, `memorystore/batch_test.go`: the memory store classifying a duplicate append.
- `postgresstore/idempotency_conflict_test.go`, `postgresstore/append_statement_duplicate_test.go`, `postgresstore/append_get_by_seq_test.go`: the Postgres store classifying a duplicate append.
- `internal/eventserver/idempotency_test.go`, `internal/eventclient/idempotency_test.go`: the reason text crossing the HTTP boundary.
- `internal/testutil/seq_ref_encoding_contract.go`, `internal/testutil/eventstore_test.go`: store contract tests whose expected error carries `payload differs`.
- `errors_test.go`, `errors_classify_test.go`, `errors_single_answer_test.go`: `gotoes.ErrIdempotencyConflict` itself (its text and unwrapping), not the classification.
- `workflows/refusal_test.go`, `workflows/payload_shape_test.go`, `workflows/payload_shape_stores_test.go`, `workflows/instance_start.go` (`sameInput`): workflow refusals built on the comparison.
- `periodic/lease_test.go`, `periodic/lease_conflict_test.go`, `periodic/periodic_test.go`, `periodic/periodic_contention_test.go`, `coordination/lease_contention_test.go`: callers branching on the reason text.

## Rust tests with no Go test behind them

Each asserts behaviour of the Go source, and was checked against it:

- `table_tests::given_every_ordered_pair_of_the_texts_...` (3 shares) and `..._deep_texts_...` (4 shares): Go's `EqualJSON` answer for every ordered pair of 629 texts and of 26 deep texts. `table_tests::given_each_reason_when_displayed_...` and `given_each_case_of_the_table_...`: Go's two constants and 14 classified cases. The tables are produced by `golden/gen/main.go` calling `store.EqualJSON`, `store.IdempotencyConflictReason` and the two constants.
- The rule tests in `tests.rs` (both reasons differing, bytes that are not JSON, key order, arrays, exact numbers, repeated keys, texts that are not one JSON value, exponents `big.Rat` refuses, string escapes and U+FFFD, the nesting limit of 10000) and the three additions to `crates/gotoes/tests/public_api.rs`. I ran every literal pair and classification these tests assert (67 pair assertions in both argument orders, 6 classifications) through the Go functions at 9bdd029: no mismatch.
- `public_api.rs` also asserts `Clone`, `PartialEq` and the `Debug` text `SchemaTypeDiffers` of the Rust enum: Rust-only form, a row of `MAPPING.md` (the derives), no Go behaviour claimed.

No Rust test asserts behaviour the Go source does not support.

## Golden files

`golden/gen/main.go` from the work tree, copied into a clone of the Go repository at 9bdd029 under `internal/zz_goldengen/` and run into an empty directory. All seven outputs are byte for byte the files in `golden/`: `events.json`, `filter_contract.json`, `idempotency.json`, `json_equality.json`, `json_equality_deep.json`, `query_options.json`, `times.json`.

## Runs

- `go test ./internal/store -run TestIdempotencyConflictReason -count=1` in the clone: ok.
- `cargo test -p gotoes --offline idempotency`: 22 passed. `cargo test -p gotoes --offline --test public_api`: 12 passed.
