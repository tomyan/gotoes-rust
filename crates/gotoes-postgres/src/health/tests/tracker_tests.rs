//! The tracker. Go: `health_tracker_internal_test.go` and the tracker's
//! rules in `health.go` and `health_callback.go`.

use std::time::Duration;

use gotoes::{HealthCondition, HealthState};

use super::{FIRST, at, failure, just_before, only_reason, reason, summary};
use crate::ReaderStep;
use crate::health::HealthTracker;
use crate::health::inputs::{ProblemKind, WriteSource};
use crate::reader_failure_log::READER_ERROR_ESCALATION;

/// A started tracker built and started at `FIRST`.
fn started() -> HealthTracker {
    let tracker = HealthTracker::new(at(Duration::ZERO));
    let started = tracker
        .start(None, None, at(Duration::ZERO))
        .expect("starts");
    assert_eq!(
        started.delivered,
        Some(tracker.current()),
        "Ok is taken as known"
    );
    tracker
}

// Go: TestHealthTracker_GivenAProblemThatReachesItsThresholdWithNoFurtherAttempt_ThenTheTimerPublishesReaderFailing,
// the tracker's half: the next crossing is when the problem reaches five
// minutes, and an evaluation then publishes `reader_failing` since the
// problem began. The store's task that waits for the crossing is tested
// through the store.
#[test]
fn given_a_problem_that_reaches_its_threshold_with_no_further_attempt_then_the_crossing_publishes_reader_failing()
 {
    let tracker = started();
    let began = at(Duration::from_secs(1));
    tracker.problem_failed(
        &failure(ReaderStep::Read, "connection refused", began, began),
        began,
    );
    let crossing = at(Duration::from_secs(1) + READER_ERROR_ESCALATION);
    assert_eq!(
        tracker.next_crossing(began.monotonic),
        Some(crossing.monotonic)
    );
    tracker.evaluate_again(just_before(
        Duration::from_secs(1) + READER_ERROR_ESCALATION,
    ));
    assert_eq!(tracker.current().state, HealthState::Ok);
    tracker.evaluate_again(crossing);
    let detail = "delivery: first failure at step read: connection refused";
    let failing = reason(HealthCondition::ReaderFailing, began, detail);
    let published = (HealthState::Degraded, crossing.wall, vec![failing]);
    assert_eq!(summary(&tracker.current()), published);
    assert_eq!(tracker.next_crossing(crossing.monotonic), None);
}

// Go: TestHealthTracker_GivenCloseBeforeStart_WhenStartFollows_ThenHealthStaysClosedAndASecondCloseDoesNothing
#[test]
fn given_close_before_start_when_start_follows_then_health_stays_closed_and_a_second_close_does_nothing()
 {
    let tracker = HealthTracker::new(at(Duration::ZERO));
    tracker.close(at(Duration::from_secs(1)));
    let refused = Some("primary: connection is read-only at Start".to_owned());
    assert!(
        tracker
            .start(refused, None, at(Duration::from_secs(2)))
            .is_none()
    );
    tracker.close(at(Duration::from_secs(3)));
    let health = tracker.current();
    assert_eq!(health.state, HealthState::Failed);
    assert_eq!(only_reason(&health).condition, HealthCondition::Closed);
    assert_eq!(only_reason(&health).since, at(Duration::from_secs(1)).wall);
    assert_eq!(
        tracker.undelivered(None),
        None,
        "nothing is handed on after close"
    );
}

// Go: update: inputs before start change nothing.
#[test]
fn given_a_tracker_not_started_then_inputs_change_nothing() {
    let tracker = HealthTracker::new(at(Duration::ZERO));
    tracker.write_accepted(WriteSource::Fill, at(Duration::ZERO));
    assert!(!tracker.checkpoint_refused("SQLSTATE 42501".to_owned(), at(Duration::ZERO)));
    assert_eq!(
        only_reason(&tracker.current()).condition,
        HealthCondition::NotStarted
    );
}

// Go: start and publishLocked: the start's Health is published and handed
// on when it is not Ok; `since` moves only with the state.
#[test]
fn given_a_degraded_start_then_it_is_handed_on_and_since_moves_only_with_the_state() {
    let tracker = HealthTracker::new(at(Duration::ZERO));
    let refused = Some("primary: server is in recovery at Start".to_owned());
    let started = tracker
        .start(refused, None, at(Duration::from_secs(1)))
        .expect("starts");
    assert_eq!(started.delivered, None, "a Degraded start is handed on");
    let first = tracker.current();
    assert_eq!(
        (first.state, first.since),
        (HealthState::Degraded, at(Duration::from_secs(1)).wall)
    );
    assert!(tracker.checkpoint_refused("SQLSTATE 42501".to_owned(), at(Duration::from_secs(2))));
    let second = tracker.current();
    assert_eq!(
        (second != first, second.since),
        (true, first.since),
        "the detail changed, the state did not"
    );
    assert_eq!(tracker.undelivered(Some(&first)), Some(second.clone()));
    assert_eq!(tracker.undelivered(Some(&second)), None);
    tracker.write_accepted(WriteSource::Checkpoint, at(Duration::from_secs(3)));
    let healthy = (HealthState::Ok, at(Duration::from_secs(3)).wall, Vec::new());
    assert_eq!(summary(&tracker.current()), healthy);
}

// Go: update after close changes nothing.
#[test]
fn given_a_closed_tracker_then_inputs_change_nothing() {
    let tracker = started();
    tracker.close(at(Duration::from_secs(4)));
    tracker.hole_found(crate::fixture_tests::seq(4), at(Duration::from_secs(5)));
    tracker.problem_ended(ProblemKind::Delivery, at(Duration::from_secs(5)));
    tracker.evaluate_again(at(Duration::from_mins(1)));
    assert_eq!(
        only_reason(&tracker.current()).condition,
        HealthCondition::Closed
    );
}

// Go: newHealthTracker, and the clock a store is given in place of its
// first: before start the store's building is dated again from it.
#[test]
fn given_a_tracker_not_started_when_rebuilt_then_not_started_is_since_then() {
    let tracker = HealthTracker::new(at(Duration::ZERO));
    tracker.rebuilt_at(at(Duration::from_secs(7)));
    assert_eq!(tracker.current().since, at(Duration::from_secs(7)).wall);
    assert_eq!(
        only_reason(&tracker.current()).since,
        at(Duration::from_secs(7)).wall
    );
    let tracker = started();
    tracker.rebuilt_at(at(Duration::from_secs(7)));
    assert_eq!(
        tracker.current().state,
        HealthState::Ok,
        "a started tracker stays"
    );
    assert_eq!(tracker.current().since, FIRST);
}

// Go: readerStopped, readerReached and holeFound through the tracker.
#[test]
fn given_a_hole_and_a_stop_then_the_tracker_publishes_each() {
    let tracker = started();
    let hole = crate::fixture_tests::seq(4);
    tracker.hole_found(hole, at(Duration::ZERO));
    tracker.evaluate_again(at(Duration::from_secs(30)));
    assert_eq!(
        only_reason(&tracker.current()).condition,
        HealthCondition::HoleOpen
    );
    tracker.reader_reached(Some(hole), at(Duration::from_secs(31)));
    assert_eq!(tracker.current().state, HealthState::Ok);
    tracker.checkpoint_lag_at(
        Some(crate::fixture_tests::seq(9)),
        None,
        at(Duration::from_secs(31)),
    );
    assert_eq!(
        tracker.next_crossing(at(Duration::from_secs(31)).monotonic),
        Some(at(Duration::from_secs(331)).monotonic)
    );
    tracker.reader_stopped("stopped".to_owned(), at(Duration::from_secs(32)));
    assert_eq!(tracker.current().state, HealthState::Failed);
}

// Go: nextThresholdCrossing over every problem in progress: a checkpoint
// problem alone reaches its threshold too.
#[test]
fn given_a_checkpoint_problem_alone_then_the_next_crossing_is_at_its_five_minutes() {
    let tracker = started();
    let began = at(Duration::from_secs(2));
    let checkpoint = failure(ReaderStep::Checkpoint, "checkpoint failed", began, began);
    tracker.problem_failed(&checkpoint, began);
    let crossing = at(Duration::from_secs(2) + READER_ERROR_ESCALATION);
    assert_eq!(
        tracker.next_crossing(began.monotonic),
        Some(crossing.monotonic)
    );
    tracker.evaluate_again(crossing);
    let reason = only_reason(&tracker.current()).clone();
    assert_eq!(
        (reason.condition, reason.since),
        (HealthCondition::ReaderFailing, began.wall)
    );
}

// No Go test: the tracker's `Debug` shows the `Health` it last published.
#[test]
fn given_a_tracker_then_its_debug_shows_the_health_last_published() {
    let tracker = started();
    let shown = format!("{tracker:?}");
    let published = format!("{:?}", tracker.current());
    assert!(
        shown.starts_with("HealthTracker") && shown.contains(&published),
        "{shown}"
    );
}
