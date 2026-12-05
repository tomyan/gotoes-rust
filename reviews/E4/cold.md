Commit: a7bc1700b6054d0796b8aac27e0c2be6fe1fbab0
Verdict: pass

Second confirm pass of the cold review of slice E4 (`gotoes-postgres`: the persisted watermark, and founder decision 36), of `a7bc1700b6054d0796b8aac27e0c2be6fe1fbab0`. That commit merges origin/main `e162f16` (slice A8: the store and stream traits and the clock in `gotoes`) into slice-E4. Go reference: `/home/user/gotoes` at `d9c89c7`.

## Rounds so far

- **First round**, of `b8c26fa59b8e4c80df95e7ec6d1050aef49e9671`: verdict fail, with 1 finding (`Error::source` against `MAPPING.md` rows 602 and 607) and 4 notes.
- **First confirm pass**, of `38e23a13b6387bde5712df5ce1b44bfde10e7570`: pass. The finding was resolved by `4e53f89`, which rewords both rows to say that `Malformed`, `Load` and `Encode` give their held error's own source. The previous versions of this file hold both reports.

## What the merge changes

- `git diff 38e23a1 a7bc170 -- crates/gotoes-postgres` is empty, so the slice's code, tests, rows and public surface are as confirmed at `38e23a1`.
- The merge changes `gotoes`. I checked that it changes nothing the slice relies on:
  - **`gotoes::Seq`:** `crates/gotoes/src/seq.rs` is unchanged. Every `Seq` the slice uses (decision 36, the watermark cache, the checkpoint and gap marker functions, the erasure bounds) is as reviewed.
  - **`PreparedEvent`:** A8 changes how `prepare.rs` encodes a payload. The private `prepare_at` now takes an `EncodePayload` bound, through `prepare/encode.rs`. The public `PreparedEvent::prepare` keeps its signature (`P: Payload`). The slice does not touch the append, and `append/failure.rs`'s `sequence_taken`, which the slice shares, uses no `gotoes` item that A8 changes.
  - **`gotoes::StoreError` and `StoreErrorKind`:** moved to `gotoes/src/error/store_error.rs`. None of the slice's files uses them; only earlier slices' `error.rs`, `apply_schema.rs` and `table_name.rs` do, and they build and pass.
  - **The clock seam:** `TIDY.md` "2026-12-05, slice E4" item 1 says that slice E2c moves the watermark's `now: &(dyn Fn() -> Timestamp + Sync)`, and the append's `now`, to `gotoes::Clock`, reading `Timestamp { wall: clock.now(), monotonic: clock.instant() }`. A8's trait has those two methods (`crates/gotoes/src/clock.rs:40-53`: `fn now(&self) -> OffsetDateTime`, `fn instant(&self) -> Instant`, and `sleep`). So the item holds as written, and the seam has the trait it names to move to.
  - **`HealthReporter`** now requires `Send + Sync`. The slice does not implement it.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `a7bc170` exits 0 ("full gate passed"). Every stage passes, including "feature forms". The tests stage ran 1369 tests, with PostgreSQL set up: 1369 passed, 0 skipped.

## Findings

None. The first-round finding stays resolved: `error.rs:54,156-157` and rows 602 and 607 are as confirmed at `38e23a1`.

## Notes (do not change the verdict)

1. The first round's notes 1 to 3 are unchanged, since the crate's code is: the `created` time with no UTC form, the "never moves down" check that cannot fail, and the test role that is never dropped. Note 4 is still partly addressed: one line of the `erasure/expired.rs` doc comment is long.
2. The tests stage took 27.2 s of the 30 s the suite is allowed (`CLAUDE.md`); it took 18.9 s at `38e23a1`. Most of the rise comes from A8's tests; nextest reported 5 as slow. This is not for this slice to settle, but the next slice that adds database tests will reach the limit.
3. Outside this slice: A8 adds `gotoes::EraseScope` and `gotoes::EraseScopeError`. `gotoes-postgres` still has its own `erasure::scope::validate_erase_scope` and `EraseScopeError` (slice P8). The overlap is for the slice that wires the store's erasure to the `gotoes` traits, not for E4.
