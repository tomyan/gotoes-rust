Commit: bc6b2cfb97250b8014abb6ea8fc063f72349a46f
Verdict: pass

Confirm pass of the cold review of slice I5a at `bc6b2cf` (base `74053de`). `git diff 5314fc1 bc6b2cf` changes only documents: `MAPPING.md`, `TIDY.md` and `reviews/I5a/*`, and no file under `crates/`. `scripts/check full` exit code: 0 ("full gate passed").

## The finding of the pass at `5314fc1`

1. **The crate's `Error` row and the shared error trait. Resolved, by the second of the two ways the report gave.**
   - The row (`MAPPING.md:366`) now says:
     - the shared trait of decision 4 is `gotoes::StoreError` (slice I1);
     - `Error`, `TableNameError` and `ApplySchemaError` do not implement it yet, because slice I5a was built before I1 merged and its merge changed no code;
     - slice I5b implements it for the three, with `StoreErrorKind::Other`, as `gotoes-authorise` does.
   - Each part is true at this commit:
     - `StoreError` is in `crates/gotoes/src/error.rs`.
     - Nothing in `crates/gotoes-postgres` implements it.
     - `gotoes-authorise`'s errors use kind `Other` (`MAPPING.md:137,140`).
     - The slice's code has not changed since `eee506c`.
   - `TIDY.md`, "2026-12-03, slice I5a", item 3 records it for the lead. It says the rows change first, under decision 24, before I5b builds the impls.
   - Leaving the impls to I5b is consistent with `CLAUDE.md`: a new public impl is outside the approved rows, and the rows need review before anything is built.

## Earlier conclusions

- The merge at `5314fc1` lost nothing of the slice (the pass at `5314fc1`, below). `bc6b2cf` changes no code.
- Finding 1 of the first review (`ReaderError` is not an error) stays open with the founder, as `TIDY.md`, "2026-12-03, slice I5a", item 2. It does not fail the slice.
- Finding 2 of the first review is still resolved.
- Go's one `errors.Join` is still made only by `ReaderErrorCause::joined`.

No finding remains that changes behaviour, the public API or the truth of a statement in this slice.

## Notes (not findings)

- `database_tests/table_name_tests.rs:21` is a plain test that needs no database, but it still sits under `database_tests`.
- `append/error.rs:120` binds `table_name: table`, a leftover of the rename.

---

The earlier passes follow unchanged, for the record.

Commit (confirm pass after the I4 merge): 5314fc19a16de88665df1fbb40ae04ea930a4ac5
Verdict (confirm pass after the I4 merge): fail

Confirm pass of the cold review of slice I5a after its merge with `main` at `74053de` (slice I4). I reviewed it against base `74053de` and compared it with `90e1e75`, my last pass. `scripts/check full` exit code: 0 ("full gate passed").

## The merge lost nothing of the slice

- **Merge base and slice side.** The merge base of `90e1e75` and `74053de` is `f3bf678`. On the slice side, the commits after `90e1e75` (`c204a25`, `f10a5cd`) change only `reviews/I5a/*`.
- **Code and test files.** Every file `main` changed between `f3bf678` and `74053de`, other than `MAPPING.md` and `TIDY.md`, is the same at `5314fc1` as at `74053de`. Apart from `main`'s changes, nothing differs between `f10a5cd` and `5314fc1`.
- **`MAPPING.md` and `TIDY.md`** at `5314fc1` are byte for byte the clean three-way merge (`git merge-file`, base `f3bf678`, slice `f10a5cd`, main `74053de`), with no conflict.
- **Slice I4 and the slice's rows.** I4's own rows and its `TIDY.md` entry (item 4 of "2026-12-03, idiom review b4b35f6") concern `gotoes-authorise` and change no row of the slice.

## Finding

1. **The crate's `Error` row says something that is no longer true, and the crate's errors do not implement the shared error trait that `main` now has (items 3, 4 and 7).**
   - **The row is stale.** The slice's row for `gotoes_postgres::Error` (`MAPPING.md:366`) says: "The shared trait of decision 4, with an `is_*` method for each Go sentinel and `kind()`, is to be added to `gotoes` by slice I1; implementing it for this enum is for the slice after that which touches this crate."
     - Slice I1 has added it: `gotoes::StoreError` with `kind()` (`MAPPING.md:78-79`, `crates/gotoes/src/error.rs`). It has been on this branch since the merge at `9921f3a`.
     - So the first half of the sentence is out of date. Read literally, the second half now names this slice, which touches the crate after I1.
   - **The errors do not implement it.** `gotoes_postgres::Error`, `TableNameError` and `ApplySchemaError` do not implement `StoreError` (`grep StoreError crates/gotoes-postgres` finds nothing).
   - **Every other crate's errors on `main` do.** `gotoes::Error` and its per-operation errors implement it (`MAPPING.md:69-70,80,120`). So do `gotoes_authorise::Error` and `ReadFilterError`, with kind `Other` (`MAPPING.md:137,140`). Slice I4 was built before I1 merged and added the trait when it merged `main` (`TIDY.md` item 4 of "2026-12-03, idiom review b4b35f6"). That is the same position this slice is in now.
   - **The fix is one of two.**
     - Implement `StoreError` for the three types, with kind `Other`: no Go sentinel is returned by them, as the row itself says. That needs the rows changed and reviewed first (decision 24).
     - Or rewrite the sentence to name the slice that will implement it (for example I5b) and say why it is not done here.
   - **I missed this at `90e1e75`,** where `StoreError` was already on the branch. My earlier statement that slice I1's changes sat consistently with the slice's rows was wrong on this point.

## Earlier conclusions

- Finding 1 of the first review (`ReaderError` is not an error) stays open with the founder, as `TIDY.md`, "2026-12-03, slice I5a", item 2. It does not fail the slice.
- Finding 2 of the first review is still resolved.
- Go's one `errors.Join` is still made only by `ReaderErrorCause::joined`.
- The slice's code is unchanged since `eee506c`.

## Notes (not findings)

- `database_tests/table_name_tests.rs:21` is a plain test that needs no database, but it still sits under `database_tests`.
- `append/error.rs:120` binds `table_name: table`, a leftover of the rename.

---

The earlier passes follow unchanged, for the record.

Commit (confirm pass after the I1 merge): 90e1e754e3670bf951ac8b1cc286fc2febaba201
Verdict (confirm pass after the I1 merge): pass

Confirm pass of the cold review of slice I5a after its merge with `main`. `9921f3a` merges `origin/main` at `f3bf678` (slice I1), and `90e1e75` removes `handover/I5a.md`. I reviewed it against base `f3bf678`. `scripts/check full` exit code: 0 ("full gate passed").

## The merge lost nothing of the slice

- **One merge base.** `git merge-base 531cb9e f3bf678` is `6fbc6a0`, the slice's base.
- **Code and test files.** The two sides changed no file in common except `MAPPING.md` and `TIDY.md`.
  - Every file only the slice changed is the same at `90e1e75` as at the slice's tip `531cb9e`, except `handover/I5a.md`, which `90e1e75` removes.
  - Every file only `main` changed is the same at `90e1e75` as at `f3bf678`. That includes I1's changes to `gotoes-postgres`: the `buffer/` modules and their tests, and `internal_row/tests.rs`.
  - No other file differs.
- **`MAPPING.md`** at `90e1e75` is byte for byte the clean three-way merge (`git merge-file`, base `6fbc6a0`, slice `531cb9e`, main `f3bf678`), with no conflict.
- **`TIDY.md`** is that merge with its one conflict settled by keeping both sides. Main's "2026-12-03, slice I1" section comes first, then the slice's "2026-12-03, slice I5a" section with items 1 and 2 word for word.
- **Since `eee506c`, the commit of my last confirm pass,** the slice changed only documents (`reviews/I5a/*`, `handover/I5a.md`). `reader_error.rs`, `table_name.rs`, `error.rs` and `apply_schema.rs` are unchanged.

## Slice I1's changes sit consistently with the slice

- **I1 changes no row the slice added or changed.**
  - I1's `gotoes-postgres` rows are the new row "Go's buffer driven with sequences of 0 and below". It says positions, floors and watermarks stay `i64` "until slice I5", which agrees with the slice leaving `Seq` to I5b.
  - The slice's `BufferStats` and `ReaderError` rows say the `Seq` work is slice I5b's "after `gotoes::Seq` exists (slice I1)". `Seq` now exists, so those rows are still true, and I1's work is the prerequisite they name.
- **The buffer code I1 changed** (it reads `metadata.seq.get()`) does not touch anything the slice changed. The slice changed only `BufferStats`'s attributes (`#[non_exhaustive]`), and the merged crate builds and passes the full gate.
- **I1's `TIDY.md` item 7** says the append path of `gotoes-postgres` "another slice is changing now". That agrees with this slice.
- **No stale references in the slice's areas of `MAPPING.md`.** It has no reference left to `table_name::notification_channel`, a public `validate_table_name`, or `go_text`. The one `go_text/tests.rs:11` in `TIDY.md:129` was there at the base, in an older dated section.

## Earlier conclusions

They still hold, because the slice's code and rows are unchanged since `eee506c`:
- Finding 1 (`ReaderError` is not an error) stays open with the founder as `TIDY.md`, "2026-12-03, slice I5a", item 2. The `ReaderError` row names it, and the row is still `proposed`. As at `eee506c`, it does not fail the slice. The name must not be taken as approved until the founder answers.
- Finding 2 (untrue sentence in the `ReaderError` row) is still resolved.
- Go's one `errors.Join` is still made only by `ReaderErrorCause::joined`.

No finding remains that changes behaviour, the public API or the truth of a statement in this slice. The `Seq` work in `gotoes-postgres` is slice I5b's; I did not look for it.

## Notes (not findings)

- `database_tests/table_name_tests.rs:21` is a plain test that needs no database, but it still sits under `database_tests`.
- `append/error.rs:120` binds `table_name: table`, a leftover of the rename.

---

The earlier passes follow unchanged, for the record.

Commit (confirm pass): eee506c410452adeb9eee1c03ac45c045858d214
Verdict (confirm pass): pass

Confirm pass of the cold review of slice I5a, at `eee506c` (base `6fbc6a0`). I read `git diff 6759043 eee506c`, checked both earlier findings against it, and read the test changes made for the fidelity review. `scripts/check full` exit code: 0 ("full gate passed").

## Earlier findings (review at `67590438ed5bab08a4128918b481d655b387cd75`)

1. **`ReaderError` is named as an error but is not one. Recorded for the founder; it no longer fails the slice.** The code is unchanged: `reader_error.rs:64-66` still has no `Display` and no `std::error::Error`. The point is now `TIDY.md`, "2026-12-03, slice I5a", item 2. That item states the problem and both choices: rename the type, or implement `Display` and `Error` with a text Go does not have. The `ReaderError` row (`MAPPING.md:283`) now says the type has neither trait and names that item.
   - Why it no longer fails: the slice cannot settle it. Each fix changes the public API outside the approved rows, and the second one also means choosing a text Go does not have. `CLAUDE.md` says to stop and report in that case, not to decide it in Rust, and the slice has now done that.
   - The row is still `proposed`, so the name cannot be approved without the founder answering.
   - This matches how the slice handles item 1 (`since` and `at`), which the rows review accepted on the same footing.
   - So the finding no longer changes behaviour, public API or the truth of a statement in this slice. It stays open with the founder, and the type's name must not be taken as approved until item 2 is answered.
2. **Untrue statement in the `ReaderError` row. Resolved.** `MAPPING.md:283` now says "it is the `TableName` the application made and gave the store (decision 21)". That agrees with `PLAN.md:207` and `TIDY.md:171,210`.

## Changes since the first review

- **`append_statement_sql/tests.rs:37-66`.** The two cases with refused table names are now built for `quote_events_in_place`. `with_table_in_place` puts that name into Go's text at the two places Go writes the table name (`JOIN <t> e ON`, `INSERT INTO <t> (seq,`) and asserts exactly one match at each. Their sequence names are compared again, and `checked.len() == 58` asserts that every case is compared.
- **`schema_check/golden_tests.rs:113-160, 246-262`.** The 1,792 cases of the six refused names are checked for `quotes_in_place`. The name is replaced in four places:
  - the index names (`idx_<t>_`);
  - the primary key (`<t>_pkey`);
  - the unique constraint (`<t>_unique_event`);
  - Go's text (`table <t> `).

  Rust's result comes from the catalogue after the replacement, and Go's text has had the same replacement. A replacement that missed or overreached would make the two disagree, so a passing test cannot hide a difference behind it. All 4,910 cases are now compared.
- **The checkpoint row's new sentence (68 cases read from `quote_events`)** agrees with `checkpoint/tests.rs:138-208`, which was already at `6759043`.
- **`reader_failure/tests.rs:264-266`** adds a check that `record` keeps the same error value (`ptr::addr_eq`). This is a stronger test, not a behaviour change.
- **The `MAPPING.md` rows for the append builder, `checkSchema`'s errors, `noWaitFillMessage` and `watermark_of_checkpoint`** now describe these substitutions. Each matches its test.

No finding remains that changes behaviour, the public API or the truth of a statement in this slice.

## Notes (not findings)

- `database_tests/table_name_tests.rs:21` is a plain test that needs no database, but it still sits under `database_tests`.
- `append/error.rs:120` binds `table_name: table`, a leftover of the rename.

---

The first review follows unchanged, for the record.

Commit (first review): 67590438ed5bab08a4128918b481d655b387cd75
Verdict (first review): fail

Cold review of the built slice I5a (`gotoes-postgres`), base `6fbc6a0`, Go reference `/home/user/gotoes` at `d9c89c7`. I read `CLAUDE.md`, the rows of `MAPPING.md` the slice changed (`git diff 6fbc6a0 6759043 -- MAPPING.md`), the `TIDY.md` and `PLAN.md` changes, `reviews/I5a/rows.md`, idiom findings E-1 to E-4, E-6, W-1, W-2 and W-4, and the whole diff of the crate. I compared it with Go's `table_name.go`, `apply_schema.go`, `retired_columns.go`, `notification_channel.go`, `reader_error.go`, `reader_error_class.go`, `shared_reader_failure.go`, `shared_reader_erasure.go`, `erase_expired.go`, `health_evaluate.go`, `sequence_taken.go` and `watermark_checkpoint.go`. As instructed, I did not look for E-5 or the `Seq` parts of E-3.

`scripts/check full` exit code: 0 ("full gate passed").

## Findings

1. **`ReaderError` is named as an error but is not one (item 4: Go's name, standard traits missing).** `crates/gotoes-postgres/src/reader_error.rs:64-66` derives only `Debug, Clone` and implements neither `Display` nor `std::error::Error`. The `MAPPING.md:283` row says the same, and the `Error` row (`MAPPING.md:139`) says why it is not a variant: "it is a report passed to the reader error callback, not an error a function returns". `ReaderError` is Go's name, and Go's type has no `Error()` method either. In Rust a public type called `...Error` is expected to be a `std::error::Error` (with `Display`, and here `source()` returning `cause`). A caller who reads the name will try `?`, `Box<dyn Error>` or `{}` on it, and none of these compile. This slice changed the item: new fields, `#[non_exhaustive]`, `PartialEq` dropped. The name and the missing traits are not addressed by the row or by the idiom review. E-3 sketched the struct under Go's name but was about its fields. There are two fixes. One is to rename the type after what it is (a report of a failed attempt, for example `ReaderFailure`), which also affects `reader_error_log`'s wording and the coming callback or channel rows. The other is to implement `Display` and `Error`. That needs a `Display` text Go does not have, so the port must not choose it itself. Either way it changes the public API and needs the founder.

2. **A statement in the `ReaderError` row is untrue (item 7).** `MAPPING.md:283`: "`table` keeps Go's field name; it is a `TableName`, which the store made when it started." The store does not make the `TableName`, and starting is not when the name is fixed. Under decision 21 (`PLAN.md:207`) and the E2b rows (`TIDY.md:171`, `TIDY.md:210`), the application makes the `TableName` and passes it to `PostgresStore::new`. Go checks the name in the constructors (`table_name.go`, `validateTableName` "run by the constructors (through validateConfig)"), not in `Start`. Suggested text: "a `TableName`, which the application gave the store when it was made."

## Checked and found correct

- **Go's one `errors.Join` (the point the rows review asked about).** `ReaderErrorCause::joined` (`reader_error.rs:180-198`) is the only code that builds a cause with more than one value. Its only callers are tests (`reader_error/tests.rs:109`, `database_tests/reader_error_tests.rs:107,113`). `new` holds exactly one value. The text is `run_text + "\n" + measure_text`, as Go's `errors.Join` writes it (`shared_reader_erasure.go:78`). The SQLSTATE is the run's first, then the measurement's, which is the order `errors.As` walks a join.
  - Go has a second join, `watermark_checkpoint.go:176`, `fmt.Errorf("record watermark checkpoint %d: %w", ..., errors.Join(err, classifyErr))`. It is inside one `%w`, so in Go it is one `ReaderError.Err` value, which agrees with "one value for every step but one".
  - `classifyErr` is non-nil only when `err` is a `*pq.Error` with code 23505 (`sequence_taken.go:47-54`), so `errors.As` finds `err`'s code first. A Rust value holding that error with a single linear source chain therefore gives the same SQLSTATE. Slice E4 will have to say how that value exposes `classifyErr`. This is not a finding against this slice.
- **`TableName` and `TableNameError` against `validateTableName`.** The same order: empty, first refused byte, then longest derived name. The texts are word for word, the position is 1-based, `describeByte` is the same for ASCII and non-ASCII bytes, and the longest name is the first of equal length (`table_name.rs:175-251` against `table_name.go:25-108`). The public impls match the row: `TryFrom<&str>`, `TryFrom<String>`, `FromStr`, `as_str`, `AsRef<str>`, `Display` and the derives. No `#[non_exhaustive]` is needed, because the field is private.
- **`apply_schema` and `ApplySchemaError`.** The statements are in Go's order. Each context text is Go's (`apply_schema.go:30`, `retired_columns.go:26,33,42,45`), and `source` is the driver's error. There is one variant per statement, the enum is `#[non_exhaustive]`, and no name-refusal variant is left.
- **`Error`.** It is `#[non_exhaustive]` with the two variants of the row, `From` for each, and transparent `Display` and `source`, as the row says.
- **`Next`, `ErasureReport`, `ErasureOverdue`, `ReaderStep` and the `ReaderError` fields** match the rows. `Next` and `ErasureOverdue` are exhaustive, and their rows give the reason. `ErasureReport`, `ReaderStep` and `ReaderError` are `#[non_exhaustive]`, and so is `BufferStats`.
- **The default log record and level** (`reader_error_log.rs`) agree with `logReaderError`, `logErasureError`, `problemEscalated` and `erasureOverdueAlerting` (`reader_error.go`, `health_evaluate.go:147-162`):
  - a previous measurement that was absent, `NotDue` or `Unknown` is logged as zero, as Go logs `lastOverdue` (`erase_expired.go:83,93` return zero with the error);
  - the table tests cover 4 x 2 x 11 x 16 x 2 cases and 15 whole records.
- **`ReaderProblem::record` with `Retry::BackOff`.** It gives `readerRetryDelay(backOff)` after the increment, as `handleReadFailure` and `checkpointIfDue` do (`shared_reader_failure.go:57,86`).
- **The two `#[expect(dead_code)]` additions** (`reader_error.rs:146-152, 209-215`). Their reasons are true: only tests make a cause until the store exists.
- **Tests changed because a `TableName` cannot hold the names Go's generators set on a built store.** They assert the refusal: by name for the append and gap-marker cases, by count for the erasure, notify and schema-check cases. They compare every accepted case. None compares less for an accepted name than before.

## Notes (not findings)

- `database_tests/table_name_tests.rs:21`, `given_a_name_that_is_not_an_unquoted_identifier_then_no_table_name_is_made_for_apply_schema`, is now a plain `#[test]` that needs no database, but it still lives under `database_tests`.
- `append/error.rs:120` binds `table_name: table` in a pattern, a leftover of the rename.
