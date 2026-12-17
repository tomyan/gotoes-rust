//! The problems, the sources of `writes_refused`, a stopped reader and the
//! store's lifecycle, as the evaluation reports them. Go:
//! `health_inputs.go` and `health_evaluate.go`'s rules, and the health
//! half of `health_log_agreement_internal_test.go`.

use std::time::Duration;

use gotoes::{HealthCondition, HealthState};

use super::{
    FIRST, at, conditions, failure, just_before, only_reason, reason, started_inputs, state_at,
    summary,
};
use crate::health::evaluate::evaluate_health;
use crate::health::inputs::{HealthInputs, Phase, ProblemKind, Tracked, WriteSource, problem_of};
use crate::reader_failure::golden_tests::NOT_DUE;
use crate::reader_failure_log::READER_ERROR_ESCALATION;
use crate::{LogLevel, ReaderStep};

const ESCALATION: Duration = READER_ERROR_ESCALATION;

// Go: problemOf (reader_error_class.go).
#[test]
fn given_a_step_then_its_problem_is_checkpoint_erasure_or_delivery() {
    assert_eq!(problem_of(ReaderStep::Read), ProblemKind::Delivery);
    assert_eq!(problem_of(ReaderStep::Fill), ProblemKind::Delivery);
    assert_eq!(problem_of(ReaderStep::Checkpoint), ProblemKind::Checkpoint);
    assert_eq!(problem_of(ReaderStep::Erase(NOT_DUE)), ProblemKind::Erasure);
}

// Go: evaluateHealth before Start (section 6, question 4).
#[test]
fn given_a_store_not_started_then_it_is_failed_since_it_was_built() {
    let inputs = HealthInputs::new(at(Duration::ZERO));
    let before = evaluate_health(&inputs, at(Duration::from_secs(9)));
    let detail = "Start has not succeeded; live queries return an error";
    let not_started = reason(HealthCondition::NotStarted, at(Duration::ZERO), detail);
    assert_eq!(
        summary(&before),
        (HealthState::Failed, FIRST, vec![not_started])
    );
}

// Go: evaluateHealth after Close (section 6, question 4).
#[test]
fn given_a_store_closed_then_it_is_failed_since_it_was_closed() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.phase = Phase::Closed;
    inputs.closed_at = Some(at(Duration::from_secs(5)));
    let after = evaluate_health(&inputs, at(Duration::from_secs(9)));
    let detail = "Close was called; live queries return an error";
    let closed = reason(HealthCondition::Closed, at(Duration::from_secs(5)), detail);
    let since = at(Duration::from_secs(5)).wall;
    assert_eq!(summary(&after), (HealthState::Failed, since, vec![closed]));
}

// Go: recordFailure: a problem's detail is its first failure's, and a
// later attempt changes nothing; `reader_failing` holds once it has lasted
// five minutes, since it began.
#[test]
fn given_a_problem_then_reader_failing_holds_from_five_minutes_with_its_first_failure() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let began = at(Duration::ZERO);
    let first = failure(ReaderStep::Checkpoint, "checkpoint failed", began, began);
    let later = failure(
        ReaderStep::Checkpoint,
        "again",
        began,
        at(Duration::from_mins(1)),
    );
    let recorded = (inputs.record_failure(&first), inputs.record_failure(&later));
    assert_eq!(recorded, (true, false), "a later attempt changes nothing");
    assert_eq!(state_at(&inputs, just_before(ESCALATION)), HealthState::Ok);
    let one = evaluate_health(&inputs, at(ESCALATION));
    let detail = "checkpoint: first failure at step checkpoint: checkpoint failed";
    let failing = reason(HealthCondition::ReaderFailing, began, detail);
    assert_eq!(
        summary(&one),
        (HealthState::Degraded, at(ESCALATION).wall, vec![failing])
    );
}

// Go: readerFailing: both problems are named, delivery first, since the
// earlier of the two.
#[test]
fn given_both_reader_problems_then_reader_failing_names_each_since_the_earlier() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let (checkpoint_since, delivery_since) = (at(Duration::ZERO), at(Duration::from_mins(4)));
    inputs.record_failure(&failure(
        ReaderStep::Checkpoint,
        "checkpoint failed",
        checkpoint_since,
        checkpoint_since,
    ));
    inputs.record_failure(&failure(
        ReaderStep::Read,
        "read failed",
        delivery_since,
        delivery_since,
    ));
    let now = at(Duration::from_mins(4) + ESCALATION);
    let both = evaluate_health(&inputs, now);
    let detail = "delivery: first failure at step read: read failed; checkpoint: first failure at step checkpoint: checkpoint failed";
    let failing = reason(HealthCondition::ReaderFailing, checkpoint_since, detail);
    assert_eq!(
        summary(&both),
        (HealthState::Degraded, now.wall, vec![failing])
    );
}

/// The sources of `writes_refused` that are set, in order.
fn sources(inputs: &HealthInputs) -> Vec<WriteSource> {
    inputs.refusals.keys().copied().collect()
}

/// Sets `source` with a refusal's detail.
fn refuse(inputs: &mut HealthInputs, source: WriteSource) {
    inputs.record_refusal(source, "SQLSTATE 25006".to_owned(), at(Duration::ZERO));
}

// Go: endProblem(problemDelivery): the advance that succeeds clears the
// delivery problem and the fill source, and nothing else.
#[test]
fn given_the_delivery_problem_ended_then_it_and_the_fill_source_clear() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_failure(&failure(
        ReaderStep::Fill,
        "refused",
        at(Duration::ZERO),
        at(Duration::ZERO),
    ));
    refuse(&mut inputs, WriteSource::Fill);
    refuse(&mut inputs, WriteSource::Checkpoint);
    let ended = [
        inputs.end_problem(ProblemKind::Erasure),
        inputs.end_problem(ProblemKind::Delivery),
        inputs.end_problem(ProblemKind::Delivery),
    ];
    assert_eq!(ended, [false, true, false]);
    assert_eq!(
        (inputs.delivery.is_none(), sources(&inputs)),
        (true, vec![WriteSource::Checkpoint])
    );
    refuse(&mut inputs, WriteSource::Fill);
    assert!(
        inputs.end_problem(ProblemKind::Delivery),
        "the fill source alone"
    );
}

// Go: endProblem(problemCheckpoint): a check that finds none due or
// records one clears the checkpoint problem and the checkpoint source.
#[test]
fn given_the_checkpoint_problem_ended_then_it_and_the_checkpoint_source_clear() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    refuse(&mut inputs, WriteSource::Checkpoint);
    refuse(&mut inputs, WriteSource::Fill);
    let ended = [
        inputs.end_problem(ProblemKind::Checkpoint),
        inputs.end_problem(ProblemKind::Checkpoint),
    ];
    assert_eq!(
        (ended, sources(&inputs)),
        ([true, false], vec![WriteSource::Fill])
    );
    inputs.record_failure(&failure(
        ReaderStep::Checkpoint,
        "failed",
        at(Duration::ZERO),
        at(Duration::ZERO),
    ));
    assert!(
        inputs.end_problem(ProblemKind::Checkpoint),
        "its tracking alone"
    );
    assert!(inputs.checkpoint.is_none());
}

// Go: endProblem(problemErasure): a successful run clears erase and start
// and erasure_overdue, which slice E7 sets.
#[test]
fn given_the_erasure_problem_ended_then_erase_start_and_erasure_overdue_clear() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let tracked = |detail: &str| Tracked {
        since: at(Duration::ZERO),
        detail: detail.to_owned(),
    };
    inputs.erasure_overdue = Some(tracked("overdue"));
    assert_eq!(
        conditions(&evaluate_health(&inputs, at(Duration::ZERO))),
        [HealthCondition::ErasureOverdue]
    );
    assert!(inputs.end_problem(ProblemKind::Erasure));
    assert!(inputs.erasure_overdue.is_none());
    for source in [WriteSource::Start, WriteSource::Erase] {
        inputs.record_refusal(source, "SQLSTATE 25006".to_owned(), at(Duration::ZERO));
        assert!(
            inputs.end_problem(ProblemKind::Erasure),
            "{source:?} clears"
        );
        assert!(inputs.refusals.is_empty());
    }
    inputs.record_refusal(
        WriteSource::Fill,
        "SQLSTATE 25006".to_owned(),
        at(Duration::ZERO),
    );
    assert!(
        !inputs.end_problem(ProblemKind::Erasure),
        "fill is not erasure's"
    );
}

// Go: writeAccepted: a write the server accepted clears start; a
// checkpoint clears checkpoint too, and a fill only start.
#[test]
fn given_a_write_accepted_then_start_clears_and_a_checkpoint_clears_its_own_source() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let refuse = |inputs: &mut HealthInputs, source| {
        inputs.record_refusal(source, "SQLSTATE 25006".to_owned(), at(Duration::ZERO));
    };
    refuse(&mut inputs, WriteSource::Fill);
    refuse(&mut inputs, WriteSource::Checkpoint);
    assert!(
        !inputs.write_accepted(WriteSource::Fill),
        "no start source to clear"
    );
    assert!(inputs.write_accepted(WriteSource::Checkpoint));
    assert_eq!(
        inputs.refusals.keys().copied().collect::<Vec<_>>(),
        [WriteSource::Fill]
    );
    refuse(&mut inputs, WriteSource::Start);
    assert!(inputs.write_accepted(WriteSource::Fill));
    assert_eq!(
        inputs.refusals.keys().copied().collect::<Vec<_>>(),
        [WriteSource::Fill]
    );
    refuse(&mut inputs, WriteSource::Start);
    assert!(
        inputs.write_accepted(WriteSource::Checkpoint),
        "start alone"
    );
    assert!(!inputs.write_accepted(WriteSource::Checkpoint));
}

// Go: recordRefusal and writesRefused: a source keeps its first time and
// detail; the reason is since the oldest, naming each in Go's order.
#[test]
fn given_refused_sources_then_writes_refused_names_each_in_order_since_the_oldest() {
    let mut inputs = HealthInputs::new(at(Duration::ZERO));
    inputs.begin(
        Some("primary: connection is read-only at Start".to_owned()),
        at(Duration::from_secs(3)),
    );
    assert!(inputs.record_refusal(
        WriteSource::Checkpoint,
        "SQLSTATE 42501".to_owned(),
        at(Duration::from_secs(1))
    ));
    assert!(!inputs.record_refusal(
        WriteSource::Checkpoint,
        "later".to_owned(),
        at(Duration::from_secs(9))
    ));
    assert!(inputs.record_refusal(
        WriteSource::Fill,
        "SQLSTATE 25006".to_owned(),
        at(Duration::from_secs(2))
    ));
    let health = evaluate_health(&inputs, at(Duration::from_secs(10)));
    let reason = only_reason(&health);
    assert_eq!(reason.condition, HealthCondition::WritesRefused);
    assert_eq!(reason.since, at(Duration::from_secs(1)).wall);
    assert_eq!(
        reason.detail,
        "refused at: start (primary: connection is read-only at Start), fill (SQLSTATE 25006), checkpoint (SQLSTATE 42501)"
    );
}

// Go: stop and evaluateHealth: a stopped reader is Failed with
// reader_stopped beside the other conditions, and its problems are no
// longer reported failing; a second stop changes nothing.
#[test]
fn given_the_reader_stopped_then_it_is_failed_and_its_problems_are_no_longer_failing() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_failure(&failure(
        ReaderStep::Read,
        "failed",
        at(Duration::ZERO),
        at(Duration::ZERO),
    ));
    inputs.record_refusal(
        WriteSource::Fill,
        "SQLSTATE 25006".to_owned(),
        at(Duration::ZERO),
    );
    assert!(inputs.stop("the reader stopped".to_owned(), at(Duration::from_secs(1))));
    assert!(!inputs.stop("again".to_owned(), at(Duration::from_secs(2))));
    let health = evaluate_health(&inputs, at(ESCALATION * 2));
    assert_eq!(health.state, HealthState::Failed);
    assert_eq!(
        conditions(&health),
        [
            HealthCondition::ReaderStopped,
            HealthCondition::WritesRefused
        ]
    );
    assert_eq!(health.reasons[0].detail, "the reader stopped");
    assert_eq!(health.reasons[0].since, at(Duration::from_secs(1)).wall);
}

// Go: TestHealthAndDefaultLog_GivenTheSameReaderProblemAttempt_ThenReaderFailingHoldsExactlyWhenTheAttemptIsLoggedAtError,
// its health half: `reader_failing` holds at the attempt's time exactly
// when the attempt's log level is Error.
#[test]
fn given_the_same_reader_problem_attempt_then_reader_failing_holds_exactly_when_it_is_logged_at_error()
 {
    for step in [ReaderStep::Read, ReaderStep::Fill, ReaderStep::Checkpoint] {
        let lasted = [
            Duration::ZERO,
            ESCALATION.saturating_sub(Duration::from_nanos(1)),
            ESCALATION,
            2 * ESCALATION,
        ];
        for lasted in lasted {
            let attempt = failure(step, "failed", at(Duration::ZERO), at(lasted));
            let mut inputs = started_inputs(at(Duration::ZERO));
            inputs.record_failure(&attempt);
            let health = evaluate_health(&inputs, at(lasted));
            let reported = conditions(&health).contains(&HealthCondition::ReaderFailing);
            let at_error = attempt.log_level() == LogLevel::Error;
            assert_eq!(at_error, reported, "{step} after {lasted:?}: {health:?}");
        }
    }
}

// Go: readerFailing: since the earlier problem, whichever it is; here the
// delivery problem begins first.
#[test]
fn given_the_delivery_problem_first_then_reader_failing_is_since_the_delivery_problem() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    let (delivery_since, checkpoint_since) = (at(Duration::ZERO), at(Duration::from_mins(2)));
    inputs.record_failure(&failure(
        ReaderStep::Read,
        "read failed",
        delivery_since,
        delivery_since,
    ));
    inputs.record_failure(&failure(
        ReaderStep::Checkpoint,
        "checkpoint failed",
        checkpoint_since,
        checkpoint_since,
    ));
    let both = evaluate_health(&inputs, at(Duration::from_mins(2) + ESCALATION));
    let reason = only_reason(&both);
    assert_eq!(
        (reason.condition, reason.since),
        (HealthCondition::ReaderFailing, FIRST)
    );
}
