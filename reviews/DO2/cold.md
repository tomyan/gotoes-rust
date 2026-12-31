Commit: fd3227721bd9076de6ed2ca112bd2232210611d5
Verdict: fail

Confirm pass of the cold review of slice DO2 (the Durable Object store preview, decision 113). Base `6a3a6c7f`, Go reference `8fb72a1`. The earlier review was at `c4f3069f`: fail, seven findings. Reviewed now: `git diff c4f3069f fd322772`. That covers the fixes (`3a06e944`), the factory change (`c623fb1e`), the records (`fd322772`) and the added tests (`e319461b`).

Gate: `scripts/check full` at `fd322772`, run in a scratch worktree with its own `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`. These settings change only how it builds; no check was changed. Exit 0, "full gate passed". Deep was not run, as instructed.

## Earlier findings

### 1. The refactor changes `gotoes-sqlite`'s `Storage` text for a column of the wrong type: partly fixed, still open

Fixed: the shared `Row` now carries the statement's column names (`common/database.rs:28-42`, `connection.rs:66-75`, `binding.rs:53-63`). `Columns::wrong` gives rusqlite's text with the name (`database.rs:106-121`). A real or a blob is named too (`connection.rs:41-45`). The new test `given_a_column_of_the_wrong_type_then_its_read_names_the_column` (`common/sql/row_tests.rs:207-232`) pins the three single-column cases. The UTF-8 part of my earlier finding was wrong. rusqlite's `Row::get` also maps a non-UTF-8 text to `Error::Utf8Error(idx, _)` (rusqlite 0.44 `src/row.rs:295`), so a text column holding non-UTF-8 bytes gives the same text as before.

Still open. Before the refactor each column was read with `Row::get` in the order the code reads it, with the type it wants (`2891e773:crates/gotoes-sqlite/src/sql/row.rs:102-118`). Now `connection.rs:66-73` first converts every column of the row through `column`. That refuses non-UTF-8 text, a real or a blob in any column whatever type is wanted. Only after that are the types checked in order. Two kinds of row give a different `Storage` text from before:

- non-UTF-8 text in an integer column. It is refused as `Utf8Error`, where `Row::get::<i64>` gave `InvalidColumnType`;
- a row with a wrong-typed column followed by a later blob, real or non-UTF-8 text. The later column is reported, where the first was before.

How I know: I added a probe test with `read_after` at `fd322772` and at the pre-refactor merge `2891e773`, in the scratch worktree:

| change | `2891e773` | `fd322772` |
|---|---|---|
| `UPDATE events SET erasure = CAST(X'FF' AS TEXT)` | `Invalid column type Text at index: 10, name: erasure` | `invalid utf-8 sequence of 1 bytes from index 0 at index 10` |
| `UPDATE events SET erasure = 'yes', actor = X'00'` | `Invalid column type Text at index: 10, name: erasure` | `Invalid column type Blob at index: 14, name: actor` |

These rows are possible only in a database that something other than the store has altered, and only the error's text differs. But `be95f3d2` says no behaviour changes, and `TIDY.md` "2026-12-31, slice DO2" item 13 says "the error is rusqlite's text again". Neither statement holds for these rows. There are two ways to fix it:

- (a) make `column` refuse nothing, and leave each refusal to `Columns` in read order with rusqlite's texts. For example, keep the column's SQLite type, or the raw bytes, until it is read.
- (b) record in item 13, and in Area Q's `OpenError`/`Error` rows where they describe `detail`, that a row the store did not write is refused at its first column of a type the store never writes (a real, a blob or non-UTF-8 text), whatever column is read first.

### 2. The version was checked after the column checks and indexes: resolved

`common/open.rs:34-52`: `create_tables`, then the version is read or written, then `check_tables` (the column reads and the indexes, now separate in `common/sql/schema.rs:135-153`), then the counter. A refusal rolls the transaction back (`open.rs:13-26`), so a later database is not changed, not even by a table `create_tables` added. The order is recorded for the founder in `TIDY.md` item 12. The new test `given_a_later_version_whose_tables_lack_a_column_when_opened_then_its_version_is_refused` (`open/tests/version_tests.rs:115-133`) covers it. The Durable Object store runs the same `prepare`.

### 3. `run_alarm`'s docs on a failure after the erasure committed: resolved

The docs at `store.rs:90-96`, the `run_alarm` row (Area O) and `skills/gotoes/SKILL.md` now say that the read of the next expiry can fail after the erasure has committed, with the events erased, and that the retry alarm is set either way. This matches `store.rs` (`erase_expired_at(..).and_then(..)`).

### 4. Area O's note on `impl Database for` the storage type: resolved

The note now says the impl is not in `public-surface.txt`, because `scripts/public-surface` leaves out an impl for a crate-private type and `Sql` is one. That is what the script and the file do.

### 5. The mutants exclusion covered `failed`: resolved

`.cargo/mutants.toml` now excludes only `<impl AlarmStorage for ObjectStorage>::` and `scheduled -> ` in `alarm/storage.rs`. `failed` is tested natively (`alarm/storage_tests.rs`, `worker::Error::RustError`, whose `Display` writes the text unchanged). `FACTORY.md` ("Mutation gate", (b)) and the module doc (`alarm/storage.rs:1-4`) say so, and the counts are updated with their earlier values. The change is a `factory:` commit, as `FACTORY.md` requires for `.cargo/`.

### 6. `Lifecycle::live_only` was a `const fn`: resolved

`gotoes-localstore/src/lifecycle.rs:80` is `pub fn live_only() -> Self`, as its row says, and `public-surface.txt` matches. The gate's lints pass without it.

### 7. The `getAlarm` premise was not listed for Miniflare: resolved

`TIDY.md` item 11 records it for the Miniflare slice with items 3, 4 and 10. It states the consequence (no next alarm, and the erasure stops) and that nothing here has run on workerd.

## New findings

None beyond the remainder of finding 1. Checked:

- `binding.rs:53` reads `cursor.column_names()` (worker 0.10.0 `src/sql.rs:352-358`; the `columnNames` getter, `worker-sys` `sql_storage.rs:54-55`). That getter does not catch, while the binding note in Area O lists the cursor methods that do not catch as unused. I read workerd's current `src/workerd/api/sql.c++` (`SqlStorage::exec`, `getColumnNames`). The names are computed when the statement runs and sent with the first batch, for a query with no rows too, so reading them does not throw. Item 13 records that this read has not run on workerd. Not a finding.
- The added tests (`e319461b`): they are in `*_tests.rs` or `tests.rs` files, they add no library behaviour, and `append/order_tests.rs` is declared under `#[cfg(test)]`.
- `select_tests.rs` and `row_tests.rs` now build their tables with `common::prepare`, which `create_tables` alone can no longer do. The plans and reads they check are unchanged.

## `EventBatch::earliest_expiry` (Area A, decision 112)

The item passes this review. Its row and its code (`crates/gotoes/src/batch.rs:128-139`, not changed since `c4f3069f`) agree. The earliest `expires_at` among the events' erasures, passing over an erasure with no time, `None` when no event has one. Its shape is idiomatic: `&self`, `Option<OffsetDateTime>`, `#[must_use]`. It settles no behaviour Go leaves open: it reads the batch and decides nothing. The remaining finding 1 does not touch it. The slice's verdict stays `fail`, for finding 1 only.

## Noted, not a finding

- As before: for a stale read, `State::read` takes a newer read's resolved base, where the row says "as if the base were none" (`alarm/state.rs`). The result is no later than the row's rule gives, so it is safe.
