//! The rule of `erasure_overdue` on the report alone, at its bounds. Go:
//! `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`
//! (`postgresstore/reader_error_test.go`), whose level at Error is
//! `erasureOverdueAlerting` (`health_evaluate.go`), the rule that sets the
//! condition; and `health_erasure_test.go`.

use std::time::Duration;

use gotoes::{Clock, HealthState};
use gotoes_testkit::ManualClock;

use super::super::ErasureReport;
use crate::erasure_overdue::{ERASURE_OVERDUE_ALERT, alerting};

const HOUR: Duration = Duration::from_hours(1);

/// Go's cases of a run that measured an age, by name: this run's age, the
/// previous run's, how long the problem has lasted, and whether the run
/// alerts.
fn measured_cases() -> [(&'static str, Duration, Duration, Duration, bool); 6] {
    let (over, under) = (
        ERASURE_OVERDUE_ALERT + Duration::from_secs(1),
        ERASURE_OVERDUE_ALERT,
    );
    let zero = Duration::ZERO;
    [
        ("no row due", zero, zero, 2 * HOUR, false),
        ("due for the threshold, twice", under, under, zero, false),
        ("over the threshold, first time", over, zero, zero, false),
        (
            "over the threshold, previous run under it",
            over,
            under,
            zero,
            false,
        ),
        (
            "under the threshold, previous run over it",
            under,
            over,
            zero,
            false,
        ),
        ("over the threshold, twice", over, over, zero, true),
    ]
}

// Go: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`.
#[test]
fn given_a_failed_run_then_it_alerts_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue()
 {
    for (name, overdue, previous, lasted, alerts) in measured_cases() {
        assert_eq!(alerting(Some(overdue), previous, lasted), alerts, "{name}");
    }
    let over = ERASURE_OVERDUE_ALERT + Duration::from_secs(1);
    let threshold = ERASURE_OVERDUE_ALERT;
    assert!(
        !alerting(None, over, threshold),
        "unknown, failing for the threshold"
    );
    assert!(
        alerting(None, Duration::ZERO, over),
        "unknown, failing for over the threshold"
    );
}

// Go's `lastOverdue` is the age a run measured, zero when it could not
// measure: an unmeasured run between two over the threshold makes the
// next run's previous age zero.
#[test]
fn given_an_unmeasured_run_between_two_over_an_hour_then_the_next_run_does_not_alert() {
    let clock = ManualClock::default();
    let mut report = ErasureReport::default();

    report.failed(Some(2 * HOUR), clock.now(), clock.instant());
    report.failed(None, clock.now(), clock.instant());
    report.failed(Some(2 * HOUR), clock.now(), clock.instant());

    assert_eq!(report.health().state, HealthState::Ok);
}

// Go: `recordErasureRun` (`health_inputs.go`) clears the condition at a
// failed run for which the rule no longer holds, and `since` moves at that
// run.
#[test]
fn given_erasure_overdue_when_a_failed_run_measures_under_an_hour_then_it_clears_at_that_run() {
    let clock = ManualClock::default();
    let mut report = ErasureReport::default();
    report.failed(Some(2 * HOUR), clock.now(), clock.instant());
    report.failed(Some(2 * HOUR), clock.now(), clock.instant());
    assert_eq!(report.health().state, HealthState::Degraded);
    clock.advance(Duration::from_mins(1));

    report.failed(Some(Duration::from_mins(59)), clock.now(), clock.instant());

    let health = report.health();
    assert_eq!(health.state, HealthState::Ok);
    assert!(health.reasons.is_empty());
    assert_eq!(health.since, clock.now());
}

// Go: `recordErasureRun` sets the condition once: a later alerting run
// changes neither the state's `since` nor the detail.
#[test]
fn given_erasure_overdue_when_another_run_alerts_then_nothing_changes() {
    let clock = ManualClock::default();
    let mut report = ErasureReport::default();
    report.failed(Some(2 * HOUR), clock.now(), clock.instant());
    report.failed(Some(3 * HOUR), clock.now(), clock.instant());
    let set = report.health();
    clock.advance(Duration::from_mins(1));

    report.failed(Some(4 * HOUR), clock.now(), clock.instant());

    assert_eq!(report.health(), set);
}
