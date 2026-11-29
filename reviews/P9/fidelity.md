Commit: 2d153d1a8137a9df11af5bd33ea8b7bb7c6840e4
Verdict: pass

# Fidelity review of slice P9: reader errors and back-off

Base `f0297ef77044e920e369c3715aea402aed095238`. Go reference `gotoesdev/gotoes` at
`9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/tests/internals/` (32 tests: `steps.rs` 3,
`failure.rs` 8, `failure_table.rs` 3, `log.rs` 14, `log_table.rs` 4) and
`crates/gotoes-postgres/tests/public_api.rs` (5 tests).

This replaces the report on `9beacd2`. Since that commit the slice added five
tests and three whole records to the generated table, corrected two `// Go:`
comments and the counts in `MAPPING.md`, and added a `MAPPING.md` row for the
health half of the agreement tests. No test was removed or changed in what it
asserts, other than the count of whole records (12 to 15).

## What was run

- `cargo test -p gotoes-postgres --offline` on a `git archive` export of the
  commit, with its own target directory: internals 32 passed, public_api 5
  passed, 0 failed, 0 ignored. The diff from the base adds no `#[ignore]` and
  removes or changes no test file that the base had.
- The golden file was regenerated from Go. The Go checkout was exported with
  `git archive` into a scratch directory (the checkout was not touched),
  `golden/gen/postgres_reader_error_gen_test.go.txt` was copied in as
  `postgresstore/zz_gen_test.go` and run without `DATABASE_URL`. The file it
  wrote is byte-identical (`cmp`) to `golden/postgres_reader_error.json` at
  the commit. The table, with its three new records, is Go's output.
- In the same scratch copy the ten Go tests of `reader_error_test.go` and
  `health_log_agreement_internal_test.go` pass at the Go commit without a
  database.
- In the same scratch copy the expectations the Rust tests state that no Go
  test states were asserted against the Go functions, and hold: the level of
  each of the 12 + 6 inputs of the two agreement tests (through Go's own
  `loggedLevel`) and `problemEscalated` or `erasureOverdueAlerting` of each;
  the empty step has the message of the read step; `problemEscalated` is
  false when `at` is before `since`; `readerRetryDelay(0)` is one second; the
  four cases of
  `log::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both`.

## Result

Nothing in the slice's scope is missing or weakened.

- 8 Go tests (22 cases) of `reader_error_test.go`: ported in full.
- 2 Go tests (18 cases) of `health_log_agreement_internal_test.go`: the
  logging half is ported for every case, with the level stated; the health
  half is not applicable in this slice, under the new Health row.
- 19 Go tests of the four database files: not applicable in this slice, under
  the `MAPPING.md` rows that leave the reader and the erasure loop "not yet
  mapped". The counts four of them assert are asserted on `ReaderProblem`.

## Table of Go tests

Row names used below, all in `MAPPING.md`, "Reader errors and back-off (slice P9)":
- **Reader row**: `Config.OnReaderError func(ReaderError)` and its calling rules; `sharedReader.handleReadFailure`, `checkpointIfDue`, `checkpointCheck`, `stopIfUnrecoverable`, `report`, `deliverReports`, `readerReport`, `waitForRetry`, `fail`, `failed` | none yet | not yet mapped.
- **Health row** (new at this commit): `healthTracker`, `evaluate` and `gotoes.Health`, as `health_log_agreement_internal_test.go` uses them | none yet | not yet mapped; "That slice owes the health half of the file's two tests".
- **Erasure row**: `erasureProblem`, `eraseExpiredAndReport` | none yet | not yet mapped.
- **Log row**: `logReaderError(ReaderError)`, `logErasureError(ReaderError)`: the text of a duration or a time is not decided; the ported tests read the typed value.
- **Step row**: `postgresstore.ReaderStep`: Go's `failedFor` leaves the step empty; the ported tests use `Read`.

### `postgresstore/reader_error_test.go`

| Go test / case | Status | Rust test or reason |
|---|---|---|
| `TestReaderRetryDelay_DoublesFromOneSecondToAMinute`, attempts 1, 2, 3, 6, 7, 8, 1000 | ported | `failure::given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute`: the same seven attempts and delays. Also `failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos` (51 attempts from Go). |
| `TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_ThenItLogsAtWarnNamingTheFailure` | ported | `log::given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure`: escalation less one second; Warn; table `events`, watermark 7, attempt 4, retry_in 8 s, since 2026-10-13 12:00:00 UTC, the error text. Each is an equality where Go checks a substring (Log row, Step row). |
| `..._GivenACheckpointFailure_ThenItSaysLiveReadsGoOn` | ported | `log::given_a_checkpoint_failure_then_it_says_live_reads_go_on`: the same substring of the message; step `Checkpoint`. |
| `..._GivenAReadFailure_ThenItSaysLiveReadsWait` | ported | `log::given_a_read_failure_then_it_says_live_reads_wait`: step `Fill`, the same substring. |
| `..._GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError` | ported | `log::given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error`: Error, table `events`. Go's "no `level=WARN`" holds by form: the function returns one record with one level. |
| `..._GivenAnUnrecoverableFailure_ThenItLogsAtErrorThatTheReaderStopped` | ported | `log::given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped`: lasted 0, unrecoverable, retry_in 0; Error; `shared reader stopped`; table. |
| `..._GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` / no row due | ported | `log::given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue`, case 1: (0, 0, known, 2 h) Warn. Every case also checks the message substring, table, step `erase`, attempt 4, retry_in 1 min, as Go does. |
| / due for the threshold, twice | ported | case 2: (1 h, 1 h, known, 0) Warn. |
| / over the threshold, first time | ported | case 3: (1 h 1 s, 0, known, 0) Warn. |
| / over the threshold, previous run under it | ported | case 4: (1 h 1 s, 1 h, known, 0) Warn. |
| / under the threshold, previous run over it | ported | case 5: (1 h, 1 h 1 s, known, 0) Warn. |
| / over the threshold, twice | ported | case 6: (1 h 1 s, 1 h 1 s, known, 0) Error. |
| / unknown, failing for the threshold | ported | case 7: (0, 1 h 1 s, unknown, 1 h) Warn. |
| / unknown, failing for over the threshold | ported | case 8: (0, 0, unknown, 1 h 1 s) Error. |
| `..._GivenAFailedErasureRun_ThenItNamesTheOverdueAge` | ported | `log::given_a_failed_erasure_run_then_it_names_the_overdue_age`: `overdue` is the duration 90 min (Go reads `1h30m0s`; Log row) and the text `unknown`. |

### `postgresstore/health_log_agreement_internal_test.go`

| Go test / case | Status | Rust test or reason |
|---|---|---|
| `TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError`, 12 cases: read, fill, checkpoint x 0, 5 min - 1 ns, 5 min, 10 min | logging half ported; health half not applicable (Health row) | `log::given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation`: the same 12 inputs (table `agreement_events`, cause `failed`, since 2026-10-15 12:00 UTC, attempt 2, retry_in 1 s, watermark 0), the level of each (Warn, Warn, Error, Error) and `problem_escalated` of each. The levels were checked against Go. The comparison with `healthTracker.evaluate` needs the tracker and `gotoes.Health`. |
| `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError` / first run over the alert | as above | `log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds`, case 1: (2 h, 0, known, 0) Warn. Every case has table `agreement_events`, cause `refused`, attempt 2, retry_in 1 min, and also checks `erasure_overdue_alerting`. |
| / two runs over the alert | as above | case 2: (1 h 1 ns, 1 h 1 ns, known, 1 min) Error. |
| / two runs at the alert | as above | case 3: (1 h, 1 h, known, 1 min) Warn. |
| / this run under, the previous over | as above | case 4: (1 min, 2 h, known, 1 min) Warn. |
| / unknown, failing an hour | as above | case 5: (0, 0, unknown, 1 h) Warn. |
| / unknown, failing over an hour | as above | case 6: (0, 0, unknown, 1 h 1 ns) Error. |

### `postgresstore/shared_reader_retry_test.go` (6 tests, each on a database)

| Go test | Status | Rust test or reason |
|---|---|---|
| `TestSharedReader_GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_ThenTheStreamWaitsAndDeliversOnceItCommits` | not applicable | Reader row. |
| `TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTimeAndTheBackOffBetweenThem` | not applicable (Reader row); its counts ported | `failure::given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay` (attempts 1, 2; one `since`; delays 1 s, 2 s; and a third attempt Go does not make, which the comment now says) and `failure::given_the_problem_ended_then_the_next_failure_begins_a_new_one` (a later failure is attempt 1 with a later `since`). |
| `TestSharedReader_GivenNoOnReaderError_WhenItsQueriesFail_ThenTheAttemptIsLoggedAtWarnAndTheStreamDeliversOnceTheyWork` | not applicable | Reader row. The record it reads (Warn, the table, `retry_in`, the cause's text) is what `log::given_a_problem_younger_than_the_threshold...` and the golden records assert. |
| `TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_ThenTheDeliveryProblemGoesOn` | not applicable (Reader row); its counts ported | `failure::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them`: read then fill, attempt 2, the first `since`, the attempt's own watermark and cause. The comment now names this Go test. |
| `TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_ThenTheProblemGoesOnAndTheBackOffStartsAgain` | not applicable (Reader row); its counts ported | `failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again` (after four failures and not one) and the golden run "attempts that moved the watermark before they failed", whose first two events are Go's case. |
| `TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_ThenTheProblemGoesOnWithThatCause` | not applicable (Reader row); its counts ported | The same Rust test as two rows above: attempt 2, the first `since`, the second attempt's own cause and SQLSTATE. |

### `postgresstore/shared_reader_failure_test.go` (6 tests, each on a database)

| Go test | Status | Reason |
|---|---|---|
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver` | not applicable | Reader row (the listener and the streams; not a `ReaderError`). |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_WhenTheReaderLoadsIt_ThenEveryLiveNextAndEveryLaterLiveQueryReturnItNamingTheRow` | not applicable | Reader row (`fail`, `failed`). |
| `TestSharedReader_GivenItsTableIsDropped_ThenEveryLiveNextAndEveryLaterLiveQueryReturnTheReadersError` | not applicable | Reader row. |
| `TestSharedReader_GivenALatestNStreamNotYetRead_WhenTheReaderFails_ThenItsFirstNextReturnsTheReadersError` | not applicable | Reader row. |
| `TestSharedReader_GivenAStreamWithATablePageQueued_WhenTheReaderFails_ThenNextReturnsTheErrorBeforeThePagesNextEvent` | not applicable | Reader row. |
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection` | not applicable | Reader row. The record it reads (Error, `shared reader stopped`, the table, the cause) is the one `log::given_an_unrecoverable_failure...` and the golden records assert. |

### `postgresstore/shared_reader_callback_test.go` (4 tests, each on a database)

| Go test | Status | Reason |
|---|---|---|
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorReceivesTheFailureMarkedUnrecoverable` | not applicable | Reader row (`stopIfUnrecoverable`, `report`). |
| `TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorRunsAfterLiveQueriesReturnTheFailure` | not applicable | Reader row. |
| `TestSharedReader_WhenOnReaderErrorClosesTheStore_ThenCloseReturns` | not applicable | Reader row (`deliverReports`). |
| `TestSharedReader_GivenASlowOnReaderError_ThenTheReaderWaitsForEachCallBeforeItsBackOff` | not applicable | Reader row (`report`, `waitForRetry`). |

### `postgresstore/erasure_run_failure_test.go` (3 tests, each on a database)

| Go test | Status | Reason |
|---|---|---|
| `TestErasureRun_GivenARoleWithoutDelete_ThenEachFailedRunIsPassedToOnReaderErrorAsOneProblemUntilARunSucceeds` | not applicable | Erasure row (the row names `RetryIn` of one minute for the erase step). |
| `TestErasureRun_GivenTheReaderStoppedUnrecoverably_WhenARunFails_ThenItIsStillReported` | not applicable | Erasure row. |
| `TestErasureRun_GivenARunCutShortByItsContext_ThenNothingIsReported` | not applicable | Erasure row. |

## Findings of the report on `9beacd2`, at this commit

1. The health half rested on a paragraph and not a row: **settled**. The
   Health row is in the table.
2. The owed paragraph miscounted (`shared_reader_failure_test.go` 7, "three"
   retry tests): **settled**. It says 6 and "four".
3. Two `// Go:` comments in `tests/internals/failure.rs` did not match the Go
   test they named: **settled**. The one names both Go tests; the other says
   the Go test makes two attempts and that the third is from
   `readerRetryDelay`.
4. Inputs that differ from Go and do not decide the result: unchanged.
   `failed_for` uses step `Read` where Go's `failedFor` leaves the step empty
   (Step row; checked in Go). The `ReaderProblem` tests use the table
   `quote_events` and their own times and causes.
6. The first commit's message said 31 tests for 32: stated in this commit's
   message.

## Rust tests with no Go test behind them

All are supported by Go source or by the table generated from Go, except
those marked. None contradicts Go.

New at this commit:
- `failure::given_no_failed_attempt_then_the_delay_is_the_first`: a problem
  with no failed attempt, new or ended, has a delay of one second. Go:
  `readerRetryDelay(0)` (checked) of a zero `readerProblem`.
- `failure::given_an_attempt_on_another_table_then_the_error_names_that_table`:
  `record` sets `Table` from the store it is given
  (`shared_reader_failure.go`).
- `log::given_a_failed_erasure_run_with_another_delay_then_retry_in_is_that_delay`:
  `logErasureError` logs `RetryIn` as given; the golden record "other
  values: erase" (90 s) is Go's output for the same.
- Three whole records "other values: ..." in the golden table, read by
  `log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order`
  (15 records): Go's output.
- **Not from Go, from `MAPPING.md`:**
  `log::given_a_cause_with_a_sqlstate_then_the_error_attribute_is_the_text_alone`
  and `log_table::given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing`.
  `ReaderErrorCause.sqlstate` has no Go form (row `ReaderError.Err error`,
  "a decision, not Go's form", status "proposed"). What they assert agrees
  with Go: `slog` writes an error attribute as `Err.Error()`.

As before:
- `failure::given_the_bounds_then_they_are_one_second_and_one_minute`: the
  constants, attempt 0 and `u32::MAX`.
- `failure::given_a_first_failure_...`: `record` returns `retry_in` zero, no
  erasure measurement and `unrecoverable` false.
- `log::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes`
  and `log::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both`:
  `problemEscalated` and `erasureOverdueAlerting` as written in
  `health_evaluate.go` (checked in Go).
- `failure_table` and `log_table`: 2,816 levels, 15 whole records, 51 delays
  and 5 runs, all from Go. Three Go attempts below zero are compared with
  attempt 0, and one above `u32::MAX` with `u32::MAX`; Go gives each pair the
  same delay.
- `steps::*`: the four step names, from Go's constants.
- **Not from Go, from `MAPPING.md`:** `ReaderErrorCause` displays its text
  and is a `std::error::Error` with no source; the `Clone`, `Eq`, `Hash`,
  `Copy`, `Send`, `Sync` and `Debug` bounds and field-by-field equality in
  `public_api.rs` (rows `postgresstore.ReaderError`, `ReaderError.Err error`
  and `postgresstore.ReaderStep`, all "proposed").

## One thing the tests cannot show

`MAPPING.md` now has a row, for the founder, saying that Go's `At.Sub(Since)`
uses the monotonic clock readings of times from `time.Now()` and the Rust
`at - since` is wall-clock only. No Go test of this slice's files exercises
it (their times come from `time.Date`), so no ported test is missing or
weakened by it. It is a difference in behaviour that no test on either side
holds, and it is open until the founder decides the row.

## Owed by the slices that add the reader, the erasure loop and health

So that their reviews have it:

1. The 19 database tests listed in the four tables above, in full.
2. Both agreement tests as agreement tests (Health row): for each of the 18
   inputs, the attempt is logged at Error exactly when the health evaluation
   at the attempt's time reports `reader_failing` (reader and checkpoint
   steps) or `erasure_overdue` (erase step).
3. From the database tests, what no value in this slice can show: `retry_in`
   is set from the problem's back-off count on the reported error (1 s, 2 s;
   1 s again after progress); `retry_in` is one minute for the erase step;
   an unrecoverable failure is reported once, with `unrecoverable` true,
   `retry_in` zero and attempt 1; the SQLSTATE of the driver's error reaches
   `ReaderErrorCause.sqlstate` (25006, 55P03, 42501, 42P01 in the Go tests).
