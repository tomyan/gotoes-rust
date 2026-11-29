Commit: 2d153d1a8137a9df11af5bd33ea8b7bb7c6840e4
Verdict: pass

# Cold review of slice P9 (confirm pass)

Base `f0297ef77044e920e369c3715aea402aed095238`; Go at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. The first report was for `9beacd2c7ecace0bbb19206e2c603bab123e15ab` and its verdict was fail.

## What was checked

- `scripts/check full` with the working tree at the commit and clean: exit code 0.
- `golden/postgres_reader_error.json` regenerated from the Go checkout with the commands in the header of `golden/gen/postgres_reader_error_gen_test.go.txt`, into a scratch path: byte for byte identical to the committed file, which now holds 15 whole records. The copied test file was removed; the Go checkout is clean and at the commit `golden/SOURCE` names.
- The whole diff `f0297ef..2d153d1`, and the changes since `9beacd2` one by one: the three source files against `postgresstore/reader_error.go`, `shared_reader_failure.go`, `health_evaluate.go` (`problemEscalated`, `erasureOverdueAlerting`), `shared_reader_erasure.go` (`erasureOverdueAlert`) and the comment on `OnReaderError` in `config.go`.
- Every use of `ReaderError.Err` in Go's non-test code (`reader_error.go` 131, 144, 164; `shared_reader_failure.go` 109 and 113 of the file; `reader_error_class.go` 133; `health_details.go` 20 and 23; `health_inputs.go` 118), against what the comment on `ReaderErrorCause` and its mapping row say Go reads.
- Every Go test a Rust test names: all 14 exist in the Go checkout under that name. The ported tests of `reader_error_test.go` (8) and the logging half of `health_log_agreement_internal_test.go` (2, 12 + 6 = 18 inputs) were read against the Go tests, input by input.
- The counts `MAPPING.md` states: 6, 6, 4, 3 and 2 Go tests in the five files; 2,816 level cases, 15 records, 51 delays, 5 runs in the generated file.

## The earlier findings against this commit

### 1. The comment on `ReaderErrorCause` said SQLSTATE was the one thing Go reads besides the text: resolved

`crates/gotoes-postgres/src/reader_error.rs`, lines 71-76, now says the type keeps the text and the SQLSTATE, that Go's code also reads whether the value is a malformed watermark checkpoint, that the answer is `ReaderError::unrecoverable`, and that nothing else in the chain is kept. That agrees with `classifyReaderError` (`reader_error_class.go`, lines 69-81) and with the mapping row, which now also names `sharedReader.fail` wrapping the value. The other Go uses read only the text or the SQLSTATE (`describeFirstFailure`, `describeSQLState`, `isWriteRefusal`, the three `slog` calls). The statement is true.

### 2. `since` and `at` have no monotonic reading, and nothing recorded it: recorded; the difference itself is open and is the founder's

The code is unchanged: `problem_escalated` (`src/reader_error_log.rs`, line 77) and `erasure_overdue_alerting` (line 87) subtract two `OffsetDateTime` values, where Go's `at.Sub(since)` (`health_evaluate.go`, lines 147 and 159) uses the monotonic readings of times that come from `time.Now()`.

What changed is that it is now stated wherever a reader would look: a row of its own in `MAPPING.md` ("A difference from Go, for the founder to decide", with the three choices), the doc comments on `since` and `at` (`src/reader_error.rs`, lines 38-43) and the comment on `problem_escalated` (`src/reader_error_log.rs`, lines 70-75). Each statement is true of the code. This is what the first report asked for, and it is what `CLAUDE.md` requires where the port cannot follow Go: report it, do not settle it.

It does not decide the verdict because no code in this slice produces a time: for every input the Go functions can be given without a running store, the Rust functions return what Go returns (the generated table shows it). The difference appears only when a store passes wall-clock times, and the store is a later slice. It must be decided before that slice is built. One consequence to carry forward: if the founder chooses "the store passes times from a clock that cannot go back", the doc comments on `since` and `at` ("by the wall clock", "here it is") stop being true and must change with it.

### 3. A Go `ReaderError` with a nil `Err` was not listed: resolved

The `ReaderError` row of `MAPPING.md` now ends "A Go `ReaderError` can hold a nil `Err`; no Go code builds one and the Rust type cannot." True: no non-test Go code builds a `ReaderError` except `readerProblem.record`, whose callers pass a non-nil error.

### 4. `ReaderErrorCause` is the port's own design on a `proposed` row: unchanged, and still the founder's

The row says so itself. Every row of this slice is `proposed`, as every row of `MAPPING.md` is. Not held against the slice.

## New findings

None that changes behaviour, public API or the truth of a statement.

One wording note, which does not decide the verdict: `crates/gotoes-postgres/tests/internals/main.rs`, line 1, calls the tested items "not public yet". They are `pub(crate)` ports of unexported Go items and `MAPPING.md` gives them no public form; the rest of the comment (nothing in the library calls them yet) is what is meant and is true.

## What the fix commit added, checked

- `golden/gen/postgres_reader_error_gen_test.go.txt`: three records with a second set of values (another table, a negative watermark, attempt 9, 90 s, a `since` with nanoseconds). They are in the regenerated file, and `log_table.rs` asserts 15 records.
- `tests/internals/log.rs` and `log_table.rs`: a cause with a SQLSTATE gives the same record as the cause without one. Go logs `readerError.Err`, whose text `slog` writes; true.
- `tests/internals/failure.rs`: the delay of a problem with no failed attempt is the first delay (Go: `readerRetryDelay(0)`); the record names the table it is given. The comment on the three-attempt test now says the Go test asserts attempts 1 and 2 only, which is what `shared_reader_retry_test.go` lines 80-93 do.
- `MAPPING.md`: "four of them" and "(6)" for `shared_reader_failure_test.go` now match the Go files; a row for the health half of `health_log_agreement_internal_test.go`.

## Checked and found to agree with Go (as in the first pass; nothing in these changed behaviour)

- `reader_retry_delay` against `readerRetryDelay`: 1, 2, 4, 8, 16, 32, 60, 60, ... seconds; attempt 0 gives 1 s; overflow gives the cap.
- `ReaderProblem::record`, `retry_delay` and `end` against `readerProblem.record`, `readerRetryDelay(p.backOff)` and the zero value: `since` set on the first attempt only (`since` is unset exactly when the attempt count is 0, so `get_or_insert` is Go's `if p.attempts == 0`), the back-off count set to 0 on progress and then raised, `retry_in` zero, no erasure fields, `unrecoverable` false.
- `default_log_record` and `default_log_level` against `logReaderError` and `logErasureError`: unrecoverable first whatever the step, then the erase step, then the escalation with `>=`; the erasure rule with `>`; the four messages word for word; the keys and their order in all three cases; `overdue` as the text `unknown`.
- The four constants: 1 s, 1 min, 5 min, 1 h. `ReaderStep::as_str` and `Display`: `read`, `fill`, `checkpoint`, `erase`.
- Public surface: `ReaderError`, `ReaderErrorCause`, `ReaderStep` only, with the fields, types, derives and trait implementations of their rows; `public-items.txt` and `public-surface.txt` agree.
- The two `#[expect(dead_code, reason = "used by the store, which later slices add")]` in `src/lib.rs`: nothing in the library calls either module, so the reason holds.
- No wait, no clock read, no swallowed failure and no `allow` in the three source files; no test-only item in library code.
