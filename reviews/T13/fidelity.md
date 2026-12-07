Commit: b92c90468f503cdba0b785d8c4094580474d94fc
Verdict: pass

# Fidelity review of slice T13

Base c5e285a, reviewed commit b92c904 (branch slice-T13), Go checkout /home/user/gotoes at d9c89c7. The first round reviewed 34e420c; this round re-checks the slice at b92c904.

## Change since the first round (34e420c to b92c904)

`git diff --stat 34e420c b92c904` lists `reviews/T13/` files and one file under `crates/`: `crates/gotoes-testkit/src/contract/fault_tests.rs`, 5 lines added and 2 removed. All seven changed lines are `///` doc comments: on `CASE_THREAD` (the threads named are the case thread and the runtime's threads, its workers and its blocking pool) and on `quiet_case_panics` (`failure` returns the panic's message or `None`; the hook writes to standard error directly). No code line, test function, test attribute, input, expected message or assertion changed. Commit b92c904 changes no file under `crates/gotoes/` and no file under `golden/`.

## What the slice changes

`git diff c5e285a 34e420c` touches four files: `FACTORY.md`, `TIDY.md`, `crates/gotoes-testkit/src/contract/fault_tests.rs` and `crates/gotoes/src/idempotency.rs`. No file under `golden/` changes, and no file under `crates/gotoes/src/idempotency/` (`tests.rs`, `table_tests.rs`, `reason_tests.rs`) changes.

## Test count

| Measure | c5e285a | 34e420c | b92c904 |
|---|---|---|---|
| `cargo nextest list --workspace --all-targets` | 2397 | 2397 | 2397 (not re-run: b92c904 changes comments only) |
| `git grep` of test attributes under `crates/` | 2278 | 2278 | 2278 |
| `git grep` of test attributes in `fault_tests.rs` | | 8 | 8 |

The two `nextest list` outputs of the first round are identical line for line, so no test was added, removed or renamed by the slice. Commit b92c904 changes doc comments only, so it cannot add, remove or rename a test; the attribute counts confirm it.

## Go behaviour touched

| Go test or table | Rust test | Status |
|---|---|---|
| `EqualJSON` (`internal/store/idempotency.go`), table `golden/json_equality.json` | `crates/gotoes/src/idempotency/table_tests.rs` | ported, unchanged: file and golden table not changed; every ordered pair is still checked in both orders |
| `EqualJSON`, table `golden/json_equality_deep.json` | `crates/gotoes/src/idempotency/table_tests.rs` (deep shares) | ported, unchanged |
| `EqualJSON` cases written out in `crates/gotoes/src/idempotency/tests.rs` | same file | ported, unchanged: `assert_equal_json` still checks `equal_json` in both orders, so a refused left text and a refused right text are both still asserted false |
| `TestIdempotencyConflictReason_GivenStoredAndPreparedContent_WhenCompared_ThenClassifiesTheDuplicate` (`internal/store/idempotency_test.go`) | `crates/gotoes/src/idempotency/reason_tests.rs` and tests in `tests.rs` | ported, unchanged: no file changed |
| Contract suites of `internal/testutil` (Rust: `gotoes-testkit`) | the kit's contract tests | unchanged: no contract case or suite file changed |

### `equal_json`

Before, both texts were parsed and the result was `false` unless both parsed. After, a left text that does not parse returns `false` without parsing the right. `parse::document` returns `Option` and has no side effects, so the result is the same for every input. The new order is the order of Go's `EqualJSON`, which returns `false` after `decodeJSON(left)` fails without decoding the right. The library change is not a behaviour change, and it moves the Rust code nearer Go.

### `fault_tests.rs`

These tests are not ported from Go: they check that the kit's own contract cases can fail. The change is confined to the helper `failure`: the case thread and the runtime's workers are named `contract-case`, and a once-installed panic hook writes a panic on such a thread as its place and message without a backtrace, passing every other panic to the replaced hook. The hook changes only what is written to standard error. `failure` still returns the panic payload's message as before (the downcast code is unchanged), and no test function, assertion, expected message or input in the file changed. The added `.expect("a thread for the case")` is in test code, where a failed thread spawn previously panicked inside `std::thread::spawn` all the same.

## Run

First round only; not repeated for b92c904, whose change is comments only.

`cargo nextest run -p gotoes -p gotoes-testkit -E 'test(idempotency) | test(/fault/)'` at 34e420c: 177 tests run, 177 passed (127 fault tests and 34 idempotency tests in the list, plus others matching the filter).

## Findings

- Missing: none.
- Weakened: none.
- Rust tests asserting behaviour no Go test or source supports: none introduced by this slice.
- Commit b92c904: comments only; every ported Go test listed above keeps its equivalent unchanged.
