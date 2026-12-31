Commit: 704455cea19acb9c2241e2b1f98f6df06213aa85
Verdict: fail

Second confirm pass of the cold review of slice DO2 (the Durable Object store preview, decision 113). Base `6a3a6c7f`, Go reference `8fb72a1`. The last pass was at `fd322772`: fail, finding 1 still open. Reviewed now: `git diff fd322772 704455ce`. That covers `2545f042` (a column refused in read order), `499b5c3b` (tests for the adversary's round-2 variants), `704455ce` (`TIDY.md` items 8, 13 and 14, and two `MAPPING.md` rows) and the reports in `reviews/`.

Gate: `scripts/check full` at `704455ce`, run in a scratch worktree with its own `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`. These settings change only how it builds; no check was changed. Exit 0, "full gate passed". Deep was not run, as instructed.

The verdict is `fail` for the new finding 8 only, a wording fault in two `MAPPING.md` rows. Finding 1 is resolved.

## Earlier findings

### 1. The refactor changed `gotoes-sqlite`'s `Storage` text for a column of the wrong type: resolved

`connection.rs:36-55` now turns non-UTF-8 text, a real or a blob into `Unreadable` and refuses nothing (`common/database.rs:40-49`). The row keeps it as `Err(Unreadable)` in its cell. Only `Columns::next_value` (`database.rs:114-127`) refuses it, when the reader gets to that column. A column the reader never reaches is not refused. I checked each case against rusqlite 0.44's `Row::get` (`src/row.rs:285-302`; `FromSql for String` through `ValueRef::as_str`, `types/value_ref.rs:85-90`, which gives `FromSqlError::Utf8Error` for non-UTF-8 text and `InvalidType` for any other type):

- non-UTF-8 text read as text (`text`, `optional_text`): rusqlite's `Utf8Error(index, _)` text. `next_value(true)` takes `unreadable.utf8`, which `connection.rs` built from that same `rusqlite::Error::Utf8Error(index, error)`;
- non-UTF-8 text read as an integer: `InvalidColumnType … Text` (`FromSql for i64` gives `InvalidType`). `next_value(false)` gives `wrong("Text")`;
- a real or a blob read as either type: `InvalidColumnType` with `Real` or `Blob`, as `wrong(kind)` gives;
- `Null`, `Integer` and `Text` of the wrong type: unchanged, `wrong(kind_of(..))`.

The pre-refactor reads (`2891e773:sql/row.rs:100-119`, `sql.rs:145-146, 184, 211`) used only `i64`, `Option<i64>`, `String`, `Option<String>` and `bool`. `bool` is read through `i64`, so no other `FromSqlError` arm could have been reached. My two probe cases are now in `given_a_column_of_the_wrong_type_then_its_read_names_the_column` (`common/sql/row_tests.rs:205-240`). Their expected texts are the ones I got at `2891e773` in the last pass. The two added single-column cases (a blob `actor`, non-UTF-8 `owner`) give rusqlite's texts for `Option<String>` and `String`, as above. `TIDY.md` item 13 now says what the code does.

The Durable Object binding still refuses a float, a boolean or a blob for the whole row (`binding.rs:121-131`). It wraps each value it reads in `Ok`. That crate is new, so no earlier behaviour changes, and `read`'s doc says it refuses them. Not a finding.

### 2. The version was checked after the column checks and indexes: still resolved

`common/open.rs` is unchanged since `fd322772`. The added test `given_no_counter_and_a_missing_column_when_opened_then_the_column_is_refused` (`open/tests/version_tests.rs`) pins the column check ahead of the counter, the order `TIDY.md` item 12 records.

### 3. `run_alarm`'s docs on a failure after the erasure committed: still resolved

`store.rs`, the `run_alarm` row and `skills/gotoes/SKILL.md` are unchanged since `fd322772`.

### 4. Area O's note on `impl Database for` the storage type: still resolved

Unchanged. `binding.rs` changed only inside `Sql::rows`.

### 5. The mutants exclusion covered `failed`: still resolved

`.cargo/mutants.toml`, `FACTORY.md` and `alarm/storage.rs` are unchanged since `fd322772`.

### 6. `Lifecycle::live_only` was a `const fn`: still resolved

Unchanged.

### 7. The `getAlarm` premise was not listed for Miniflare: still resolved

`TIDY.md` item 11 is unchanged.

## New finding

### 8. Two `MAPPING.md` rows disagree on a sleep of zero

`704455ce` changed the `WorkersClock` row (`MAPPING.md:437`). For a duration above zero, `sleep`'s future panics natively when first polled. The row adds: "a sleep of zero is ready at once, as `WorkersSleep`'s row gives". The code does that (`clock.rs:96-114`: `remaining` is 0, so the first poll returns `Ready` and makes no `Delay`). But `WorkersSleep`'s row (`MAPPING.md:438`) does not say so. It says only "ready once its duration has passed", and its `Send` note still says "natively it panics before it holds anything". Natively a sleep of zero does not panic. So one row cites the other for a statement that row does not make, and the second row's note is wrong for a duration of zero. The `Send` reasoning itself holds: natively a sleep of zero holds no JavaScript value either. Fix: in `WorkersSleep`'s row, say that a sleep of zero is ready when first polled without a `setTimeout`. Change the note to say that natively the future never holds a `Delay`, because it panics before making one, or, for zero, makes none.

## Checked, not a finding

- `common/database/tests.rs` is compiled into both crates through `#[cfg(test)] mod tests;` in the shared `database.rs`. It adds no library behaviour, and it names its source (the adversary's N2 and N3) and says the text is rusqlite's, not Go's.
- `Unreadable` is `pub(crate)` and is not in `public-surface.txt`. In the Durable Object crate nothing outside the tests builds it. The gate's lints pass on both targets, wasm included.
- `TIDY.md` item 8 records that the cold review passed `earliest_expiry` at `fd32277`. That is true: the last pass said so, and `batch.rs:128-139` has not changed since. Item 14 records the adversary's capped round 2 and the tests added after it, and says that no review has run on those tests. That is accurate.
- As before: for a stale read, `State::read` takes a newer read's resolved base, where the row says "as if the base were none" (`alarm/state.rs`). The result is no later than the row's rule gives, so it is safe.
