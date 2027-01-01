//! The default handler's record, ported from Go's
//! `postgresstore/reader_error_test.go` and from the logging half of
//! `postgresstore/health_log_agreement_internal_test.go`. Go's tests read
//! the text its logger wrote (`table=events`); these read the record's
//! level, message and attributes.

use std::num::NonZeroU32;
use std::time::Duration;

use time::OffsetDateTime;
use time::macros::datetime;

use record::{LogRecord, LogValue, default_log_record};

use crate::erasure_overdue::ERASURE_OVERDUE_ALERT;
use crate::reader_failure::golden_tests::{NOT_DUE, cause, instant_of, watermark};
use crate::reader_failure_log::{
    READER_ERROR_ESCALATION, default_log_level, erasure_overdue_alerting, problem_escalated,
};
use crate::table_name::tests::table_name;
use crate::{ErasureOverdue, ErasureReport, LogLevel, Next, ReaderFailure, ReaderStep};

const SECOND: Duration = Duration::from_secs(1);
const NANOSECOND: Duration = Duration::from_nanos(1);
const SINCE: OffsetDateTime = datetime!(2026-10-13 12:00:00 UTC);

/// `duration` shortened by `by`.
fn less(duration: Duration, by: Duration) -> Duration {
    duration
        .checked_sub(by)
        .expect("the first duration is the longer")
}

/// Go's `failedFor`: a recoverable failure whose problem started `lasted`
/// before this attempt. Go's helper leaves `Step` empty, which this type
/// cannot hold; the default handler treats the empty step as it treats
/// `read`, so the step here is `Read`.
fn failed_for(lasted: Duration) -> ReaderFailure {
    ReaderFailure {
        table: table_name("events"),
        cause: cause("fill gap at sequence 8: refused"),
        watermark: watermark(7),
        since: SINCE,
        at: SINCE + lasted,
        attempt: NonZeroU32::new(4).expect("not zero"),
        step: ReaderStep::Read,
        next: Next::RetryIn(8 * SECOND),
        since_instant: instant_of(SINCE),
        at_instant: instant_of(SINCE + lasted),
    }
}

/// The value of the record's one attribute named `key`.
fn attribute(record: &LogRecord, key: &str) -> LogValue {
    let mut values = record
        .attributes
        .iter()
        .filter(|(name, _)| *name == key)
        .map(|(_, value)| value.clone());
    let value = values
        .next()
        .unwrap_or_else(|| panic!("no attribute {key}"));
    assert!(values.next().is_none(), "two attributes {key}");
    value
}

fn text(value: &str) -> LogValue {
    LogValue::Text(value.to_owned())
}

// Go: TestDefaultOnReaderError_GivenAProblemYoungerThanTheThreshold_ThenItLogsAtWarnNamingTheFailure
#[test]
fn given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure() {
    let record = default_log_record(&failed_for(less(READER_ERROR_ESCALATION, SECOND)));

    assert_eq!(record.level, LogLevel::Warn);
    assert_eq!(attribute(&record, "table"), text("events"));
    assert_eq!(attribute(&record, "watermark"), LogValue::Int(7));
    assert_eq!(attribute(&record, "attempt"), LogValue::Int(4));
    assert_eq!(
        attribute(&record, "retry_in"),
        LogValue::Duration(8 * SECOND)
    );
    assert_eq!(attribute(&record, "since"), LogValue::Time(SINCE));
    assert_eq!(
        attribute(&record, "error"),
        LogValue::Error("fill gap at sequence 8: refused".to_owned())
    );
}

// Go: logReaderError logs `"error", readerError.Err`, which slog writes as
// the error's text, in each of its three records. A cause with a SQLSTATE
// is checked in `database_tests::reader_error_tests`, which can make one.
#[test]
fn given_a_cause_then_the_error_attribute_is_its_text_in_every_record() {
    let retried = ReaderFailure {
        cause: cause("erase expired quotes: permission denied"),
        ..failed_for(SECOND)
    };
    let stopped = ReaderFailure {
        next: Next::Stopped,
        ..retried.clone()
    };
    let run = ReaderFailure {
        step: ReaderStep::Erase(NOT_DUE),
        ..retried.clone()
    };

    for reader_error in [retried, stopped, run] {
        let record = default_log_record(&reader_error);
        assert_eq!(
            attribute(&record, "error"),
            LogValue::Error("erase expired quotes: permission denied".to_owned())
        );
    }
}

// Go: logErasureError logs `"retry_in", readerError.RetryIn`, whatever it
// holds; the erasure loop sets a minute.
#[test]
fn given_a_failed_erasure_run_with_another_delay_then_retry_in_is_that_delay() {
    let run = ReaderFailure {
        step: ReaderStep::Erase(NOT_DUE),
        next: Next::RetryIn(90 * SECOND),
        ..failed_for(SECOND)
    };

    let record = default_log_record(&run);

    assert_eq!(
        attribute(&record, "retry_in"),
        LogValue::Duration(90 * SECOND)
    );
}

// Go: TestDefaultOnReaderError_GivenACheckpointFailure_ThenItSaysLiveReadsGoOn
#[test]
fn given_a_checkpoint_failure_then_it_says_live_reads_go_on() {
    let reader_error = ReaderFailure {
        step: ReaderStep::Checkpoint,
        ..failed_for(SECOND)
    };

    let record = default_log_record(&reader_error);

    assert!(record.message.contains(
        "could not load the persisted watermark or record its checkpoint; live reads go on"
    ));
    assert_eq!(
        attribute(&record, "step"),
        LogValue::Step(ReaderStep::Checkpoint)
    );
}

// Go: TestDefaultOnReaderError_GivenAReadFailure_ThenItSaysLiveReadsWait
#[test]
fn given_a_read_failure_then_it_says_live_reads_wait() {
    let reader_error = ReaderFailure {
        step: ReaderStep::Fill,
        ..failed_for(SECOND)
    };

    let record = default_log_record(&reader_error);

    assert!(
        record
            .message
            .contains("could not advance the watermark; live reads wait")
    );
    assert_eq!(attribute(&record, "step"), LogValue::Step(ReaderStep::Fill));
}

// Go: TestDefaultOnReaderError_GivenAProblemThatHasLastedTheThreshold_ThenItLogsAtError
#[test]
fn given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error() {
    let record = default_log_record(&failed_for(READER_ERROR_ESCALATION));

    assert_eq!(record.level, LogLevel::Error);
    assert_eq!(attribute(&record, "table"), text("events"));
}

// Go: TestDefaultOnReaderError_GivenAnUnrecoverableFailure_ThenItLogsAtErrorThatTheReaderStopped
#[test]
fn given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped() {
    let reader_error = ReaderFailure {
        next: Next::Stopped,
        ..failed_for(Duration::ZERO)
    };

    let record = default_log_record(&reader_error);

    assert_eq!(record.level, LogLevel::Error);
    assert!(record.message.contains("shared reader stopped"));
    assert_eq!(attribute(&record, "table"), text("events"));
}

/// What Go's duration field holds, as a measurement: zero is none due.
fn measured(age: Duration) -> ErasureOverdue {
    if age.is_zero() {
        ErasureOverdue::NotDue
    } else {
        ErasureOverdue::By(age)
    }
}

/// A failed erasure run, as the Go table test builds one from Go's three
/// fields: `unknown` for an age that could not be measured, and a previous
/// age of zero for no previous run.
fn failed_run(
    overdue: Duration,
    previous: Duration,
    unknown: bool,
    lasted: Duration,
) -> ReaderFailure {
    let report = ErasureReport {
        overdue: if unknown {
            ErasureOverdue::Unknown
        } else {
            measured(overdue)
        },
        previous: (!previous.is_zero()).then(|| measured(previous)),
    };
    ReaderFailure {
        step: ReaderStep::Erase(report),
        next: Next::RetryIn(60 * SECOND),
        ..failed_for(lasted)
    }
}

const NONE: Duration = Duration::ZERO;
const ALERT: Duration = ERASURE_OVERDUE_ALERT;
const TWO_HOURS: Duration = Duration::from_hours(2);
const WARN: LogLevel = LogLevel::Warn;
const ERROR: LogLevel = LogLevel::Error;

/// What Go's table test checks of every case's record besides its level.
fn assert_names_the_run(record: &LogRecord, name: &str) {
    assert!(
        record.message.contains("could not erase expired events"),
        "{name}"
    );
    assert_eq!(attribute(record, "table"), text("events"), "{name}");
    assert!(
        matches!(
            attribute(record, "step"),
            LogValue::Step(ReaderStep::Erase(_))
        ),
        "{name}"
    );
    assert_eq!(attribute(record, "attempt"), LogValue::Int(4), "{name}");
    assert_eq!(
        attribute(record, "retry_in"),
        LogValue::Duration(60 * SECOND),
        "{name}"
    );
}

// Go: TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue
#[test]
fn given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue()
 {
    let over = ALERT + SECOND;
    // Overdue, previous overdue, unknown, lasted, level; Go's name above.
    let cases = [
        // no row due
        (NONE, NONE, false, TWO_HOURS, WARN),
        // due for the threshold, twice
        (ALERT, ALERT, false, NONE, WARN),
        // over the threshold, first time
        (over, NONE, false, NONE, WARN),
        // over the threshold, previous run under it
        (over, ALERT, false, NONE, WARN),
        // under the threshold, previous run over it
        (ALERT, over, false, NONE, WARN),
        // over the threshold, twice
        (over, over, false, NONE, ERROR),
        // unknown, failing for the threshold
        (NONE, over, true, ALERT, WARN),
        // unknown, failing for over the threshold
        (NONE, NONE, true, over, ERROR),
    ];
    for case in cases {
        let (overdue, previous, unknown, lasted, level) = case;
        let record = default_log_record(&failed_run(overdue, previous, unknown, lasted));

        assert_eq!(record.level, level, "{case:?}");
        assert_names_the_run(&record, &format!("{case:?}"));
    }
}

// Go: TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItNamesTheOverdueAge
#[test]
fn given_a_failed_erasure_run_then_it_names_the_overdue_age() {
    let ninety_minutes = 90 * 60 * SECOND;
    let known = failed_run(ninety_minutes, Duration::ZERO, false, Duration::ZERO);
    let unknown = failed_run(Duration::ZERO, Duration::ZERO, true, Duration::ZERO);

    let (logged_known, logged_unknown) = (default_log_record(&known), default_log_record(&unknown));

    assert_eq!(
        attribute(&logged_known, "overdue"),
        LogValue::Duration(ninety_minutes)
    );
    assert_eq!(attribute(&logged_unknown, "overdue"), text("unknown"));
}

const AGREEMENT_SINCE: OffsetDateTime = datetime!(2026-10-15 12:00:00 UTC);

/// The fields the Go agreement tests give every attempt.
fn agreement(reader_error: &ReaderFailure, cause: &str, lasted: Duration) -> ReaderFailure {
    ReaderFailure {
        table: table_name("agreement_events"),
        cause: self::cause(cause),
        watermark: None,
        since: AGREEMENT_SINCE,
        at: AGREEMENT_SINCE + lasted,
        attempt: NonZeroU32::new(2).expect("not zero"),
        since_instant: instant_of(AGREEMENT_SINCE),
        at_instant: instant_of(AGREEMENT_SINCE + lasted),
        ..reader_error.clone()
    }
}

// Go: TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError.
// The Go test checks that the log and the health evaluation agree; the
// evaluation is not ported yet, so this checks the logged level of the
// same inputs against the rule both use (problemEscalated).
#[test]
fn given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation()
 {
    let lasted = [
        (Duration::ZERO, LogLevel::Warn),
        (less(READER_ERROR_ESCALATION, NANOSECOND), LogLevel::Warn),
        (READER_ERROR_ESCALATION, LogLevel::Error),
        (2 * READER_ERROR_ESCALATION, LogLevel::Error),
    ];
    for step in [ReaderStep::Read, ReaderStep::Fill, ReaderStep::Checkpoint] {
        for (lasted, level) in lasted {
            let attempt = ReaderFailure {
                next: Next::RetryIn(SECOND),
                step,
                ..failed_for(lasted)
            };
            let reader_error = agreement(&attempt, "failed", lasted);

            assert_eq!(default_log_level(&reader_error), level, "{step} {lasted:?}");
            assert_eq!(
                default_log_record(&reader_error).level,
                level,
                "{step} {lasted:?}"
            );
            let escalated = problem_escalated(reader_error.since_instant, reader_error.at_instant);
            assert_eq!(escalated, level == LogLevel::Error, "{step} {lasted:?}");
        }
    }
}

// Go: TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError.
// As above: the logged level of the Go test's inputs, against the rule
// both sides use (erasureOverdueAlerting).
#[test]
fn given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds() {
    let over = ALERT + NANOSECOND;
    let minute = 60 * SECOND;
    // Overdue, previous overdue, unknown, lasted, level; Go's name above.
    let cases = [
        // first run over the alert
        (TWO_HOURS, NONE, false, NONE, WARN),
        // two runs over the alert
        (over, over, false, minute, ERROR),
        // two runs at the alert
        (ALERT, ALERT, false, minute, WARN),
        // this run under, the previous over
        (minute, TWO_HOURS, false, minute, WARN),
        // unknown, failing an hour
        (NONE, NONE, true, ALERT, WARN),
        // unknown, failing over an hour
        (NONE, NONE, true, over, ERROR),
    ];
    for case in cases {
        let (overdue, previous, unknown, lasted, level) = case;
        let run = failed_run(overdue, previous, unknown, lasted);
        let reader_error = agreement(&run, "refused", lasted);
        let alerting = erasure_overdue_alerting(&reader_error);

        assert_eq!(default_log_level(&reader_error), level, "{case:?}");
        assert_eq!(default_log_record(&reader_error).level, level, "{case:?}");
        assert_eq!(alerting, level == ERROR, "{case:?}");
    }
}

// Go: problemEscalated (health_evaluate.go) is `at.Sub(since) >= readerErrorEscalation`.
#[test]
fn given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes() {
    assert_eq!(READER_ERROR_ESCALATION, 5 * 60 * SECOND);
    let since = instant_of(SINCE);
    let just_under = since + less(READER_ERROR_ESCALATION, NANOSECOND);
    assert!(!problem_escalated(since, since));
    assert!(!problem_escalated(since, just_under));
    assert!(problem_escalated(since, since + READER_ERROR_ESCALATION));
    assert!(problem_escalated(
        since,
        since + READER_ERROR_ESCALATION + NANOSECOND
    ));
    // Readings taken out of order count as no time, as Go's negative
    // duration is below the escalation.
    assert!(!problem_escalated(since + READER_ERROR_ESCALATION, since));
}

// Go: erasureOverdueAlerting (health_evaluate.go). When the age is unknown
// the measurements are not read, and when it is known the time the runs
// have been failing is not read.
#[test]
fn given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both() {
    assert_eq!(ERASURE_OVERDUE_ALERT, 60 * 60 * SECOND);
    let over = ERASURE_OVERDUE_ALERT + NANOSECOND;
    let unknown_with_measurements_over = failed_run(over, over, true, ERASURE_OVERDUE_ALERT);
    assert!(!erasure_overdue_alerting(&unknown_with_measurements_over));
    let unknown_with_no_measurement = failed_run(Duration::ZERO, Duration::ZERO, true, over);
    assert!(erasure_overdue_alerting(&unknown_with_no_measurement));
    let known_under_failing_for_long = failed_run(ERASURE_OVERDUE_ALERT, over, false, 2 * over);
    assert!(!erasure_overdue_alerting(&known_under_failing_for_long));
    let known_over_from_the_first_instant = failed_run(over, over, false, Duration::ZERO);
    assert!(erasure_overdue_alerting(&known_over_from_the_first_instant));
}

// Go: erasureOverdueAlerting reads Go's erasure fields, which are zero and
// false for every other step, so it is false for them whatever the time
// failing; here those steps have no measurement.
#[test]
fn given_a_step_other_than_erase_then_the_overdue_rule_does_not_hold() {
    for step in [ReaderStep::Read, ReaderStep::Fill, ReaderStep::Checkpoint] {
        let failing_long = ReaderFailure {
            step,
            ..failed_for(10 * ERASURE_OVERDUE_ALERT)
        };
        assert!(!erasure_overdue_alerting(&failing_long), "{step}");
    }
}

// Go: logErasureError writes ErasureOverduePrevious, which is zero for a
// first run, for a previous run that found none due and for one that
// could not measure.
#[test]
fn given_a_failed_erasure_run_then_the_previous_age_is_written_as_go_writes_its_field() {
    let hour = ERASURE_OVERDUE_ALERT;
    let previous = [
        (None, Duration::ZERO),
        (Some(ErasureOverdue::NotDue), Duration::ZERO),
        (Some(ErasureOverdue::Unknown), Duration::ZERO),
        (Some(ErasureOverdue::By(TWO_HOURS)), TWO_HOURS),
    ];
    for (measured, written) in previous {
        let report = ErasureReport {
            overdue: ErasureOverdue::By(TWO_HOURS),
            previous: measured,
        };
        let run = ReaderFailure {
            step: ReaderStep::Erase(report),
            ..failed_for(Duration::ZERO)
        };

        let record = default_log_record(&run);

        let level = if written > hour { ERROR } else { WARN };
        assert_eq!(
            attribute(&record, "previous_overdue"),
            LogValue::Duration(written),
            "{measured:?}"
        );
        assert_eq!(record.level, level, "{measured:?}");
        assert_eq!(
            erasure_overdue_alerting(&run),
            level == ERROR,
            "{measured:?}"
        );
    }
}

// Go: logReaderError checks Unrecoverable before the step, so a stopped
// reader is logged as stopped whatever its step, the erase step included,
// which Go never stops on.
#[test]
fn given_a_stopped_erase_step_then_it_is_logged_as_the_reader_stopped() {
    let run = ReaderFailure {
        next: Next::Stopped,
        ..failed_run(Duration::ZERO, Duration::ZERO, false, Duration::ZERO)
    };

    let record = default_log_record(&run);

    assert_eq!(record.level, ERROR);
    assert!(record.message.contains("shared reader stopped"));
    let keys: Vec<&str> = record.attributes.iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, ["table", "watermark", "error"]);
}

mod clock_tests;
pub(crate) mod record;
