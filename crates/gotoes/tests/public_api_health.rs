//! Uses the crate as an application does: only through its public items,
//! here store health and the reserved-key rule. Every other test is inside
//! the crate and would still pass if an item here stopped being public.

use gotoes::{
    Health, HealthCondition, HealthReason, HealthReporter, HealthState, ParseHealthError,
    ReservedKeyError, check_reserved_key,
};
use time::OffsetDateTime;

#[path = "support/assert_copy_type.rs"]
mod assert_copy_type;
#[path = "support/assert_value_type.rs"]
mod assert_value_type;

use assert_copy_type::assert_copy_type;
use assert_value_type::assert_value_type;

/// Go's string for each state, reached by naming every variant.
fn state_name(state: HealthState) -> &'static str {
    match state {
        HealthState::Ok => "ok",
        HealthState::Degraded => "degraded",
        HealthState::Failed => "failed",
    }
}

/// Go's string for each condition, reached by naming every variant.
fn condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::ErasureOverdue => "erasure_overdue",
        HealthCondition::ReaderFailing => "reader_failing",
        HealthCondition::ReaderStopped => "reader_stopped",
        HealthCondition::ReplicaOnWritableConnection => "replica_on_writable_connection",
        HealthCondition::WritesRefused => "writes_refused",
        HealthCondition::PrimaryUnreachable => "primary_unreachable",
        HealthCondition::ReplicaUnreachable => "replica_unreachable",
        HealthCondition::EndpointCheckFailed => "endpoint_check_failed",
        HealthCondition::ReplicaMissedReadDeadline => "replica_missed_read_deadline",
        HealthCondition::HoleOpen => "hole_open",
        HealthCondition::CheckpointsNotAdvancing => "checkpoints_not_advancing",
        HealthCondition::NotStreamingFromPrimary => "not_streaming_from_primary",
        HealthCondition::NotStarted => "not_started",
        HealthCondition::Closed => "closed",
        _ => "a condition this test does not name",
    }
}

#[test]
fn given_each_health_state_then_its_string_is_gos_and_parses_back() {
    let states = [HealthState::Ok, HealthState::Degraded, HealthState::Failed];
    for state in states {
        let name: &'static str = state.as_str();
        assert_eq!(name, state_name(state));
        assert_eq!(state.to_string(), state_name(state));
        let parsed: Result<HealthState, ParseHealthError> = name.parse();
        assert_eq!(parsed, Ok(state));
    }
}

#[test]
fn given_each_health_condition_then_its_string_is_gos_and_parses_back() {
    let conditions = [
        HealthCondition::ErasureOverdue,
        HealthCondition::ReaderFailing,
        HealthCondition::ReaderStopped,
        HealthCondition::ReplicaOnWritableConnection,
        HealthCondition::WritesRefused,
        HealthCondition::PrimaryUnreachable,
        HealthCondition::ReplicaUnreachable,
        HealthCondition::EndpointCheckFailed,
        HealthCondition::ReplicaMissedReadDeadline,
        HealthCondition::HoleOpen,
        HealthCondition::CheckpointsNotAdvancing,
        HealthCondition::NotStreamingFromPrimary,
        HealthCondition::NotStarted,
        HealthCondition::Closed,
    ];
    for condition in conditions {
        let name: &'static str = condition.as_str();
        assert_eq!(name, condition_name(condition));
        assert_eq!(condition.to_string(), condition_name(condition));
        let parsed: Result<HealthCondition, ParseHealthError> = name.parse();
        assert_eq!(parsed, Ok(condition));
    }
}

#[test]
fn given_an_unknown_health_name_then_the_refusal_is_a_standard_error_naming_it() {
    let name: String = "Degraded".to_owned();
    let state = ParseHealthError::UnknownState(name.clone());
    assert_eq!("Degraded".parse::<HealthState>(), Err(state.clone()));
    let as_standard: &dyn std::error::Error = &state;
    assert_eq!(
        as_standard.to_string(),
        r#"unknown health state "Degraded""#
    );
    assert!(as_standard.source().is_none());
    let condition = ParseHealthError::UnknownCondition(name);
    assert_eq!(
        "Degraded".parse::<HealthCondition>(),
        Err(condition.clone())
    );
    let as_standard: &dyn std::error::Error = &condition;
    assert_eq!(
        as_standard.to_string(),
        r#"unknown health condition "Degraded""#
    );
    assert!(as_standard.source().is_none());
}

/// A store whose shared reader has found a hole.
struct StoreWithHole;

impl HealthReporter for StoreWithHole {
    fn health(&self) -> Health {
        let state: HealthState = HealthState::Degraded;
        let condition: HealthCondition = HealthCondition::HoleOpen;
        let since: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
        let detail: String = "sequence 41 is missing below 42".to_owned();
        let reasons: Vec<HealthReason> = vec![HealthReason::new(condition, since, detail)];
        Health::new(state, reasons, since)
    }
}

/// Reads a store's health knowing only that it reports one.
fn health_of(store: &impl HealthReporter) -> Health {
    store.health()
}

#[test]
fn given_a_local_health_reporter_then_its_health_is_read_field_by_field() {
    let health: Health = health_of(&StoreWithHole);
    let dynamic: &dyn HealthReporter = &StoreWithHole;
    assert_eq!(dynamic.health(), health);
    assert_eq!(health.state, HealthState::Degraded);
    assert_eq!(health.since, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(health.reasons.len(), 1);
    let reason: &HealthReason = &health.reasons[0];
    assert_eq!(reason.condition, HealthCondition::HoleOpen);
    assert_eq!(reason.since, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(reason.detail, "sequence 41 is missing below 42");
}

#[test]
fn given_a_reserved_key_then_it_is_refused_with_a_standard_error_naming_the_key() {
    let accepted: Result<(), ReservedKeyError> = check_reserved_key("delivery", "quote");
    assert_eq!(accepted, Ok(()));
    let error: ReservedKeyError =
        check_reserved_key("system", "watermark").expect_err("the key is reserved");
    let namespace: &str = error.namespace();
    let aggregate_type: &str = error.aggregate_type();
    assert_eq!((namespace, aggregate_type), ("system", "watermark"));
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        r#"event key namespace "system", aggregate type "watermark" is reserved for the store's gap markers and watermark checkpoints"#
    );
    assert!(as_standard.source().is_none());
    let gap_markers = check_reserved_key("system", "system").expect_err("the key is reserved");
    assert_eq!(
        gap_markers.to_string(),
        r#"event key namespace "system", aggregate type "system" is reserved for the store's gap markers and watermark checkpoints"#
    );
    assert_ne!(gap_markers, error);
}

#[test]
fn given_each_health_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<Health>();
    assert_value_type::<HealthReason>();
    assert_value_type::<HealthState>();
    assert_value_type::<HealthCondition>();
    assert_value_type::<ParseHealthError>();
    assert_value_type::<ReservedKeyError>();
    assert_copy_type::<HealthState>();
    assert_copy_type::<HealthCondition>();
}
