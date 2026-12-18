//! The erasure half of the health inputs: `erasure_overdue`, its detail,
//! and how a run's success or failure moves it. Go:
//! `health_log_agreement_internal_test.go`'s erasure test,
//! `health_tracker_internal_test.go`'s erasure test and `recordErasureRun`
//! (`health_inputs.go`).

use std::time::Duration;

use gotoes::HealthCondition::{ErasureOverdue as Overdue, ReaderFailing, WritesRefused};

use super::super::details::{erasure_overdue, go_seconds};
use super::super::evaluate::evaluate_health;
use super::super::inputs::{ProblemKind, WriteSource};
use super::{FIRST, at, conditions, failure, started_inputs};
use crate::reader_failure_log::ERASURE_OVERDUE_ALERT;
use crate::{ErasureOverdue, ErasureReport, LogLevel, ReaderFailure, ReaderStep};

const HOUR: Duration = Duration::from_hours(1);

/// A failed erasure run whose problem began at `FIRST` and which ended
/// `lasted` later, with the measurements given.
fn run(
    overdue: ErasureOverdue,
    previous: Option<ErasureOverdue>,
    lasted: Duration,
) -> ReaderFailure {
    let step = ReaderStep::Erase(ErasureReport { overdue, previous });
    let mut run = failure(step, "refused", at(Duration::ZERO), at(lasted));
    run.next = crate::Next::RetryIn(Duration::from_mins(1));
    run
}

// Go: TestHealthAndDefaultLog_GivenTheSameFailedErasureRun_ThenErasureOverdueHoldsExactlyWhenTheRunIsLoggedAtError
#[test]
fn given_the_same_failed_erasure_run_then_erasure_overdue_holds_exactly_when_it_is_logged_at_error()
{
    let over = ERASURE_OVERDUE_ALERT + Duration::from_nanos(1);
    let minute = Duration::from_mins(1);
    let by = ErasureOverdue::By;
    let cases = [
        (
            "first run over the alert",
            by(2 * HOUR),
            None,
            Duration::ZERO,
        ),
        ("two runs over the alert", by(over), Some(by(over)), minute),
        ("two runs at the alert", by(HOUR), Some(by(HOUR)), minute),
        (
            "this run under, the previous over",
            by(minute),
            Some(by(2 * HOUR)),
            minute,
        ),
        (
            "unknown, failing an hour",
            ErasureOverdue::Unknown,
            None,
            HOUR,
        ),
        (
            "unknown, failing over an hour",
            ErasureOverdue::Unknown,
            None,
            over,
        ),
    ];
    for (name, overdue, previous, lasted) in cases {
        agree(name, &run(overdue, previous, lasted), lasted);
    }
}

/// Checks that `failed` is logged at Error exactly when the evaluation
/// `lasted` after the problem began reports `erasure_overdue`. Go:
/// `requireLogAndHealthAgree`.
fn agree(name: &str, failed: &ReaderFailure, lasted: Duration) {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_failure(failed);
    let health = evaluate_health(&inputs, at(lasted));
    let reported = conditions(&health).contains(&Overdue);
    let at_error = failed.log_level() == LogLevel::Error;
    assert_eq!(at_error, reported, "{name}: {health:?}");
}

// Go: TestHealthTracker_GivenBothReaderProblemsAndErasureOverdue_ThenReasonsAreOrderedByConditionAndReaderFailingIsSinceTheEarlierProblem,
// on the inputs the tracker evaluates.
#[test]
fn given_both_reader_problems_and_erasure_overdue_then_reasons_are_ordered_by_condition() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let (earlier, later) = (at(Duration::ZERO), at(Duration::from_mins(4)));
    let now = Duration::from_mins(10);
    inputs.record_failure(&failure(
        ReaderStep::Checkpoint,
        "checkpoint failed",
        earlier,
        earlier,
    ));
    inputs.record_failure(&failure(ReaderStep::Read, "read failed", later, later));
    let mut erasure = run(
        ErasureOverdue::By(2 * HOUR),
        Some(ErasureOverdue::By(2 * HOUR)),
        now,
    );
    erasure.since = later.wall;
    erasure.since_instant = later.monotonic;
    inputs.record_failure(&erasure);

    let health = evaluate_health(&inputs, at(now));

    assert_eq!(conditions(&health), [Overdue, ReaderFailing]);
    assert_eq!(health.reasons[0].since, later.wall);
    assert_eq!(health.reasons[1].since, FIRST);
    assert_eq!(
        health.reasons[1].detail,
        "delivery: first failure at step read: read failed; checkpoint: first failure at step checkpoint: checkpoint failed"
    );
}

// Go: recordErasureRun: set by an alerting run, kept with its first
// detail by the next alerting one, cleared by one that is not.
#[test]
fn given_alerting_runs_then_a_run_that_is_not_then_erasure_overdue_is_set_once_and_cleared() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let two_hours = Some(ErasureOverdue::By(2 * HOUR));

    let first = inputs.record_failure(&run(
        ErasureOverdue::By(2 * HOUR),
        two_hours,
        Duration::ZERO,
    ));
    let detail = inputs.erasure_overdue.clone().map(|tracked| tracked.detail);
    let again = inputs.record_failure(&run(ErasureOverdue::By(3 * HOUR), two_hours, HOUR));
    let kept = inputs.erasure_overdue.clone().map(|tracked| tracked.detail);
    let not_due = inputs.record_failure(&run(ErasureOverdue::NotDue, two_hours, HOUR));

    assert_eq!((first, again, not_due), (true, false, true));
    assert_eq!(kept, detail);
    assert_eq!(
        detail.as_deref(),
        Some(
            "the oldest row due for erasure was overdue by 2h0m0s at a failed run, and by 2h0m0s at the failed run before it"
        )
    );
    assert_eq!(inputs.erasure_overdue, None);
}

// Go: endProblem(problemErasure): a successful run clears
// `erasure_overdue` and the erase and start sources of `writes_refused`.
#[test]
fn given_erasure_overdue_and_refusals_when_a_run_succeeds_then_all_three_clear() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.begin(
        Some("primary: connection is read-only at Start".to_owned()),
        at(Duration::ZERO),
    );
    let two_hours = Some(ErasureOverdue::By(2 * HOUR));
    inputs.record_failure(&run(
        ErasureOverdue::By(2 * HOUR),
        two_hours,
        Duration::ZERO,
    ));
    inputs.record_refusal(
        WriteSource::Erase,
        "SQLSTATE 42501".to_owned(),
        at(Duration::ZERO),
    );
    let before = evaluate_health(&inputs, at(Duration::ZERO));
    assert_eq!(conditions(&before), [Overdue, WritesRefused]);

    let changed = inputs.end_problem(ProblemKind::Erasure);

    assert!(changed);
    assert!(
        evaluate_health(&inputs, at(Duration::ZERO))
            .reasons
            .is_empty()
    );
    assert!(
        !inputs.end_problem(ProblemKind::Erasure),
        "nothing left to clear"
    );
}

// Go: describeErasureOverdue, when the age could not be measured: since
// when runs have failed, as `time.RFC3339` writes it.
#[test]
fn given_an_unknown_age_then_the_detail_names_since_when_runs_have_failed() {
    let failed = run(ErasureOverdue::Unknown, None, HOUR);

    assert_eq!(
        erasure_overdue(&failed),
        "the oldest row due for erasure could not be measured, and erasure runs have failed since 2026-10-16T12:00:00Z"
    );
}

// Go: `d.Round(time.Second).String()`: halves away from zero, and the
// larger units only when they are not zero.
#[test]
fn given_durations_then_they_are_written_as_go_writes_them_rounded_to_the_second() {
    let cases = [
        (Duration::ZERO, "0s"),
        (Duration::from_millis(499), "0s"),
        (Duration::from_millis(500), "1s"),
        (Duration::from_secs(45), "45s"),
        (Duration::from_secs(65), "1m5s"),
        (Duration::from_millis(3_599_600), "1h0m0s"),
        (Duration::from_mins(115), "1h55m0s"),
        (Duration::from_hours(26) + Duration::from_secs(7), "26h0m7s"),
    ];
    for (duration, text) in cases {
        assert_eq!(go_seconds(duration), text, "{duration:?}");
    }
}

// Go: describeErasureOverdue writes this run's age, then the run's before
// it; runs a minute apart measure ages a minute apart.
#[test]
fn given_two_runs_of_different_ages_then_the_detail_names_each_in_its_place() {
    let failed = run(
        ErasureOverdue::By(2 * HOUR),
        Some(ErasureOverdue::By(Duration::from_mins(90))),
        HOUR,
    );

    assert_eq!(
        erasure_overdue(&failed),
        "the oldest row due for erasure was overdue by 2h0m0s at a failed run, and by 1h30m0s at the failed run before it"
    );
}

// Go: `since.Format(time.RFC3339)` writes the time in its own offset, as
// `+09:00` or `-05:30`, and UTC as `Z`.
#[test]
fn given_a_since_in_another_offset_then_the_detail_writes_that_offset() {
    let cases = [
        ((9, 0), "2026-10-16T21:00:00+09:00"),
        ((-5, -30), "2026-10-16T06:30:00-05:30"),
    ];
    for ((hours, minutes), text) in cases {
        let offset = time::UtcOffset::from_hms(hours, minutes, 0).expect("an offset");
        let mut failed = run(ErasureOverdue::Unknown, None, HOUR);
        failed.since = FIRST.to_offset(offset);

        let detail = erasure_overdue(&failed);

        assert!(detail.ends_with(&format!("since {text}")), "{detail}");
    }
}
