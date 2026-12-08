//! `hole_open` and `checkpoints_not_advancing`. Go:
//! `health_hole_internal_test.go` and
//! `health_checkpoint_lag_internal_test.go`.

use std::time::Duration;

use gotoes::{HealthCondition, HealthReason, HealthState};

use super::{FIRST, at, just_before, seq, started_inputs, state_at};
use crate::health::evaluate::{
    CHECKPOINTS_STALLED_AFTER, HOLE_OPEN_AFTER, evaluate_health, next_threshold_crossing,
};

// Go: TestHoleOpen_GivenAHoleRecorded_ThenItIsReportedOnceHeldForHoleOpenAfter
#[test]
fn given_a_hole_recorded_then_it_is_reported_once_held_for_hole_open_after() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_hole(seq(7), at(Duration::ZERO));
    assert_eq!(
        state_at(&inputs, just_before(HOLE_OPEN_AFTER)),
        HealthState::Ok
    );
    let held = evaluate_health(&inputs, at(HOLE_OPEN_AFTER));
    assert_eq!(
        held.reasons,
        [HealthReason::new(
            HealthCondition::HoleOpen,
            FIRST,
            "sequence 7 missing with rows above it".to_owned()
        )]
    );
    assert_eq!(HOLE_OPEN_AFTER, Duration::from_secs(30));
    let crossing = next_threshold_crossing(&inputs, at(Duration::ZERO).monotonic);
    assert_eq!(crossing, Some(at(HOLE_OPEN_AFTER).monotonic));
}

// Go: TestHoleOpen_GivenTheSameSequenceRecordedAgain_ThenItKeepsItsFirstTime
#[test]
fn given_the_same_sequence_recorded_again_then_it_keeps_its_first_time() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    assert!(inputs.record_hole(seq(7), at(Duration::ZERO)));
    assert!(!inputs.record_hole(seq(7), at(Duration::from_secs(20))));
    assert_eq!(
        state_at(&inputs, at(HOLE_OPEN_AFTER)),
        HealthState::Degraded
    );
}

// Go: TestHoleOpen_GivenAnotherSequenceRecorded_ThenItsTimeStartsAgain
#[test]
fn given_another_sequence_recorded_then_its_time_starts_again() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_hole(seq(7), at(Duration::ZERO));
    assert!(inputs.record_hole(seq(9), at(Duration::from_secs(20))));
    assert_eq!(state_at(&inputs, at(HOLE_OPEN_AFTER)), HealthState::Ok);
    let held = evaluate_health(&inputs, at(Duration::from_secs(50)));
    assert_eq!(
        held.reasons[0].detail,
        "sequence 9 missing with rows above it"
    );
}

// Go: TestHoleOpen_GivenTheWatermarkPassesTheHole_ThenTheRecordClears
#[test]
fn given_the_watermark_passes_the_hole_then_the_record_clears() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_hole(seq(7), at(Duration::ZERO));
    assert_eq!(
        state_at(&inputs, at(HOLE_OPEN_AFTER)),
        HealthState::Degraded
    );
    assert!(
        !inputs.watermark_reached(None),
        "no watermark is below the hole"
    );
    assert!(
        !inputs.watermark_reached(Some(seq(6))),
        "6 is below the hole"
    );
    assert!(inputs.watermark_reached(Some(seq(7))));
    assert!(
        !inputs.watermark_reached(Some(seq(8))),
        "nothing is left to clear"
    );
    assert_eq!(state_at(&inputs, at(HOLE_OPEN_AFTER)), HealthState::Ok);
}

// Go: TestCheckpointsNotAdvancing_GivenRowsPastTheCheckpointWithNoRise_ThenItIsReportedAfterFiveMinutes
#[test]
fn given_rows_past_the_checkpoint_with_no_rise_then_it_is_reported_after_five_minutes() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    assert!(inputs.observe_checkpoint_lag(Some(seq(12)), Some(seq(5)), at(Duration::ZERO)));
    assert!(!inputs.observe_checkpoint_lag(
        Some(seq(20)),
        Some(seq(5)),
        at(Duration::from_mins(1))
    ));
    assert_eq!(
        state_at(&inputs, just_before(CHECKPOINTS_STALLED_AFTER)),
        HealthState::Ok
    );
    let held = evaluate_health(&inputs, at(CHECKPOINTS_STALLED_AFTER));
    assert_eq!(
        held.reasons,
        [HealthReason::new(
            HealthCondition::CheckpointsNotAdvancing,
            FIRST,
            "rows above sequence 6 have arrived, and the persisted watermark has stayed at 5"
                .to_owned()
        )]
    );
    assert_eq!(CHECKPOINTS_STALLED_AFTER, Duration::from_mins(5));
    let crossing = next_threshold_crossing(&inputs, at(Duration::ZERO).monotonic);
    assert_eq!(crossing, Some(at(CHECKPOINTS_STALLED_AFTER).monotonic));
}

// Go: TestCheckpointsNotAdvancing_GivenTheWatermarkOnlyOnePastTheCheckpoint_ThenNothingIsTracked
#[test]
fn given_the_watermark_only_one_past_the_checkpoint_then_nothing_is_tracked() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    assert!(!inputs.observe_checkpoint_lag(Some(seq(6)), Some(seq(5)), at(Duration::ZERO)));
    assert!(!inputs.observe_checkpoint_lag(Some(seq(1)), None, at(Duration::ZERO)));
    assert_eq!(
        state_at(&inputs, at(Duration::from_hours(1))),
        HealthState::Ok
    );
    assert!(inputs.observe_checkpoint_lag(Some(seq(2)), None, at(Duration::ZERO)));
    let held = evaluate_health(&inputs, at(CHECKPOINTS_STALLED_AFTER));
    assert_eq!(
        held.reasons[0].detail,
        "rows above sequence 1 have arrived, and the persisted watermark has stayed at 0"
    );
}

// Go: TestCheckpointsNotAdvancing_GivenARiseOfThePersistedWatermark_ThenTheTimeStartsAgainFromIt
#[test]
fn given_a_rise_of_the_persisted_watermark_then_the_time_starts_again_from_it() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.observe_checkpoint_lag(Some(seq(12)), Some(seq(5)), at(Duration::ZERO));
    let rose = Duration::from_mins(4);
    assert!(inputs.observe_checkpoint_lag(Some(seq(30)), Some(seq(12)), at(rose)));
    assert_eq!(
        state_at(&inputs, at(CHECKPOINTS_STALLED_AFTER)),
        HealthState::Ok
    );
    let held = evaluate_health(&inputs, at(rose + CHECKPOINTS_STALLED_AFTER));
    assert_eq!(held.reasons.len(), 1);
    assert_eq!(held.reasons[0].since, at(rose).wall);
    assert_eq!(
        held.reasons[0].detail,
        "rows above sequence 13 have arrived, and the persisted watermark has stayed at 12"
    );
}

// Go: TestCheckpointsNotAdvancing_GivenTheCheckpointCatchesUp_ThenItClears
#[test]
fn given_the_checkpoint_catches_up_then_it_clears() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.observe_checkpoint_lag(Some(seq(12)), Some(seq(5)), at(Duration::ZERO));
    assert!(inputs.observe_checkpoint_lag(
        Some(seq(12)),
        Some(seq(11)),
        at(Duration::from_mins(6))
    ));
    assert!(!inputs.observe_checkpoint_lag(
        Some(seq(12)),
        Some(seq(11)),
        at(Duration::from_mins(6))
    ));
    assert_eq!(
        state_at(&inputs, at(Duration::from_mins(6))),
        HealthState::Ok
    );
}
