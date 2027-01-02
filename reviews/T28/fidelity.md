Commit: 9648c14de2e227bb53e7556511b925a3957f0253
Verdict: pass

# Confirm pass at 9648c14de2e227bb53e7556511b925a3957f0253

Since 5f9835c, the only commit outside `reviews/` is 9648c14d. It adds test
cases and removes none:

- `gotoes-postgres/src/erasure_overdue/tests.rs`,
  `given_times_then_they_are_written_in_go_s_rfc3339_layout`, gets a new case:
  `2027-01-01 09:30:15 -00:30` gives `2027-01-01T09:30:15-00:30`. Go 8fb72a1's
  `time.RFC3339` writes this: `appendFormatRFC3339` writes `-` for a negative
  offset in minutes, then the hours as two digits, then the minutes. The case
  uses the same `assert_eq!` as the other cases.
- `gotoes-sqlite/src/health/tests.rs`,
  `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`,
  gets two new cases. One second before the event becomes erasable
  (`MARGIN - 1 s`), the age is zero. 500 ms after it becomes erasable, the age
  is 500 ms. Go's `erasureOverdue` gives the same results: zero when no
  expiry is before `erasableBefore`, otherwise `erasableBefore.Sub(oldest)`
  to the nanosecond. The existing cases and their assertions are unchanged.

I ran the commit in a scratch worktree with its own target directory,
since removed. The gotoes-sqlite lib tests pass (297), and so do
gotoes-postgres's `erasure_overdue::tests` (5). Nothing is missing or
weakened, and the new cases agree with Go. Verdict: pass.

# Earlier review, at 5f9835c67246fdedf0eb787ecbcf1e45edf14b45

# Slice T28: fidelity review

Base: 736ad5a2a4c62262bc67e60e9e6331f9d556bfda. Go reference: gotoesdev/gotoes
at 8fb72a1.

## Method

- I read the diff from the base to the commit, and the Go test files
  `postgresstore/reader_error_test.go`, `health_erasure_test.go`,
  `health_log_agreement_internal_test.go` and
  `health_tracker_internal_test.go`, together with the Go sources of the
  texts (`describeErasureOverdue` in `health_details.go`,
  `erasureOverdueAlerting` in `health_evaluate.go`, `erasureOverdueAlert` in
  `shared_reader_erasure.go`).
- I built both the base and the commit in scratch worktrees, each with its
  own `CARGO_TARGET_DIR`, and compared the `--list` of lib tests for
  `gotoes-sqlite`, `gotoes-postgres` and `gotoes-durableobject`. The worktrees
  have since been removed.
- At the commit I ran the lib tests of `gotoes-sqlite` (297 passed) and
  `gotoes-durableobject` (113 passed), and the non-live tests of
  `gotoes-postgres` filtered to `erasure_overdue`, `health::tests::erasure_tests`
  and `reader_failure_log` (all passed). The live PostgreSQL tests need
  nextest's database, and T28 does not change their assertions.

## What changed in the test lists (base to commit)

| Crate | Removed | Added |
|---|---|---|
| gotoes-sqlite | `health::tests::rule_tests::given_a_failed_run_then_it_alerts_only_when_...`; `health::tests::text_tests::{given_durations_..., given_times_..._rfc3339_layout, given_two_ages_...}`; `unusable::tests::{2}` | `erasure_overdue::tests::{the same 4, plus given_no_age_then_the_detail_names_since_when_the_runs_have_failed}`; `unusable::tests::shared::{the same 2}`; `health::tests::given_a_due_expiry_that_is_not_a_time_...` |
| gotoes-postgres | `health::tests::erasure_tests::given_durations_then_they_are_written_as_go_writes_them_rounded_to_the_second` | `erasure_overdue::tests::{5 tests, among them the same duration test with its 8 cases}` |
| gotoes-durableobject | `unusable::tests::{2}` | `unusable::tests::shared::{the same 2}`; `alarm::calls_tests::given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call` |

Every test that was removed comes back with the same cases and the same
comparison. `gotoes-postgres/src/erasure_overdue.rs` declares its tests with a
nested `#[path]`, so both `gotoes-postgres` and `gotoes-sqlite` compile and run
`erasure_overdue/tests.rs`, as the lists show. The moved rule test now also
asserts `ERASURE_OVERDUE_ALERT == 1 h`, which is Go's `time.Hour`.

## Go tests and their status

### `postgresstore/reader_error_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestReaderRetryDelay_DoublesFromOneSecondToAMinute` (7 cases) | ported | `gotoes-postgres` `reader_problem::tests::given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute` (untouched) |
| `TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_ThenItLogsAtWarnNamingTheFailure` | ported | `reader_failure_log::tests::given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure` (untouched) |
| `TestDefaultOnReaderError_GivenACheckpointFailure_ThenItSaysLiveReadsGoOn` | ported | `reader_failure_log::tests::given_a_checkpoint_failure_then_it_says_live_reads_go_on` (untouched) |
| `TestDefaultOnReaderError_GivenAReadFailure_ThenItSaysLiveReadsWait` | ported | `reader_failure_log::tests::given_a_read_failure_then_it_says_live_reads_wait` (untouched) |
| `TestDefaultOnReaderError_GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError` | ported | `reader_failure_log::tests::given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error` (untouched) |
| `TestDefaultOnReaderError_GivenAnUnrecoverableFailure_ThenItLogsAtErrorThatTheReaderStopped` | ported | `reader_failure_log::tests::given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped` (untouched) |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`: all 8 cases (the log level, PostgreSQL) | ported | `reader_failure_log::tests::given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue` (only an import changed) |
| the same test, the rule on plain values, all 8 cases (`no row due`, `due for the threshold, twice`, `over the threshold, first time`, `over ..., previous run under it`, `under ..., previous run over it`, `over the threshold, twice`, `unknown, failing for the threshold`, `unknown, failing for over the threshold`) | ported (moved) | `erasure_overdue::tests::given_a_failed_run_then_it_alerts_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue`, which runs in both `gotoes-postgres` and `gotoes-sqlite`. It was in `gotoes-sqlite`'s `rule_tests.rs`: the same 6 measured cases and 2 unknown cases, the same `assert_eq!` and `assert!`, and one added assertion. |
| the same test on the SQLite store's runs: `over the threshold, twice` / `first time`, `unknown, failing for (over) the threshold` | ported | `gotoes-sqlite` `health::tests::given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept`, `given_runs_that_cannot_measure_then_erasure_overdue_is_set_once_they_have_failed_over_an_hour` (untouched) |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge` | ported | `reader_failure_log::tests::given_a_failed_erasure_run_then_it_names_the_overdue_age` (untouched) |

### `postgresstore/health_erasure_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds` | ported | PostgreSQL: `database_tests::live_tests::erasure_tests::health_tests::given_erasure_refused_for_want_of_delete_...` (untouched). SQLite: `health::tests::given_two_failed_runs_each_over_an_hour_overdue_...` and `given_erasure_overdue_when_a_run_succeeds_then_it_clears_at_that_run` (untouched). |
| the detail text this test checks (`overdue by 1h5...`), `describeErasureOverdue` | ported | `erasure_overdue::tests::given_two_ages_then_the_detail_names_each_in_its_place` (moved from `gotoes-sqlite` `text_tests.rs` with the same input and the same `assert_eq!`; it now also runs in `gotoes-postgres`); `gotoes-postgres` `health::tests::erasure_tests::given_two_runs_of_different_ages_...`, `given_an_unknown_age_...` and `given_a_since_in_another_offset_...` (untouched); new in the shared file: `given_no_age_then_the_detail_names_since_when_the_runs_have_failed` |
| `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds` | ported | PostgreSQL: `live_tests::erasure_tests::health_tests::given_erasure_overdue_when_another_store_erases_...` (untouched). SQLite: `health::tests::given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run` (untouched). |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenAnErasureRunSucceedsLater_ThenWritesRefusedNoLongerNamesStart` | ported | `live_tests::erasure_tests::health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears` (untouched). It does not apply to SQLite, which has no `writes_refused` (MAPPING Area Q, trait row). |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart`, 3 cases | ported | `live_tests::health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_...` (gap fill); `live_tests::erasure_tests::health_tests::given_a_store_read_only_at_start_when_its_reader_records_a_checkpoint_later_...` (checkpoint); `..._when_a_historical_reads_fill_that_does_not_wait_is_accepted_...` (historical fill) (all untouched) |

### `postgresstore/health_log_agreement_internal_test.go`

| Go test / case | Status | Rust test |
|---|---|---|
| `TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError` (3 steps x 4 durations) | ported | `reader_failure_log::tests::given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation` (log half) and `health::tests::input_tests::given_the_same_reader_problem_attempt_then_reader_failing_holds_exactly_when_it_is_logged_at_error` (health half) (untouched) |
| `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError`, 6 cases | ported | `reader_failure_log::tests::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds` and `health::tests::erasure_tests::given_the_same_failed_erasure_run_then_erasure_overdue_holds_exactly_when_it_is_logged_at_error` (imports changed only). Both now reach the rule through the shared `erasure_overdue::alerting`, the same function the PostgreSQL log level and health use. |

### `postgresstore/health_tracker_internal_test.go`

| Go test | Status | Rust test |
|---|---|---|
| `TestHealthTracker_GivenAProblemThatReachesItsThresholdWithNoFurtherAttempt_ThenTheTimerPublishesReaderFailing` | ported | `health::tests::tracker_tests::given_a_problem_that_reaches_its_threshold_with_no_further_attempt_...` (untouched) |
| `TestHealthTracker_GivenCloseBeforeStart_WhenStartFollows_ThenHealthStaysClosedAndASecondCloseDoesNothing` | ported | `health::tests::tracker_tests::given_close_before_start_when_start_follows_...` (untouched) |
| `TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_ThenReasonsAreOrderedByConditionAndReaderFailingIsSinceTheEarlierProblem` | ported | `health::tests::erasure_tests::given_both_reader_problems_and_erasure_overdue_then_reasons_are_ordered_by_condition` (untouched) |
| `TestSharedReaderFail_WhenAStreamWakesOnTheFailure_ThenHealthIsAlreadyFailed` | ported | `shared_reader::tests::given_the_reader_fails_then_its_failure_is_kept_and_recorded_before_the_streams_are_woken` (untouched) |

### Go's duration and RFC 3339 layouts (`d.Round(time.Second).String()`, `time.RFC3339`, used by `describeErasureOverdue`)

| Cases | Status | Rust test |
|---|---|---|
| Duration, 8 cases (`0s`, 499 ms, 500 ms, `45s`, `1m5s`, 3 599.6 s, `1h55m0s`, `26h0m7s`) | ported (de-duplicated) | `erasure_overdue::tests::given_durations_then_they_are_written_as_go_writes_them_rounded_to_the_second`, in both crates. It replaces the identical copies in `gotoes-postgres` `erasure_tests.rs` and `gotoes-sqlite` `text_tests.rs`, with the same 8 cases and the same `assert_eq!`. |
| RFC 3339, 4 cases (UTC with a dropped fraction, `+02:00`, `-05:30`, year 1) | ported (moved) | `erasure_overdue::tests::given_times_then_they_are_written_in_go_s_rfc3339_layout`, in both crates. It was only in `gotoes-sqlite` `text_tests.rs`, so `gotoes-postgres` now runs these cases as well. |

## Other moved tests (no Go counterpart; checked for loss)

- `UnusableDatabase` texts: the 10 cases and the no-source test were in both
  stores' `unusable/tests.rs`. They are now one file,
  `gotoes-sqlite/src/common/unusable_tests.rs`, which each crate compiles. The
  table name comes from `table!(events)`, which gives `events` in the SQLite
  crate and `gotoes_events` in the Durable Object crate, the same literals as
  before. Nothing was lost.
- Row cases: `gotoes-sqlite` `row_tests.rs` still asserts `got == detail` for
  `WRONG_TYPE` and `got.contains(detail)` for `NOT_WRITTEN_BY_THE_STORE`.
  `WRONG_TYPE` grew from 8 cases to 9: it gained the Worker's
  `SET expires_seconds = 1.5`. The test Worker keeps its two workerd
  differences in `ON_WORKERD`, and checks that each one is a shared case.
  Every other case has the same comparison as before: the whole detail for
  the wrong type, a part of it for a row the store did not write.
- The Durable Object tests' `COLUMNS` now comes from `row::COLUMNS`, which
  holds the same 17 names in the same order.
- `listener_deadline_tests.rs`: the two waits now use `polled`, whose
  deadline is `REPORTED`, the same deadline as before. The assertions are
  the same.
- `scripted/tests.rs`: the local `now` helper was replaced with
  `gotoes_testkit::ready_now`. The assertions are the same.

## Rust tests with no Go test behind them

- `gotoes-sqlite` `health::tests::given_a_due_expiry_that_is_not_a_time_when_the_age_is_measured_then_it_is_a_storage_error_naming_it`
  asserts the `Storage` detail `the earliest expiry is not a time: ...`. Go
  has no SQLite store. The text is the one the Durable Object store already
  gave for its alarm (shared now as `common::sql::earliest_expiry`, factoring
  finding 191), and it fits the store's "a stored expiry that is not a time
  is Storage" rows. This is a port-only test and does not contradict Go.
- `gotoes-durableobject` `alarm::calls_tests::given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call`
  tests the DO4 A14 clamp, under founder decision 116 (MAPPING Area O,
  `run_alarm`). Go has no Durable Object store. This is a port-only test and
  does not contradict Go.

Neither asserts anything that a Go test or Go source contradicts.

## Result

No Go test or table case is missing or weakened. Every test removed in T28
comes back, unchanged or with more cases, in a file that both stores it
applies to compile. Verdict: pass.
