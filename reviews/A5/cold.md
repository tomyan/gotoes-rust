Commit: a53d9d88d96fc8620345ec882d02b098b541a2f3
Verdict: fail

Cold review of slice A5 (idempotency classification and JSON equality),
confirm pass. Base e2a7c93a7d53df1ab3c0b32d185dbe02f8deb19a, Go reference
gotoesdev/gotoes 9bdd029 (`internal/store/idempotency.go`), Go 1.24.7.

The verdict is fail because the rebase onto main lost one assertion of the
public API test (finding 1), and the test that lost it still says it covers
each public type. Both findings of the first cold review are fixed. No
difference in behaviour from Go was found.

## Earlier findings, checked against a53d9d8

1. Rustdoc of `equal_json` on refused numbers: **fixed.**
   `crates/gotoes/src/idempotency.rs:68-77` now says zero is exempt from
   the million limit, that the limit is on the exponent less the digits
   after the point, and that an exponent that does not fit 64 bits is
   refused even for zero. Each example in the paragraph was run through Go's
   `store.EqualJSON` at 9bdd029 and through `gotoes::equal_json` (scratch
   crate depending on this commit): `0e9223372036854775808` vs `0` false,
   `0e9223372036854775807` vs `0` true, `-0` and `0e1000001` vs `0` true,
   `1e1000001` vs `1E1000001` and vs `10e1000000` false, `1.0e1000001` vs
   `10e1000000` true, `1`/`1.0`/`1e0` equal, `9007199254740992` vs
   `9007199254740993` false. Go and Rust agree on every one, and every one
   is what the documentation says.
2. `MAPPING.md:54`, `LatestN` row naming slice A5: **fixed.** It now says
   "settled when the stores are ported".

## Findings

1. `crates/gotoes/tests/public_api_idempotency.rs` and
   `crates/gotoes/tests/public_api.rs:160-178`: the rebase dropped
   `assert_value_type::<IdempotencyConflictReason>();`. At 4742460 that line
   was at `crates/gotoes/tests/public_api.rs:212`, inside
   `given_each_public_type_then_it_has_the_traits_an_application_relies_on`
   (`git diff e7ad7e3 4742460 -- crates/gotoes/tests/public_api.rs` shows
   it as one of A5's additions). It is in neither file at a53d9d8
   (`grep -n assert_value_type crates/gotoes/tests/*.rs`). The new file
   checks `Clone`, `Debug`, `PartialEq` and `Eq` by use, but nothing in the
   crate now checks that `IdempotencyConflictReason` is `Send` and `Sync`.
   That is a test loosened by the merge, and the test name "given each
   public type then it has the traits an application relies on" is no
   longer true: one public type is missing from it. Every other A5 line of
   the old `public_api.rs` (the import, `go_constant`, the three quote
   constants and the three tests) is in the new file unchanged. Fix: put the
   line back in `public_api.rs` (where every other type's traits are
   checked) and import the type there.

2. Not blocking. `crates/gotoes/src/idempotency/table_tests.rs:6-9` says
   `golden/json_equality_deep.json` holds values nested to the limit and
   values holding more than 10000 arrays or objects side by side. The table
   also holds `counting(1001, ..)` and `counting(1002, ..)` (arrays of 1001
   and 1002 numbers, `golden/gen/main.go`, `jsonDeepInputs`) and six
   shallow texts. The statement is incomplete rather than false; Go's
   generator comment ("Deep and wide values, with a few shallow ones")
   states it fully.

## Merges

- `LEDGER.md`, `MAPPING.md`, `crates/gotoes/src/lib.rs`,
  `crates/gotoes/public-items.txt`, `crates/gotoes/public-surface.txt`,
  `golden/gen/main.go`: `git diff e2a7c93 a53d9d8` on each shows only A5's
  additions plus the corrected `LatestN` row and the reworded crate doc
  line in `lib.rs`. Nothing of main's side is removed.
- No conflict marker anywhere in the tree (`grep -rnE
  '^(<<<<<<<|=======$|>>>>>>>)'`, excluding `.git`).
- Golden files: `golden/gen/main.go` copied into a clone of the Go
  repository at 9bdd029 and run into an empty directory. All ten files it
  writes are byte-for-byte the committed ones (`events`, `filter_contract`,
  `health`, `idempotency`, `json_equality`, `json_equality_deep`,
  `query_options`, `reserved_keys`, `seq_ref`, `times`). `read_filters.json`
  is not written by it, as documented.
- The only lost item found is finding 1.

## What was checked and held

- `scripts/check full`, run by me with `CARGO_TARGET_DIR` unset and then set
  to a scratch directory: exit 0 (291 tests).
- The code of `crates/gotoes/src/idempotency/{number,parse,text}.rs` is
  unchanged since 4742460 (`git diff 4742460 a53d9d8` on them is empty) and
  `idempotency.rs` changed only in rustdoc, so the first cold review's
  differential run against Go (20 million pairs, no difference) still
  applies. Reading `idempotency.go` again: schema type compared first as
  text, then `EqualJSON`; empty reason maps to `None`.
- New tests: two of the adversary's mutants reapplied to a copy of this
  commit. `ws_key_only_spaces` now fails the pair tables;
  `depth_never_decrement` fails the six deep-table shares and
  `given_more_than_ten_thousand_arrays_or_objects_side_by_side_then_the_value_is_json`.
  The other fifteen were not reapplied.
- Counts stated in the commit message and `MAPPING.md`: 852 texts (852^2 =
  725904 ordered pairs), 39 deep texts, 5190 and 46 equal pairs, 17 reason
  cases: as the golden files hold and as the tests assert. "17 wrong
  implementations" is the adversary report's 10 + 3 + 4.
- Public surface: unchanged from 4742460 and matching the A5 rows of
  `MAPPING.md`. No `#[expect]` or `#[allow]` in the diff.
