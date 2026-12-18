//! The default log's levels when the wall clock is set during a problem,
//! and its watermark of none (slice I5b; founder decisions 25 and 29).

use std::time::Duration;

use super::record::{LogValue, default_log_record};
use super::{NONE, SECOND, SINCE, attribute, failed_for, failed_run};
use crate::reader_failure::golden_tests::instant_of;
use crate::reader_failure_log::{
    LogLevel, READER_ERROR_ESCALATION, default_log_level, erasure_overdue_alerting,
};
use crate::{Next, ReaderFailure};

// Founder decision 29: Go's `At.Sub(Since)` uses the monotonic readings
// Go's times carry, so a wall clock set during a problem does not change
// the level. No Go test sets the clock; this is the rule Go's time package
// gives.
#[test]
fn given_a_wall_clock_set_back_or_forward_during_a_problem_then_the_level_follows_the_monotonic_age()
 {
    let six_minutes = READER_ERROR_ESCALATION + 60 * SECOND;
    let one_minute = 60 * SECOND;
    // Set back an hour: the wall times say the attempt ended before the
    // problem began; six minutes passed.
    let set_back = ReaderFailure {
        at: SINCE - Duration::from_hours(1),
        at_instant: instant_of(SINCE) + six_minutes,
        ..failed_for(Duration::ZERO)
    };
    // Set forward an hour: the wall times say an hour passed; one minute
    // did.
    let set_forward = ReaderFailure {
        at: SINCE + Duration::from_hours(1),
        at_instant: instant_of(SINCE) + one_minute,
        ..failed_for(Duration::ZERO)
    };

    assert_eq!(set_back.age(), six_minutes);
    assert_eq!(default_log_level(&set_back), LogLevel::Error);
    assert_eq!(default_log_record(&set_back).level, LogLevel::Error);
    assert_eq!(set_forward.age(), one_minute);
    assert_eq!(default_log_level(&set_forward), LogLevel::Warn);
    assert_eq!(
        attribute(&default_log_record(&set_back), "since"),
        LogValue::Time(SINCE),
        "the record shows the wall-clock time"
    );
}

// Founder decision 29, for erasureOverdueAlerting's unknown age: the time
// the runs have been failing is measured on the monotonic clock.
#[test]
fn given_an_unknown_overdue_age_and_a_wall_clock_set_forward_then_the_alert_follows_the_monotonic_age()
 {
    let run = failed_run(NONE, NONE, true, 60 * SECOND);
    let set_forward = ReaderFailure {
        at: SINCE + Duration::from_hours(3),
        ..run.clone()
    };
    let failing_two_hours = ReaderFailure {
        at_instant: run.since_instant + Duration::from_hours(2),
        ..run
    };

    assert!(!erasure_overdue_alerting(&set_forward));
    assert_eq!(default_log_level(&set_forward), LogLevel::Warn);
    assert!(erasure_overdue_alerting(&failing_two_hours));
    assert_eq!(default_log_level(&failing_two_hours), LogLevel::Error);
}

// No Go test: Go writes the watermark 0 for a reader that covers no
// sequence, which is `None` here (decision 25, slice I5b).
#[test]
fn given_no_watermark_then_the_record_writes_gos_zero() {
    let stopped = ReaderFailure {
        watermark: None,
        next: Next::Stopped,
        ..failed_for(Duration::ZERO)
    };
    let retried = ReaderFailure {
        watermark: None,
        ..failed_for(Duration::ZERO)
    };
    let watermark_of =
        |failure: &ReaderFailure| attribute(&default_log_record(failure), "watermark");

    assert_eq!(watermark_of(&stopped), LogValue::Int(0));
    assert_eq!(watermark_of(&retried), LogValue::Int(0));
    assert_eq!(watermark_of(&failed_for(Duration::ZERO)), LogValue::Int(7));
}
