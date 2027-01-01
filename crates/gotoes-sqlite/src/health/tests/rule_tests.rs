//! The rule of `erasure_overdue` on the erasure health alone: which
//! measurements a failed run hands the rule, and when the condition is
//! set and cleared. Go: `recordErasureRun` (`health_inputs.go`) and
//! `health_erasure_test.go`. The rule's own bounds are tested beside it,
//! in `gotoes-postgres/src/erasure_overdue/tests.rs`.

use std::time::Duration;

use gotoes::{Clock, HealthState};
use gotoes_testkit::ManualClock;

use super::super::ErasureHealth;

const HOUR: Duration = Duration::from_hours(1);

// Go's `lastOverdue` is the age a run measured, zero when it could not
// measure: an unmeasured run between two over the threshold makes the
// next run's previous age zero.
#[test]
fn given_an_unmeasured_run_between_two_over_an_hour_then_the_next_run_does_not_alert() {
    let clock = ManualClock::default();
    let mut erasure = ErasureHealth::default();

    erasure.failed(Some(2 * HOUR), clock.now(), clock.instant());
    erasure.failed(None, clock.now(), clock.instant());
    erasure.failed(Some(2 * HOUR), clock.now(), clock.instant());

    assert_eq!(erasure.health().state, HealthState::Ok);
}

// Go: `recordErasureRun` (`health_inputs.go`) clears the condition at a
// failed run for which the rule no longer holds, and `since` moves at that
// run.
#[test]
fn given_erasure_overdue_when_a_failed_run_measures_under_an_hour_then_it_clears_at_that_run() {
    let clock = ManualClock::default();
    let mut erasure = ErasureHealth::default();
    erasure.failed(Some(2 * HOUR), clock.now(), clock.instant());
    erasure.failed(Some(2 * HOUR), clock.now(), clock.instant());
    assert_eq!(erasure.health().state, HealthState::Degraded);
    clock.advance(Duration::from_mins(1));

    erasure.failed(Some(Duration::from_mins(59)), clock.now(), clock.instant());

    let health = erasure.health();
    assert_eq!(health.state, HealthState::Ok);
    assert!(health.reasons.is_empty());
    assert_eq!(health.since, clock.now());
}

// Go: `recordErasureRun` sets the condition once: a later alerting run
// changes neither the state's `since` nor the detail.
#[test]
fn given_erasure_overdue_when_another_run_alerts_then_nothing_changes() {
    let clock = ManualClock::default();
    let mut erasure = ErasureHealth::default();
    erasure.failed(Some(2 * HOUR), clock.now(), clock.instant());
    erasure.failed(Some(3 * HOUR), clock.now(), clock.instant());
    let set = erasure.health();
    clock.advance(Duration::from_mins(1));

    erasure.failed(Some(4 * HOUR), clock.now(), clock.instant());

    assert_eq!(erasure.health(), set);
}
