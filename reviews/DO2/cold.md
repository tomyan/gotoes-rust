Commit: c4f3069feb74bffdeb67eb01e434d0348740a783
Verdict: fail

Cold review of slice DO2 (the Durable Object store preview, decision 113), base `6a3a6c7f`, Go reference `8fb72a1` (memorystore through the SQLite store's shared code).

Gate: `scripts/check full` at `c4f3069f` in a scratch worktree, exit 0. The first run failed at "tests" with `No space left on device` (the disk was 97% full, with other reviewers running). It was run again with the scratch `target/debug` removed and `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0` to save disk. Those settings change the build only; no check was changed. Every stage passed.

What was checked and found to hold: every public item against its Area O row and `public-surface.txt` / `public-items.txt`; `EventBatch::earliest_expiry` against its Area A row (matches; its idiom holds); the alarm state machine (`alarm/state.rs`, `alarm.rs`) against the `run_alarm` row's "How it decides" rules (base not read / reading / read, the read counter, the time last set recorded only on success with no later read, cleared on each read, a failed or dropped call marking the base not read, `rearm` forgetting the times asked for and issuing the read in one step with no `await`); `alarm_at` and `retry_at` rounding against `EventMetadata::is_erasable` (strictly after `expires + MARGIN`); the size check (nine text columns plus 8 × 8 integer columns, matching the table's columns), its order before the `SEQ_LIMIT` check, and `SEQ_LIMIT` through `Settings::last_seq` and `within`; the seed check (`> SEQ_LIMIT` refused before the transaction, `SEQ_LIMIT` taken); the binding (integers above ±`SEQ_LIMIT` bound as text, reads limited to safe integers, text and NULL); `transaction_sync` rollback on `Err`; the error texts and kinds against `gotoes_sqlite::Error`. The shared files under `crates/gotoes-sqlite/src/common/` hold no `pub` item.

## Findings

### 1. The refactor changes `gotoes-sqlite`'s `Storage` text for a column of the wrong type (behaviour; commit be95f3d2)

`be95f3d2` says "No public item and no behaviour changes", and Area Q's `OpenError` row says `detail` is "the text of SQLite or of the driver over it (… or a value of the wrong type in the counter)". Before the refactor the rows were read with rusqlite's `row.get`, whose error text is `Invalid column type {t} at index: {i}, name: {name}` (rusqlite 0.44 `src/error.rs:318`). After it:

- a column of a type the store writes, but the wrong one, gives the store's own text, `Invalid column type Text at index: 10, not an integer` (`crates/gotoes-sqlite/src/common/database.rs:88-102`);
- a real or a blob gives rusqlite's error with an empty name, `Invalid column type Real at index: 10, name: ` (`crates/gotoes-sqlite/src/connection.rs:37-41`, `String::new()`);
- text that is not UTF-8 gives `rusqlite::Error::Utf8Error`'s text (`connection.rs:35`), where it used to give rusqlite's `FromSqlConversionFailure` text.

How I know: I ran a probe test with `read_after` in `row_tests.rs` in the scratch worktree, at the merge `2891e773` and at `c4f3069f`. For `UPDATE events SET erasure = 'yes'` it gives `"Invalid column type Text at index: 10, name: erasure"` before and `"Invalid column type Text at index: 10, not an integer"` after. For `erasure = 1.5` it gives `"… Real at index: 10, name: erasure"` before and `"… Real at index: 10, name: "` after. The existing test checks only the substring `Invalid column type` (`common/sql/row_tests.rs:189`), so it passes either way. The same applies to the counter row at open (`common/sql/schema.rs:166-171`). There are two fixes: keep the column name (for example, carry the column names from `Statement::column_names` into the error), or record the change in the commit and in Area Q's rows. Until then, both the commit's statement and the row's are false.

### 2. The version is checked after the column checks and indexes, so a later schema is refused with a column error, not the version text (behaviour the slice settles itself)

`common/open.rs:31-46` runs `sql::create_tables` first. That runs the `EVENT_COLUMNS` and `COUNTER` reads and the `CREATE INDEX` statements (`common/sql/schema.rs:142-152`). Only then does it read the version. Consider a database at a later version whose tables lack or rename a column this store reads, or on which one of this store's indexes cannot be created. It is refused with SQLite's `no such column: …` text, not `the database's schema is version {n}; this store reads version 1`. But Area O's note "Schema version" and Area Q's `seeded_after` row both give that text for "a version above 1". The rows do not say which check comes first, and the order matters exactly in the case the version table exists for: a later store's data opened by this one. Both crates run this code. The fix is to create the version table and read the version before the other tables' column checks and indexes. Otherwise the founder must settle the order, and the rows must say it.

### 3. `run_alarm`'s docs say a failed erasure is rolled back, but a failure after the erasure committed takes the same path (statement)

`crates/gotoes-durableobject/src/store.rs:93` is `erase_expired_at(..).and_then(|_| earliest_expiry(..))`. The erasure's transaction commits first. When the read of the earliest expiry then fails (`store.rs:113-127`, a failed query or `the earliest expiry is not a time`), the code takes the "erasure failed" branch. It sets the retry alarm and returns the error. The events are erased, not rolled back. The doc at `store.rs:79-82` ("when the erasure fails (it is rolled back, and the alarm is set one INTERVAL from now …)") and the `run_alarm` row ("when the erasure fails (rolled back, nothing erased)") do not describe this case. The behaviour itself is reasonable: the retry runs again. The doc and the row should say that the read of the next time can fail after the erasure has committed.

### 4. Area O's note says `impl Database for` the storage type is recorded in `public-surface.txt`; it is not (statement)

The note in `MAPPING.md`, Area O, "How the SQL is shared", says: "this crate's `impl Database for` its storage type is recorded in its `public-surface.txt`, since the script does not see that the trait is crate-private there (a recorded line, not a public item)". `crates/gotoes-durableobject/public-surface.txt` has no such line. `scripts/public-surface` (lines 10-11, 26-27, 84-) leaves out an impl whose type is crate-private, and `Sql` is (`binding.rs:30`). The gate's result is fine; the note is false and should be corrected.

### 5. The mutants exclusion covers `failed` in `alarm/storage.rs`, which runs natively (statement in `FACTORY.md`; exclusion wider than stated)

`.cargo/mutants.toml` excludes the whole of `gotoes-durableobject/src/alarm/storage.rs:`. `FACTORY.md` ("Mutation gate", (b)) says the excluded functions "natively … panic in `wasm-bindgen` or need a `worker::Storage`". `failed` (`alarm/storage.rs:41-45`) does neither: it formats a `worker::Error`, whose `Display` for `RustError`/`JsError` is `f.write_str(s)` (worker 0.10.0 `src/error.rs:231-232`). It can be unit-tested natively. `scheduled` (`Date::new`) and the two trait methods really cannot run natively. Either narrow the pattern to those, or move `failed` out and test it. The other patterns cover only code that needs a `worker::Storage` or calls into JavaScript; I read each one.

### 6. `Lifecycle::live_only` is a `const fn`; the row does not say so (public API differs from the row)

`crates/gotoes-localstore/src/lifecycle.rs:80` is `pub const fn live_only() -> Self`, and `public-surface.txt` records it. Area L's row (`MAPPING.md`, Area O table) gives `gotoes_localstore::Lifecycle::live_only() -> Lifecycle` (`#[must_use]`). `const` is a public commitment: removing it later breaks callers in `const` contexts. Either the row should say `const` or the code should drop it.

### 7. The alarm's guarantee depends on `getAlarm` not returning the alarm that is firing; this is stated as fact and not listed for Miniflare (statement / unrecorded premise)

`alarm/state.rs:93-99` (`rearm`: "the alarm is read again, as the one that fired is gone") and the `run_alarm` row rely on `get_alarm`, called inside the `alarm()` handler, returning no alarm (or a later one set since) rather than the firing alarm's own time. Suppose workerd returned the firing time `x`. `decide` would then compute `at = min(next, x) = x` and `known = x`, and make no call. The runtime then deletes the fired alarm when the handler returns, so no next alarm would be set and erasure would stop for the object. My understanding is that workerd's deferred delete makes `getAlarm` report no alarm during the handler, so the premise is probably true. But this slice ran nothing on workerd, and `TIDY.md` "2026-12-31, slice DO2" lists what only Miniflare can confirm (items 3, 4 and 10) without this. Record it there, so that the Miniflare slice tests it.

## Not findings, noted

- The verdict on the `EventBatch::earliest_expiry` row (Area A, decision 112): the row and the code agree, and its shape is idiomatic (`&self`, `Option<OffsetDateTime>`, `#[must_use]`). This review raises nothing against it. Because the verdict is `fail`, though, this review does not pass it.
- `State::read` for a stale read takes a newer read's resolved base where the row says "as if the base were none" (`state.rs:105-111`). Calls are carried out in the order made, so this arises only if a resolved read's continuation is polled after a later read's. The result is then no later than the row's rule would give, so it is safe; I record it only because the wording differs.
