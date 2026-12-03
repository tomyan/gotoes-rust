# Handover: slice I5a (`gotoes-postgres`)

Branch `slice-I5a`, from `origin/main` at `6fbc6a0`. Go reference `gotoesdev/gotoes` at `d9c89c7`. Not merged; no pull request.

## Branch head

The commit that adds this note, whose parent is `25e6c1d`. The reviewed code is `eee506c`; every later commit changes only `reviews/I5a/` and this note.

## Commits

| Commit | Subject |
|---|---|
| `d147017` | refactor: move checkpoint_decode under system, beside the type it decodes (TIDY a0fbc58 entry 4) |
| `65ab5b5` | refactor: rename go_text to go_json_string, after what it holds (TIDY a0fbc58 entry 5) |
| `47a37a9` | docs: propose slice I5a's rows for gotoes-postgres |
| `6f6d9f8` | docs: record the first rows review of slice I5a (fail, 4 findings) |
| `bdd192e` | docs: answer the first rows review of slice I5a |
| `5003e4e` | docs: answer the confirm pass on slice I5a's rows (rows review passes at `5003e4e`) |
| `7dd169b` | slice(I5a): TableName checked once, taken by every SQL builder |
| `2da4555` | slice(I5a): ReaderError with Next, ErasureReport and an Arc'd cause |
| `6759043` | refactor: move notification_channel to notification, as Go has it (TIDY a0fbc58 entry 1) |
| `cd84085` | docs: record the first cold review of slice I5a |
| `dcf3821` | docs: record the first fidelity and adversary reviews of slice I5a |
| `eee506c` | slice(I5a): compare every reference case with a refused table name |
| `775c688` | docs: record the cold and fidelity confirm passes of slice I5a |
| `25e6c1d` | docs: record the adversary's second round on slice I5a |

## Gate results

- `scripts/check fast` passed on every commit (pre-commit hook); 891 tests in the workspace, about 9 s for the run.
- `scripts/check deep` passed at `6759043` (run by hand: 97 mutants, 67 caught, 30 unviable, none missed) and at `cd84085` (pre-push hook of the first push). The final push runs it again on the head.
- `scripts/review-check I5a` passed at `25e6c1d`. This note is outside `reviews/`, so with it on the branch the script reports a change since `eee506c`; drop or move this commit before `scripts/merge-slice` if that matters (the brief asked for the note at `handover/I5a.md`).
- Tools: `cargo-nextest`, `cargo-mutants` and `cargo-deny` were not installed; I installed them with `cargo install --locked`. Go and PostgreSQL 16 were present.

## Reviews

| Report | Verdict | Rounds |
|---|---|---|
| `reviews/I5a/rows.md` | pass at `5003e4e` | 3 (fail, fail, pass) |
| `reviews/I5a/cold.md` | pass at `eee506c` | 2 (fail, pass) |
| `reviews/I5a/fidelity.md` | pass at `eee506c` | 2 (fail, pass) |
| `reviews/I5a/adversary.md` | pass at `eee506c` | 2 (pass, pass) |

The adversary tried 31 wrong implementations plus two in round 2; all were refused. No survivors of any class. Two edits passed because they give the same result for every input: dropping `.rev()` in `longest_derived_identifier` (no tie in the current schema) and dropping the `tokio_postgres::Error` downcast in `first_sqlstate` (the `DbError` is found one step later).

## What the slice did

- E-1 (decision 21): public `TableName` (`TryFrom<&str>`, `TryFrom<String>`, `FromStr`, `Display` with padding, `AsRef<str>`, `as_str`) applying Go's `validateTableName` once; `TableNameError` public and `#[non_exhaustive]`; `apply_schema(&mut Client, &TableName)`; every crate-private SQL builder and catalogue read takes `&TableName`; fields and parameters naming the table are `table_name` (TIDY ef601ae entry 11), except `ReaderError::table`, which keeps Go's field name as E-3 has it.
- E-2 and W-4: `ApplySchemaError` with one variant per statement; the crate's `Error` enum over `TableNameError` and `ApplySchemaError`, transparent `Display` and `source`.
- E-3 less `watermark: Seq`: `cause` for `err`; `Next { RetryIn(Duration), Stopped }`; `ReaderStep::Erase(ErasureReport)` with `ErasureOverdue { NotDue, By, Unknown }` in place of Go's three erasure fields; `attempt: NonZeroU32`; `table: TableName`. `ReaderProblem::record` takes a crate-private `Retry { BackOff, Then(Next) }` and returns a whole value.
- E-4 (decision 23 (c)): `ReaderErrorCause` holds its error values in `Arc`s (one, or two for Go's `errors.Join` of a failed erasure run and its measurement), `source()` and `errors()` return them, `sqlstate()` is `Option<&SqlState>` found in Go's `errors.As` order; `PartialEq` gone, tests compare text and code.
- E-6: `ReaderStep::as_str` is `const`. W-2: `#[non_exhaustive]` on `ReaderError`, `ReaderStep`, `ErasureReport`, `BufferStats`, `TableNameError`, `ApplySchemaError`, `Error`; `Next` and `ErasureOverdue` exhaustive with the reason in their rows. W-1: examples on the crate root, `TableName`, `apply_schema`, `Error` and `ReaderError`.
- Left for slice I5b, as the rows say: E-5 (`BufferStats` with `Seq`) and `ReaderError::watermark: Seq`.
- Tests: `tests/names_and_schema/` and `tests/internals/` moved beside the code and their `main.rs` files deleted (TIDY ef601ae entry 3, in part). Reference cases whose table name `TableName` refuses are checked as refused where only the name differs from an accepted case (erasure, notify, names), and otherwise checked with an accepted name put in Go's text in its place (schema check, append, checkpoint loads, gap-marker messages).

## Changes outside the crate

Only the shared records: `MAPPING.md` (the slice's rows, and two module paths moved by the refactors), `TIDY.md` (entries 1, 4, 5 of a0fbc58 and entry 3 of ef601ae marked done; new section "2026-12-03, slice I5a" with two founder items), `PLAN.md` (one sentence in the P9 bullet that named `tests/internals/`), `reviews/I5a/`, and this note. No other crate changed.

## Choices the brief left open

1. `TableName` also has `TryFrom<String>` (no copy) and `as_str`, as the idiom review sketched; `Display` honours width and alignment (`Formatter::pad`). No `Default` and no serde.
2. `ApplySchemaError` is one variant per statement (the brief's "enum over the schema steps"), each with the driver's error as `source`; `CreateTable` also carries the table name, which Go's text names.
3. The erase step's data is inside `ReaderStep::Erase(ErasureReport)` (the rows review's first finding), not an `Option` beside the step.
4. `ErasureReport::previous` is `Option<ErasureOverdue>`, `None` for the problem's first run; the default log writes zero for `None`, `NotDue` and `Unknown`, as Go writes its zero field.
5. `ReaderErrorCause::joined` builds Go's one join from nothing (four arguments), so no cause holds more than two values; the text is passed in, because the driver writes a server error as `db error` where lib/pq writes `pq: ` and the message.
6. The tests that need a real `SqlState` are database tests (`database_tests/reader_error_tests.rs`), since a `tokio_postgres::Error` cannot be made without a server.
7. `Next` keeps the brief's name, though it is generic at the crate root (noted by the cold reviewer, not a finding).
8. TIDY a0fbc58 entries 2 and 6 are not done: both change test bodies, which a `refactor:` commit may not, and neither belongs to this slice.

## Points for the founder

1. `TIDY.md`, "2026-12-03, slice I5a", item 1: `ReaderError.since` and `at` are wall-clock times where Go measures the problem's age on the monotonic clock. Decide before the `ReaderError` row is approved and before the shared reader is built.
2. Same section, item 2: `ReaderError` keeps Go's name but is not an error (no `Display`, no `std::error::Error`). Rename it (for example `ReaderFailure`) or make it an error with a text Go does not have.
3. The shared error trait of decision 4 is not implemented for `gotoes_postgres::Error`: slice I1 adds it to `gotoes`; the slice after that which touches this crate implements it.
4. The cold reviewer noted Go's second `errors.Join`, at `watermark_checkpoint.go:176`; slice E4 must say how that value exposes its second error.
