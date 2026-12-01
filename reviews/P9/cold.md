Commit: 4d065f214f7c32702197363e7a8c871773f23670
Verdict: pass

# Cold review of slice P9, as copied onto main (confirm pass)

## Confirm pass at `4d065f2`

The first pass below was for `9e0dcdf92990ec95712c45fe572ebb3b3fcfde7d`, verdict pass. The diff `9e0dcdf..4d065f2` changes `MAPPING.md` (one line, the closing paragraph of the P9 section) and the two review reports; no code, test, golden file or other document. `scripts/check full`, `CARGO_TARGET_DIR` unset, at the checkout head `666579c` (reports only on top of `4d065f2`): exit code 0.

The added text names eleven Go tests owed by later slices. Each was checked in Go at `9bdd029` (`git show 9bdd029:postgresstore/<file>`):

- `checkpoint_refusal_test.go`: the two `TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_*` tests exist (lines 69, 82; no third with that prefix) and assert `RetryIn`, one `Since` and the back-off between attempts.
- `shared_reader_checkpoint_test.go`: it has exactly two tests (21, 59); they assert `Attempt`, `Since`, `RetryIn` (2 s on the second) and the back-off.
- `shared_reader_start_test.go`: `TestStart_GivenARoleWithoutInsertAndACheckpointDue_...` (44) and `TestStart_GivenAReadOnlyConnectionAndAnAppendInFlight...` (77) exist, each prefix matches one test, and they assert the step and `Attempt`.
- `erasure_loop_sweep_test.go`: `TestErasureLoop_GivenARoleWithoutDelete_WhenAMinutePassesAfterStart_ThenTheFailedRunIsPassedToOnReaderError` (65) exists and asserts step `erase`, `Attempt` 1 and `RetryIn` of one minute.
- `erasure_overdue_test.go`: it has exactly four tests (20, 44, 76, 103); they assert `level=WARN`/`level=ERROR` and the `overdue=` text (`overdue=1h5`, `overdue=0s`).

2 + 2 + 2 + 1 + 4 = 11, as the message says. The phases named (E.4 checkpoint, E.1 start-up checks, E.7 erasure) are the slices those behaviours belong to in `PLAN.md`. The statement is true. Nothing in the earlier findings changes: none was a finding against the code, and the open items for the founder below stand as written.

## First pass, at `9e0dcdf`

Base `67c49e8d6c65665b6a2c634589e12e36320017cb` (P8's reviewed head). Go reference `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`golden/SOURCE`). The four slice commits `fd5e844`, `5b5903e`, `9e0dcdf` (and `a84aad4`, reports only) are the copies of the shared branch's `9beacd2`/`2d153d1` pair; this review judges `9e0dcdf` on its own.

## What was checked

- `scripts/check full`, `CARGO_TARGET_DIR` unset, at the checkout head `a84aad4`, whose diff from `9e0dcdf` is `reviews/P9/cold.md` and `reviews/P9/fidelity.md` only: exit code 0 ("full gate passed").
- `golden/postgres_reader_error.json` regenerated from a scratch worktree of the Go repository at `9bdd029` with the commands in the header of `golden/gen/postgres_reader_error_gen_test.go.txt`: byte for byte the committed file. The Go files this slice ports (`reader_error.go`, `shared_reader_failure.go`, `health_evaluate.go`, `shared_reader_erasure.go`, `reader_error_test.go`, `health_log_agreement_internal_test.go`, `shared_reader_retry_test.go`, `config.go`) do not differ between `9bdd029` and the Go checkout's head.
- The copy: the three source files, `tests/public_api.rs` and the seven files of `tests/internals/` are identical to those at the head of the shared branch `ccr-db1906cb-kak5qg`; the P9 section of `MAPPING.md` is identical to the branch's. The diff `67c49e8..9e0dcdf` touches only P9's files, one `LEDGER.md` line, one `PLAN.md` line (`P9`), the `time` dev-dependency with `macros`, three `lib.rs` lines plus the `pub use`, and the regenerated `public-items.txt`/`public-surface.txt`; `FACTORY.md` is unchanged. No conflict marker in any file outside `reviews/`.
- `src/reader_error.rs`, `src/reader_error_log.rs`, `src/reader_failure.rs` against Go line by line:
  - `reader_retry_delay` (`reader_failure.rs` 25-31) against `readerRetryDelay` (`reader_error.go` 116-122): the closed form `1 s x 2^(attempt-1)`, capped, with overflow to the cap, gives Go's loop result for every `u32`, including attempt 0 (1 s).
  - `ReaderProblem::record` (`reader_failure.rs` 64-90) against `readerProblem.record` (`shared_reader_failure.go` 34-45): `since` set exactly when no attempt has been counted (`get_or_insert` on an `Option` that is `None` only at the zero value, since `attempts` saturates and never returns to 0), attempt count raised, back-off reset to 0 on progress then raised, `RetryIn`, erasure fields and `Unrecoverable` left at zero. `retry_delay` is `readerRetryDelay(backOff)` as at `shared_reader_failure.go` 57 and 86; `end` is the zero value as at 74.
  - `default_log_record`/`default_log_level` (`reader_error_log.rs` 92-150) against `logReaderError`/`logErasureError` (`reader_error.go` 128-165): unrecoverable first whatever the step, then erase, then `problemEscalated`; the three attribute lists with Go's keys in Go's order and Go's value kinds (`watermark` and `attempt` as integers, `step` as the step, `error` as the error's text, `overdue` the text `unknown` when unmeasured); the four messages word for word.
  - `problem_escalated` (`>=`) and `erasure_overdue_alerting` (`>` on both branches) against `health_evaluate.go` 147-162. The four constants against Go (1 s, 1 min, 5 min, 1 h; `ERASURE_OVERDUE_ALERT` from `shared_reader_erasure.go` 40).
- Every use of `ReaderError.Err` in Go's non-test code (`reader_error.go` 131, 144, 164; `shared_reader_failure.go` 109, 113; `reader_error_class.go` 133 via `isWriteRefusal`; `health_details.go` 20, 23; `health_inputs.go` 118): each reads the text, the first `*pq.Error`'s code, or (in `classifyReaderError`) whether it is a `malformedCheckpointError`. The doc comment on `ReaderErrorCause` (`reader_error.rs` 71-76) and its `MAPPING.md` row say exactly this; true.
- Public surface: `ReaderError`, `ReaderErrorCause`, `ReaderStep` only, with the fields, types, derives, `as_str`, `Display` and `std::error::Error` of their `MAPPING.md` rows. The `pub(crate)` items (`ReaderProblem`, `FailedAttempt`, `LogRecord`, `LogLevel`, `LogValue`, the functions and constants) match their rows, derives included.
- Tests: all 14 Go test names cited exist in Go at `9bdd029`; the 8 tests of `reader_error_test.go` and the logging half of the 2 agreement tests were read against the Rust ports input by input. The counts in `MAPPING.md` hold: 6, 6, 4, 3, 2 Go tests in the five files named; 2,816 level cases (4 x 2 x 11 x 16 x 2), 15 records, 51 delays (4 + 40 + 7), 5 runs. The comment in `tests/internals/failure.rs` 279-281 that the Go test asserts attempts 1 and 2 only is what `shared_reader_retry_test.go` 82-93 does.
- The two `#[expect(dead_code, reason = "used by the store, which later slices add")]` on `reader_error_log` and `reader_failure` (`src/lib.rs`): nothing in the library uses either module, and the gate would refuse an unfulfilled expectation; the reason holds.
- No clock read, wait, swallowed or defaulted failure, `allow`, panic or test-only item in the three library files.

## Findings

None that changes behaviour, public API or the truth of a statement.

Open for the founder, recorded by the slice and not held against it (each has its own statement in `MAPPING.md`, true of the code):

1. `since` and `at` are `time::OffsetDateTime`, wall clock only; Go's `At.Sub(Since)` (`health_evaluate.go` 148, 159) uses the monotonic reading `time.Now()` gives. No code in this slice produces a time, so for every input Go's functions can be given here the results agree (the golden table). The public field types fix the difference; it must be decided before the shared reader is built. If the answer is a clock that cannot go back, the doc comments on `since` and `at` (`reader_error.rs` 38-43) and on `problem_escalated` (`reader_error_log.rs` 70-75) must change with it.
2. `ReaderErrorCause { text, sqlstate }` is the port's design for Go's `error`; the row says so and is `proposed`.
3. Narrower types than Go's (`ReaderStep` an enum where Go's is any string; non-negative durations; `attempt: u32`; no nil `Err`; counts that saturate at `u32::MAX`): each stated in its row.

Wording note, not deciding the verdict: `crates/gotoes-postgres/tests/internals/main.rs` line 1 calls the tested items "not public yet". They are `pub(crate)` ports of unexported Go items and `MAPPING.md` gives them no public form; "yet" suggests a plan that does not exist. The rest of the comment (nothing in the library calls them yet) is true.

Outside this slice, seen while reading `lib.rs`: other slices' modules use a multi-line `#[cfg_attr(not(test), expect(...))]`, as the P9 handover's finding 4 says. Not P9's lines; not judged here.
