Commit: a76853ea4e5c32fa4bf084b1e1e704e389a1877b
Verdict: fail

This is the third confirm pass of the cold review of slice DO2 (the Durable Object store preview, decision 113). The base is `6a3a6c7f` and the Go reference is `8fb72a1`. The last pass was at `704455ce`, with verdict fail on finding 8 only. This pass reviews `git diff 704455ce a76853ea -- . ':!reviews'`, which changes three things:

- `MAPPING.md`'s `WorkersSleep` row (finding 8);
- `TIDY.md` item 14;
- `row_tests.rs`, whose wrong-type cases move into the table `WRONG_TYPE` and gain a case for non-UTF-8 text in `expires_seconds`.

Gate: I ran `scripts/check full` at `a76853ea` in a scratch worktree. It had its own `CARGO_TARGET_DIR`, with `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`. These settings change only how it builds; no check was changed. It exited 0 with "full gate passed". Deep was not run, as instructed.

The verdict is `fail` on one point: finding 8's new `Send` note says something the code does not do. I suggested that wording in the last pass, and it was wrong.

## Earlier findings

### 1. The refactor changed `gotoes-sqlite`'s `Storage` text for a column of the wrong type: still resolved

No code changed. The test's cases are now in `WRONG_TYPE` (`common/sql/row_tests.rs:204-240`). The seven earlier cases are unchanged, with the same changes and the same texts. The new case writes `CAST(X'FF' AS TEXT)` into `expires_seconds` and expects `Invalid column type Text at index: 11, name: expires_seconds`. That is what rusqlite's `Row::get::<Option<i64>>` gives: `FromSql for i64` returns `InvalidType` for any text, whether or not it is UTF-8. The case refuses the adversary's M5 (`optional_integer` calling `next_value(true)`), as `reviews/DO2/adversary.md` round 3 records.

### 2 to 7: still resolved

None of `common/open.rs`, `store.rs`, `binding.rs`, `alarm/`, `.cargo/mutants.toml`, `FACTORY.md`, `skills/gotoes/SKILL.md` or `gotoes-localstore` changed since `704455ce`. The only `MAPPING.md` change is the `WorkersSleep` row, and the only `TIDY.md` change is item 14.

### 8. Two `MAPPING.md` rows disagreed on a sleep of zero: partly resolved, one statement still untrue

The zero case is resolved. `WorkersSleep`'s row (`MAPPING.md:438`) now says: "a sleep of zero is ready when first polled, with no `setTimeout`". That matches `clock.rs:96-114`: `remaining` is 0, so the first poll returns `Ready` before it makes any `Delay`. It also agrees with `WorkersClock`'s row, which cites it.

The new `Send` note is wrong for a sleep above zero. It says: "natively it never holds a `Delay`: a sleep above zero panics when it would make one". In fact the future makes a `Delay` and holds it before anything panics:

- `clock.rs:111` builds the `Delay` with `Delay::from(Duration::from_millis(step))`. In `worker` 0.10.0 (`src/delay.rs`, `impl From<Duration> for Delay`), that is plain Rust. It stores the duration and an `Rc<Cell<bool>>` and calls no JavaScript, so it does not panic natively.
- `clock.rs:112` stores it in `self.step`, as `SendFuture<Delay>` (it holds a `!Send` `Rc` there).
- The loop then polls it. `Delay::poll` builds a `Closure` and calls the imported `setTimeout`. Natively, that call to a JavaScript import is where it panics.

So natively a sleep above zero does hold a `Delay` when it panics. The `Send` reasoning itself still holds: on that panic the future is on the thread that polled it, and nothing is left running. But the stated reason is untrue. In the last pass I suggested this exact wording ("it panics before making one"). My suggestion was wrong; it was not the author's error.

Fix: in the row's `Send` note, say what happens. Natively, a sleep above zero panics on its first poll, in its first `Delay`'s `setTimeout`, on the thread that polls it. A sleep of zero makes no `Delay`.

## Checked, not a finding

- `TIDY.md` item 14 says three things, and each is accurate:
  - The pass of `704455c` was capped, with one class (b) survivor, M5.
  - A case added later to `given_a_column_of_the_wrong_type_then_its_read_names_the_column` refuses M5. This is the new `expires_seconds` case above.
  - The same pass lists wrong forms of `Sql::rows`'s wrapping that no native test reaches. These are W1 onwards in `adversary.md`, and the class (c) note on the column names.
- `WRONG_TYPE` is a test-only `const` in `row_tests.rs`. It adds no library behaviour.
- As before: for a stale read, `State::read` takes a newer read's resolved base, where the row says "as if the base were none" (`alarm/state.rs`). The result is no later than the row's rule gives, so it is safe.
