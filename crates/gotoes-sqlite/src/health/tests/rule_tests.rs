//! The rule of `erasure_overdue` on the report alone, at its bounds. Go:
//! `TestErasureOverdueAlerting` (`postgresstore/reader_error_test.go`),
//! whose cases the PostgreSQL store's port also runs
//! (`gotoes-postgres`, `health/tests/erasure_tests.rs`).

use std::time::Duration;

use gotoes::{Clock, HealthState};
use gotoes_testkit::ManualClock;

use super::super::{ErasureReport, alerting};

const HOUR: Duration = Duration::from_hours(1);
const SECOND: Duration = Duration::from_secs(1);

// Go: "both runs over the threshold alert", "only this run over it does
// not", "only the previous over it does not", and "exactly the threshold
// does not": the comparisons are strictly greater.
#[test]
fn given_measured_ages_then_both_must_be_over_an_hour() {
    let cases = [
        (HOUR + SECOND, HOUR + SECOND, true),
        (HOUR + SECOND, HOUR, false),
        (HOUR, HOUR + SECOND, false),
        (HOUR + SECOND, Duration::ZERO, false),
        (Duration::ZERO, HOUR + SECOND, false),
    ];
    for (overdue, previous, alerts) in cases {
        assert_eq!(
            alerting(Some(overdue), previous, Duration::ZERO),
            alerts,
            "{overdue:?} after {previous:?}"
        );
    }
}

// Go: an unknown age alerts when the problem has lasted over the
// threshold, whatever the previous run measured.
#[test]
fn given_an_unmeasured_age_then_the_problem_must_have_lasted_over_an_hour() {
    assert!(!alerting(None, HOUR + SECOND, HOUR));
    assert!(alerting(None, Duration::ZERO, HOUR + SECOND));
    // A measured age does not look at how long the problem has lasted.
    assert!(!alerting(Some(HOUR + SECOND), Duration::ZERO, 10 * HOUR));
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

// Go: `recordErasureRun` clears the condition at a failed run for which
// the rule no longer holds, and `since` moves at that run.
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

// The condition is set once: a later alerting run changes neither the
// state's `since` nor the detail.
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
