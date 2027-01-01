Commit: ed7379cbb9ab9584dfda5b85c8ad9900475cbe22
Verdict: pass

## Confirm pass at ed7379cb

Confirm review of slice SQ3 at ed7379cb, against the first-round findings below (made at 35867c73). Go reference: /home/user/gotoes at 8fb72a1. In a scratch worktree with its own target directory (CARGO_BUILD_JOBS=4, under a timeout), `cargo test -p gotoes-sqlite` passed: 293 unit tests plus the integration binaries, with the health tests at 17/17. I then built the three one-line variants of `crates/gotoes-sqlite/src/health.rs` from the first round again, and now one test fails under each of them. The worktree and target directory are removed.

### Earlier findings

1. **Resolved.** `rule_tests::given_a_failed_run_then_it_alerts_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue` runs all eight cases of Go's `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` under Go's names, with Go's inputs (`over` = alert + 1s, `under` = alert) and Go's expected levels. That includes "no row due" (0, 0, lasted 2h, does not alert). The variant `Some(age) if age.is_zero() => lasted > ERASURE_OVERDUE_ALERT` now fails this test.
2. **Resolved.** The same test has "due for the threshold, twice" (1h, 1h, lasted 0, does not alert). The variant that alerts at exactly 1h on both sides now fails it. This also covers `health_log_agreement_internal_test.go`'s "two runs at the alert".
3. **Resolved.** `health/tests.rs` `given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run` sets the condition on a file store with two failed runs. It then deletes the row, has a second connection hold the write lock, and checks that the next run clears the condition, with `Ok` and `since` at that run. Under the variant `(false, true) if overdue != Some(Duration::ZERO) => self.clear(at)` this test fails. That shows the run does fail and the clear happens on the failed-run path: had the run succeeded, the variant would still have cleared the condition and the test would have passed. It follows Go's `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_...`. The "refusal holds" half stays not applicable (no `writes_refused`, trait row). The run waits out the 1 s busy timeout, so the test takes about 1 s; the suite stays well under its 30 s limit.
4. **Recorded.** `TIDY.md` "2027-01-01, slice SQ3" item 10 records that the two `close` tests follow the proposal in item 3(c), not Go, for the founder. The new `given_erasure_overdue_then_a_clone_reports_it_and_its_close_clears_it_for_all` follows the same proposal, together with the trait row's statement that every handle is the same store. So it too stands only if the founder accepts 3(c). This is not a finding of this review.
5. **Resolved.** The three Go test names now cited in `crates/gotoes-sqlite/src/health/` (`TestDefaultOnReaderError_GivenAFailedErasureRun_...`, `TestHealth_GivenErasureRefusedForWantOfDelete_...`, `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_...`) each exist at 8fb72a1. The case names in `rule_tests.rs` and `health/tests.rs` match Go's. `health.rs` now puts `erasureOverdueAlerting` in `health_evaluate.go`. No cite of `TestErasureOverdueAlerting`, `TestHealthErasureOverdue` or `reader_error.go` remains in `gotoes-sqlite`, `gotoes-durableobject` or `gotoes-localstore`.

### New at this commit

`given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero` also checks that, with two events due, the age is the oldest's (Go's `min(erasure_expires_at)`). This has Go support. No new finding. Every Go test and case in the first-round table is now ported, or not applicable under a MAPPING.md row; none is missing or weakened.

## First round at 35867c73 (kept for the record)

Commit: 35867c732d658dcdebdb04f1844e34513c56621b
Verdict: fail

Fidelity review of slice SQ3 (the SQLite store reports failed erasure runs through `health`), commit 35867c73, base f07c0e33. Go reference: /home/user/gotoes at 8fb72a1 (`postgresstore`). I read the Rust tests in `crates/gotoes-sqlite/src/health/tests.rs`, `health/tests/rule_tests.rs` and `health/tests/text_tests.rs`, and compared them with `crates/gotoes-postgres/src/health/tests/erasure_tests.rs`. I ran `cargo test -p gotoes-sqlite --lib health` in a scratch worktree with its own target directory: 16 passed. I also built three one-line variants of `crates/gotoes-sqlite/src/health.rs` there, and each of them passed all 16 tests (see findings 1 to 3). The worktree has been removed.

What is not applicable, and the rows that say so: the SQLite store has no reader failure handler and no default log, and `writes_refused` and `reader_failing` do not apply to it (MAPPING.md, Area Q, the `EventStore ... HealthReporter for SqliteStore` trait row, last sentence). `HealthReporter` has only `health()`, and the SQLite store has no health change handler (the PostgreSQL store's `with_health_change_handler` row, Area E, has no SQLite counterpart), so a test that checks Go's `changes.states()` is checked here through `Health::since`. The oldest-due measure has no persisted watermark: the same trait row defines it as the earliest expiry before `erasable_before(now)`.

## Table of Go tests

### `postgresstore/reader_error_test.go`: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`

The log text (`could not erase expired events`, `attempt=4`, `retry_in=1m0s`) is not applicable, because there is no default log (trait row). The level each case checks is the `erasureOverdueAlerting` rule, which the store's `alerting` carries:

| Case | Inputs (overdue, previous, unknown, lasted) | Status |
|---|---|---|
| no row due | 0, 0, no, 2h gives Warn | **missing** (finding 1) |
| due for the threshold, twice | 1h, 1h, no, 0 gives Warn | **missing** (finding 2) |
| over the threshold, first time | 1h+1s, 0, no, 0 gives Warn | ported: `rule_tests::given_measured_ages_then_both_must_be_over_an_hour`, row (HOUR+SECOND, ZERO) |
| over the threshold, previous run under it | 1h+1s, 1h gives Warn | ported: same test, row (HOUR+SECOND, HOUR) |
| under the threshold, previous run over it | 1h, 1h+1s gives Warn | ported: same test, row (HOUR, HOUR+SECOND) |
| over the threshold, twice | 1h+1s, 1h+1s gives Error | ported: same test, row (HOUR+SECOND, HOUR+SECOND); at store level `given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept` |
| unknown, failing for the threshold | unknown, previous 1h+1s, lasted 1h gives Warn | ported: `rule_tests::given_an_unmeasured_age_then_the_problem_must_have_lasted_over_an_hour`, first assertion; at store level `given_runs_that_cannot_measure_then_erasure_overdue_is_set_once_they_have_failed_over_an_hour` ("at exactly one hour") |
| unknown, failing for over the threshold | unknown, 0, lasted 1h+1s gives Error | ported: same two tests |

### `postgresstore/reader_error_test.go`: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge`

Not applicable. It checks only the log fields `overdue=1h30m0s` and `overdue=unknown`, and the store has no default log (trait row). The detail's text for both forms is checked through `health`: `text_tests::given_two_ages_then_the_detail_names_each_in_its_place` and the store tests' exact details.

### `postgresstore/health_erasure_test.go`

| Go test | Status |
|---|---|
| `overdueAfterTwoRefusedRuns` (helper). Part one: the first refused run gives `writes_refused` with detail `refused at: erase (SQLSTATE 42501)` | not applicable: `writes_refused` does not apply (trait row) |
| `overdueAfterTwoRefusedRuns`. Part two: the second run gives `erasure_overdue`, with `since` at the first failed run and a detail naming the overdue age | ported: `given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept` (exact detail, `since` = first run, state change at the second) |
| `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds` | ported for `erasure_overdue`: `given_erasure_overdue_when_a_run_succeeds_then_it_clears_at_that_run`. The state sequence's first `Degraded` is `writes_refused`, which is not applicable (trait row) |
| `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds` | **weakened** (finding 3); the "refusal holds" half is not applicable (no `writes_refused`) |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenAnErasureRunSucceedsLater_ThenWritesRefusedNoLongerNamesStart` | not applicable: `writes_refused` and its start source (trait row) |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart` (3 cases: a gap fill, a watermark checkpoint, a historical read's gap fill) | not applicable: `writes_refused`, the shared reader, gap fills and checkpoints (trait row) |

### Other Go tests of the same behaviour

The caller did not list these. They cover `erasureOverdue` and `recordErasureRun`, so I checked them too.

| Go test | Status |
|---|---|
| `erasure_overdue_test.go` `TestErasureRun_GivenAFailedRunThenASuccessfulOne_ThenNothingIsLoggedAtError` | not applicable as a log check (no default log). Its health analogue, a failed run and then a successful one giving no condition, is held by `given_a_run_that_succeeds_between_failed_runs_then_the_next_failed_run_starts_a_new_problem` |
| `erasure_overdue_test.go` `TestErasureRun_GivenErasureFailsAndTheOldestDueRowExpiredTwoHoursAgo_ThenTheSecondFailedRunIsLoggedAtError` | ported: the measured age, zero previous at the first run, and the first run's age as the second run's previous, all through the exact detail in `given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept` (`1h2m0s` ... `1h1m0s`); the measure itself in `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero` |
| `erasure_overdue_test.go` `TestErasureRun_GivenABackfilledRowOverAnHourOverdueThatAWritableStoreErasesBetweenTwoFailedRuns_ThenNothingIsLoggedAtError` | ported at rule level: row (ZERO, HOUR+SECOND) gives false in `given_measured_ages_then_both_must_be_over_an_hour` |
| `erasure_overdue_test.go` `TestErasureRun_GivenAReadOnlyStoreWhoseRowsAWritableStoreErases_ThenNoRowIsOverdueAndNothingIsLoggedAtError` | "zero when nothing is due": ported, `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`. "The row above the persisted watermark is not counted": not applicable, since the measure has no watermark (trait row) |
| `health_log_agreement_internal_test.go` `TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_...` (6 cases) | The log-against-health agreement is not applicable (no default log). The rule cases: "first run over the alert", "this run under, the previous over", "two runs over the alert", "unknown, failing an hour" and "unknown, failing over an hour" are held by the rule tests above; "two runs at the alert" is **missing** (finding 2) |
| `health_tracker_internal_test.go` `TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_...` | not applicable: `reader_failing` and ordering between conditions (trait row; the store has one condition) |

## Findings

1. **Missing: Go's case "no row due" (overdue 0, previous 0, measured, failing for 2h, not alerting).** No Rust test passes a measured age of zero together with a problem that has lasted over an hour. The nearest, `!alerting(Some(HOUR + SECOND), Duration::ZERO, 10 * HOUR)`, uses a non-zero age. Variant that passes all 16 tests: in `alerting`, add `Some(age) if age.is_zero() => lasted > ERASURE_OVERDUE_ALERT,` before the `Some(age)` arm, which treats "nothing due" as "could not measure". Add a row such as `alerting(Some(Duration::ZERO), Duration::ZERO, 2 * HOUR) == false` to `rule_tests`.

2. **Missing: Go's case "due for the threshold, twice" (1h, 1h, not alerting),** which is also `health_log_agreement_internal_test.go`'s "two runs at the alert". The table in `given_measured_ages_then_both_must_be_over_an_hour` has each side at exactly one hour only with the other side over it. The PostgreSQL port has this case (`erasure_tests.rs`, "two runs at the alert"). Variant that passes all 16 tests: `... || (age == ERASURE_OVERDUE_ALERT && previous == ERASURE_OVERDUE_ALERT)`. Add `(HOUR, HOUR, false)` to the table.

3. **Weakened: `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_...`.** In Go, a failed run that measures nothing due (age zero) clears `erasure_overdue`. The Rust equivalent, `rule_tests::given_erasure_overdue_when_a_failed_run_measures_under_an_hour_then_it_clears_at_that_run`, clears with a measured age of 59 minutes, not zero, and calls the report directly, not through a store run. No test, at report or store level, makes a failed run that measures zero while the condition holds. (The PostgreSQL port does: `ErasureOverdue::NotDue` in `given_alerting_runs_then_a_run_that_is_not_then_erasure_overdue_is_set_once_and_cleared`.) Variant that passes all 16 tests: in `ErasureReport::failed`, `(false, true) if overdue != Some(Duration::ZERO) => self.clear(at),`. Add a zero-age failed run, for example at store level: set the condition, delete `quote-1` with the trigger dropped by another connection's raw SQL or an equivalent, restore the trigger, and then run and check `Ok` with `since` at that run.

4. **Rust behaviour that no Go test or source supports (recorded, not a failure of this review).** `given_erasure_overdue_when_the_store_is_closed_then_it_clears_at_close` and `given_a_failed_run_not_yet_alerting_when_the_store_is_closed_then_the_state_is_unchanged` check that `close` clears the condition at `close`'s time. Go stops tracking at `Close` and reports `Failed`/`closed` afterwards. The trait row sets out this behaviour as a departure, as a lead's proposal for the founder (`TIDY.md` "2027-01-01, slice SQ3" item 3(c)), so the tests follow an approved row, not Go. They stay valid only if the founder accepts that proposal. The other store tests all have Go support: a new problem after a success (Go resets `erasureProblem` on success); an unmeasured run making the next previous zero (Go's `erasureOverdue` returns 0 on error, and `lastOverdue = overdue`); the condition set once and kept (`recordErasureRun`).

5. **Citations (already known to the caller, confirmed).** The test comments cite `TestErasureOverdueAlerting` and `TestHealthErasureOverdue`, which do not exist at 8fb72a1. The tests they mean are `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` (`reader_error_test.go`) and the `TestHealth_...` tests in `health_erasure_test.go`. The case names quoted in `rule_tests.rs` ("both runs over the threshold alert", "exactly the threshold does not", and so on) are not Go's case names either; Go's are those listed in the first table. Also, the module comment of `crates/gotoes-sqlite/src/health.rs` puts `erasureOverdueAlerting` in `reader_error.go`; it is in `health_evaluate.go` (the caller's list gives it correctly).
