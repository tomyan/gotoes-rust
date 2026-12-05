Commit: 398e2963122281d3b53818ce55d6b8c6d19adbfc
Verdict: pass

This is a confirm pass of the cold review of slice B1, on the merge `643723918de3272d4b90dfd9a26e890b6f5ce1de`. That merge brings `origin/main` at `f891219` (slice E2c, tidy-T8, the 280-line limit, and the change to `scripts/public-surface`) into slice-B1 at `1d6164a`.

The verdict names `398e296`, the branch head. `398e296` differs from `6437239` only in `TIDY.md` (one line: item 16 of "2026-12-05, slice B1") and in `reviews/B1/`. At `6437239` alone, finding 11 below is a gap that nothing records, and I would fail that commit. At `398e296` the gap is recorded with an owner, as `TIDY.md` item 12 records the same gap for `gotoes-client`, which the rows review accepted.

## What I ran

**Gate.** `scripts/check full` in my own worktree at `6437239` exited 0: "full gate passed", 1672 tests run, 1672 passed, 0 skipped. The worktree is removed. `398e296` changes no code.

**B1's code is unchanged by the merge.**
- B1's files are every `crates/` file that a non-merge commit in `846a26c..c8209b9` touches (58 files). Across the merge, `git diff c8209b9 6437239 -- <those files>` changes only the four `public-surface.txt` files of `gotoes`, `gotoes-protocol`, `gotoes-server` and `gotoes-dev-server`.
- Each change to those four files is a deleted line for a derive or an `impl` of a crate-private type. Examples are `AddressError`, `Lines`, `EventLine`, `DoneLine`, `Request`, `TypedEncoding` and `ErasedPayload`. That is what the regenerated script records under factoring finding 92 (`FACTORY.md`, "Structure"). No public line of B1 was lost.
- `git diff --stat origin/main 6437239 -- crates` lists only B1's files.

**`TIDY.md`.** Main's text at `f891219` is the first part of the merged file, unchanged. B1's section "2026-12-05, slice B1" is the same as at `c8209b9`. Both checks were done with `diff`.

**The 280-line limit.** None of B1's source files is over 280 lines. The longest is `crates/gotoes-protocol/src/query.rs` at 279 lines. Four of B1's test files are over 280 lines: `decode_tests.rs` 313, `options_tests.rs` 287, `query_tests.rs` 302, `encoded_payload/tests.rs` 468. All are within the 500-line limit for test files (`scripts/structure-check:3`). The gate's structure stage passed.

**E2c with B1's provided methods.** `gotoes-postgres` compiles and its tests pass in the gate. `conflict_reason` and `batch_position` are provided methods, so E2c's `impl StoreError for Error` (`crates/gotoes-postgres/src/error.rs:134-155`) compiles without them.

## Earlier findings

1 to 10. **Resolved**, as the earlier passes recorded. The merge changes none of B1's code.

## Finding on the merge

11. **`gotoes_postgres::Error` holds a conflict's reason and a preparing error's position, but does not give them.**

    - **What is wrong.** E2c's `gotoes_postgres::Error` has the variants `IdempotencyConflict { seq, reason }` and `Prepare(PrepareError)` (`crates/gotoes-postgres/src/error.rs:43-59`). Its `StoreError` impl overrides `kind` and `existing_seq` only (`error.rs:134-155`). So `conflict_reason()` returns `None` for a conflict, and `batch_position()` returns `None` for a preparing error.
    - **Why that contradicts B1.** B1's trait documentation says "a store's error returns the reason for that kind" (`crates/gotoes/src/error/store_error.rs`). B1's mapping answers a conflict without a reason as 500 `internal`.
    - **Reach.** No route reaches it yet, because `PostgresStore` does not implement `gotoes::EventStore` at `6437239`. I checked with `grep "impl.*EventStore for"`, which finds no match in `gotoes-postgres`.
    - **Status.** Found by me on `6437239`, and independently by the rows reviewer. **Recorded by deferral** at `398e296`, in `TIDY.md` "2026-12-05, slice B1" item 16. The item names the two methods, the cause and the effect on the server. It gives the fix to the slice that implements `EventStore` on the PostgreSQL store, or to the next slice that changes `gotoes-postgres`. That matches how item 12 handles `gotoes-client`.
    - **Verdict effect.** As a stated limitation with an owner, and unreachable today, it does not block the merge. It is not resolved in code.

## Observations, not counted against the verdict

These are unchanged from earlier passes:

- `crates/gotoes-dev-server/src/main.rs:47`: if `local_addr` fails, the binary reports the address it was given.
- The `unwrap_or_default()` fallbacks in `error_body.rs` and `query.rs` cannot be reached.
- `TIDY.md` item 15 records the tests the adversary still owes.
