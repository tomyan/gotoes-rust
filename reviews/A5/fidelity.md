Commit: a2f807efff5f06b910c7cc56fff2b0ac7dabfa5d
Verdict: pass

# Fidelity review, slice A5 (idempotency classification and JSON equality)

Base e2a7c93a7d53df1ab3c0b32d185dbe02f8deb19a. Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (the commit in `golden/SOURCE`; an ancestor of `origin/main`). This replaces the review at a53d9d8.

## Changes since a53d9d8

Outside `reviews/`, a2f807e changes two files:

- `crates/gotoes/tests/public_api.rs` puts back `assert_value_type::<IdempotencyConflictReason>();` and its import. The 4742460 tree had this line and the rebase dropped it. It checks at compile time that the type is `Clone + Debug + PartialEq + Eq + Send + Sync`. The derives are listed in the `MAPPING.md` row, and there is no Go behaviour to check. Putting it back makes the checks stronger, not weaker.
- `crates/gotoes/src/idempotency/table_tests.rs` rewords its module doc comment. The new text lists the long number arrays and the six short texts in `golden/json_equality_deep.json`. Both match the generator's `jsonDeepInputs`, which has `counting(1001, ...)` and `counting(1002, ...)` plus `[]`, `{}`, `1`, `[1]`, `{"":1}` and `[`. No code changed.

Between a53d9d8 and a2f807e nothing changed in `golden/` or `scripts/`, and no other test changed.

## Go tests and their Rust equivalents

Go file: `internal/store/idempotency_test.go`. Rust unit tests are in `crates/gotoes/src/idempotency/tests.rs` (`tests::`) and `table_tests.rs` (`table_tests::`).

| Go test / case | Status | Rust test |
|---|---|---|
| `TestIdempotencyConflictReason_GivenStoredAndPreparedContent_WhenCompared_ThenClassifiesTheDuplicate` / "identical JSON with different object order and numeric notation" (want `""`) | ported | `tests::given_identical_json_with_different_object_order_and_numeric_notation_then_no_reason`: the same four inputs, `None` by `assert_eq!` |
| same test / "different large integer payload" (want `"payload differs"`) | ported | `tests::given_a_different_large_integer_payload_then_the_payload_differs`: the same inputs; the variant by `assert_eq!` and its text `payload differs` word for word |
| same test / "different schema type with identical payload" (want `"schema type differs"`) | ported | `tests::given_a_different_schema_type_with_identical_payload_then_the_schema_type_differs`: the same inputs; the variant by `assert_eq!` and its text `schema type differs` word for word |

Go's empty string for an identical retry is `None` in Rust, and Go's `PreparedEvent` and `StoredEventContent` arguments are the four values read from them. Both are in the `MAPPING.md` row "Idempotency (slice A5)", `store.IdempotencyConflictReason`.

Nothing is missing and nothing is weakened.

## Other Go tests that name the slice's functions or constants

At 9bdd029, `EqualJSON`, `IdempotencyConflictReason` and the two reason constants appear in `internal/store/idempotency.go`, `internal/store/idempotency_test.go`, `memorystore/append.go`, `postgresstore/append.go`, `periodic/lease.go`, `workflows/refusal.go`, `postgresstore/append_statement_duplicate_test.go` and `workflows/payload_shape_stores_test.go`. No Go test calls `EqualJSON` directly. Only the test in the table above calls `IdempotencyConflictReason`. The two other test files use `store.IdempotencyPayloadReason`: one to check a Postgres duplicate append, the other to build a fake store's error. Both belong to the store slices and are not counted here, as with the store, server, client, workflow and periodic tests the 4742460 review listed.

## Rust tests with no Go test behind them

All of these assert behaviour of the Go source, and I checked each one against it:

- `table_tests::given_every_ordered_pair_of_the_texts_..._share_N_of_6` (6 shares) and `..._deep_texts_..._share_N_of_6` (6 shares) check Go's `EqualJSON` answer for every ordered pair of the 852 texts in `golden/json_equality.json` (5190 equal pairs) and the 39 in `golden/json_equality_deep.json` (46 equal pairs). Each share asserts the table size and the count of equal pairs, and then that no pair differs. `table_tests::given_each_reason_when_displayed_...` checks Go's two constants. `table_tests::given_each_case_of_the_table_...` checks all 17 classified cases, each by exact text. The generator calls `store.EqualJSON`, `store.IdempotencyConflictReason` and the two constants directly.
- The rule tests in `tests.rs` that were already there at 4742460 are unchanged. The 4742460 review checked them against Go.
- These four tests in `tests.rs` were added in a53d9d8: `given_more_than_ten_thousand_arrays_or_objects_side_by_side_then_the_value_is_json`, `given_a_value_written_over_several_lines_then_it_equals_its_one_line_form` (including `\f`, `\v`, U+00A0 and U+FEFF not counting as white space), `given_a_number_gos_big_rat_refuses_then_what_follows_it_is_not_part_of_it` and `given_schema_types_of_which_one_is_empty_or_has_white_space_then_the_schema_type_differs`. I wrote a Go program at 9bdd029 that runs every literal pair these tests assert (in both argument orders) and every classification through `store.EqualJSON` and `store.IdempotencyConflictReason`. I ran the examples in the doc comment on `equal_json` (`-0`, `0e1000001`, `0e9223372036854775808`, `1e1000001`, `1E1000001`, `10e1000000`, `1.0e1000001`) and the pairs in `tests/public_api_idempotency.rs` the same way. There was no mismatch.
- `crates/gotoes/tests/public_api_idempotency.rs` holds the three public-API tests that were in `public_api.rs` before the rebase. They also assert `Clone`, `PartialEq` and the `Debug` text `SchemaTypeDiffers`. These, and the trait check put back in `public_api.rs`, have no Go equivalent: they test the Rust enum's derives, which the `MAPPING.md` row lists, and claim no Go behaviour.

No Rust test asserts behaviour that the Go source does not support.

## Golden files

I ran `scripts/gen-golden` against a clean clone of the Go repository checked out at 9bdd029, on a scratch copy of the tree at a53d9d8. `golden/` and `scripts/` are identical at a2f807e, so the result holds for this commit. The generator writes 11 files, and all 11 are byte for byte the committed ones: `git status` in the copy was empty afterwards, and `golden/SOURCE` was unchanged. The files are `events.json`, `filter_contract.json`, `health.json`, `idempotency.json`, `json_equality.json`, `json_equality_deep.json`, `query_options.json`, `read_filters.json`, `reserved_keys.json`, `seq_ref.json` and `times.json`.

## Runs

These ran on the work tree at 3cd422d. Its code is the same as a2f807e; 3cd422d changes only `reviews/`.

- `go test ./internal/store -run TestIdempotencyConflictReason -count=1 -v` at 9bdd029: all three cases pass.
- `cargo test -p gotoes --offline idempotency`: 31 passed.
- `cargo test -p gotoes --offline --test public_api --test public_api_idempotency`: 9 and 3 passed.
