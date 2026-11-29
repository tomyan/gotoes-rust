Commit: 9beacd2c7ecace0bbb19206e2c603bab123e15ab
Verdict: fail

# Cold review of slice P9

Base `f0297ef77044e920e369c3715aea402aed095238`; Go at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

## What was checked

- `scripts/check full` at the commit (the working tree equals the commit): exit code 0.
- `golden/postgres_reader_error.json` regenerated from the Go checkout with the commands in the header of `golden/gen/postgres_reader_error_gen_test.go.txt`, into a scratch path: byte for byte identical to the committed file. The copied test file was removed and the Go checkout is clean.
- The three new source files read against `postgresstore/reader_error.go`, `shared_reader_failure.go` (lines 20-47, 51-60, 81-90 of that file), `health_evaluate.go` (`problemEscalated`, `erasureOverdueAlerting`), `shared_reader_erasure.go` (`erasureOverdueAlert`) and the comment on `OnReaderError` in `config.go`.
- The public items against the rows under "Reader errors and back-off (slice P9)" of `MAPPING.md`, `public-items.txt` and `public-surface.txt`.

## Findings that decide the verdict

### 1. A doc comment says something Go's code contradicts, and `MAPPING.md` contradicts it too

`crates/gotoes-postgres/src/reader_error.rs`, lines 69-71:

> This type keeps the error's text and the one thing Go's code reads from the value besides its text, the SQLSTATE.

Go reads a second thing from `ReaderError.Err`. `stopIfUnrecoverable` (`postgresstore/shared_reader_failure.go`, line 109 of the file) calls `classifyReaderError(readerError.Err)`, which first asks whether the chain holds a `*malformedCheckpointError` (`postgresstore/reader_error_class.go`, `classifyReaderError`, the `errors.As(err, &malformed)` branch) and only then reads the SQLSTATE. The `ReaderErrorCause` row of `MAPPING.md` says this itself ("`classifyReaderError` also reads whether the error is a malformed checkpoint; its answer is the `unrecoverable` field, so that fact is not kept a second time"). The comment and the mapping row cannot both be true; the row is the true one. The same Go function then hands `readerError.Err` to `fail`, which wraps it with `%w` into the error every live stream returns (`shared_reader_failure.go`, `fail`), so the chain is used there too.

This is a false statement in the documentation of a public type.

### 2. `since` and `at` lose Go's monotonic clock reading, which changes when the default log escalates, and nothing records it

Go: `problemEscalated` is `at.Sub(since) >= readerErrorEscalation` (`postgresstore/health_evaluate.go`, line 147) and `erasureOverdueAlerting` uses `readerError.At.Sub(readerError.Since)` (line 159). Every `since` and `at` the store produces comes from `time.Now()` (`shared_reader.go` lines 204, 344, 359; `shared_reader_failure.go` line 81 of the file; `shared_reader_erasure.go` line 80), so both carry a monotonic reading and `Sub` measures elapsed time, whatever the wall clock did in between. A `ReaderError` handed to a Go callback has the same property.

Rust: `ReaderError.since` and `.at` are `time::OffsetDateTime` (`src/reader_error.rs`, lines 39 and 41), which is a wall-clock time only. `problem_escalated` (`src/reader_error_log.rs`, line 74) and `erasure_overdue_alerting` (line 84) subtract wall-clock times. If the wall clock is set back during an outage, Go still logs at Error five minutes after the first failure and Rust does not; if it is set forward, Rust logs at Error early. `ReaderProblem::record` (`src/reader_failure.rs`, line 70) stores the same wall-clock `since`.

The generated file cannot show this: the generator builds its times with `time.Date`, which has no monotonic reading (its run "a clock that went back" therefore records Go's wall-clock arithmetic, not what a running store does).

The `ReaderError` row of `MAPPING.md` says "Field for field as Go" and lists what the Rust types cannot hold (negative durations, a non-positive attempt), but not this. `DIVERGENCE.md`, `PLAN.md` and `MAPPING.md` hold no mention of the monotonic reading. The public field types fix the difference in this slice, so it is this slice's to report: it is a decision Go did not leave to the port, and it should be recorded and put to the founder (or the internal record should keep an elapsed-time reading beside the wall-clock time).

## Findings that do not decide the verdict

### 3. A Go `ReaderError` with a nil `Err` has no Rust form, and the row does not say so

Go's `Err` is an `error` and may be nil; `slog` would then log `error=<nil>`. `ReaderErrorCause` always has a text. No Go code builds a `ReaderError` with a nil `Err`, so no behaviour of the store differs. The row lists the other values Go can hold and Rust cannot; this one is missing.

### 4. `ReaderErrorCause` is a design of the port's own, on a row that is only `proposed`

The row says so plainly ("A decision, not Go's form"): a Rust callback cannot reach the error's chain, where a Go callback can use `errors.As`. All rows of this slice have the status `proposed`, none `approved`. That is the state of every row in `MAPPING.md` under the instruction of 2026-11-29 that its header cites, so it is not held against this slice; it is listed because the decision is public surface and is the founder's.

## Checked and found to agree with Go

- `reader_retry_delay` (`src/reader_failure.rs`, lines 25-31) against `readerRetryDelay` (`reader_error.go`, lines 116-122): 1, 2, 4, 8, 16, 32, 60, 60, ... seconds; attempt 0 gives 1 s; an overflowing power or product gives the cap. Equal to Go for all 51 attempts of the table, with Go's negative attempts compared at 0 and `MaxInt64` at `u32::MAX`, as the test says.
- `ReaderProblem::record` against `readerProblem.record`: `since` set on the first attempt only, the attempt count raised, the back-off count set to 0 on progress and then raised, `retry_in` zero, no erasure fields, `unrecoverable` false. `retry_delay` is `readerRetryDelay(p.backOff)` as `handleReadFailure` and `checkpointIfDue` set it. `end` is the zero value.
- `default_log_record` and `default_log_level` against `logReaderError` and `logErasureError`: unrecoverable first, whatever the step; then the erase step; then the escalation with `>=`; the erasure rule with `>` on both ages, or on the time failing when the age is unknown; the three messages and the stopped message word for word; the attribute keys and their order in all three cases; `overdue` as the text `unknown`.
- The four constants: 1 s, 1 min, 5 min, 1 h.
- `ReaderStep::as_str` and `Display`: `read`, `fill`, `checkpoint`, `erase`.
- Public surface: `ReaderError`, `ReaderErrorCause`, `ReaderStep` only, with the fields, types, derives and trait implementations their rows give; `public-items.txt` and `public-surface.txt` hold the same. Everything else is `pub(crate)` or private.
- The two `#[expect(dead_code, reason = "used by the store, which later slices add")]` in `src/lib.rs` (lines 32-35): nothing in the library calls either module, so the reason holds. The tests reach the modules by compiling the two source files again under `tests/internals/`, as `PLAN.md` and `tests/internals/main.rs` say; no test-only item is added to library code.
- No wait, no clock read, no swallowed failure and no `allow` in the three source files.
