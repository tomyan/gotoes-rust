//! Tests for the health values and the reporter.

use time::OffsetDateTime;

use super::super::{Health, HealthCondition, HealthReason, HealthReporter, HealthState};

/// A store whose replica is unreachable.
struct DegradedStore;

impl HealthReporter for DegradedStore {
    fn health(&self) -> Health {
        Health {
            state: HealthState::Degraded,
            reasons: vec![HealthReason {
                condition: HealthCondition::ReplicaUnreachable,
                since: OffsetDateTime::UNIX_EPOCH,
                detail: "replica db-2 refused the connection".to_owned(),
            }],
            since: OffsetDateTime::UNIX_EPOCH,
        }
    }
}

#[test]
fn given_a_reporter_then_its_health_is_read_through_the_trait_and_compared_by_value() {
    let reporter: &dyn HealthReporter = &DegradedStore;
    let health = reporter.health();
    assert_eq!(health, DegradedStore.health());
    assert_eq!(health.state, HealthState::Degraded);
    assert_eq!(health.reasons.len(), 1);
    let mut copy = health.clone();
    copy.reasons.clear();
    assert_eq!(
        health.reasons.len(),
        1,
        "a clone has its own reasons, as Go's Health.Clone"
    );
    assert_ne!(copy, health);
    let later = Health {
        since: OffsetDateTime::UNIX_EPOCH + time::Duration::SECOND,
        ..health.clone()
    };
    assert_ne!(later, health);
}

#[test]
fn given_two_healths_that_differ_in_one_field_then_they_are_not_equal() {
    let health = DegradedStore.health();
    let reason = health.reasons[0].clone();
    let failed = Health {
        state: HealthState::Failed,
        ..health.clone()
    };
    assert_ne!(failed, health);
    let other_reasons = [
        HealthReason {
            condition: HealthCondition::PrimaryUnreachable,
            ..reason.clone()
        },
        HealthReason {
            since: OffsetDateTime::UNIX_EPOCH + time::Duration::SECOND,
            ..reason.clone()
        },
        HealthReason {
            detail: "replica db-3 refused the connection".to_owned(),
            ..reason.clone()
        },
    ];
    for other in other_reasons {
        assert_ne!(other, reason);
        let changed = Health {
            reasons: vec![other],
            ..health.clone()
        };
        assert_ne!(changed, health);
    }
    let twice = Health {
        reasons: vec![reason.clone(), reason],
        ..health.clone()
    };
    assert_ne!(twice, health);
}

#[test]
fn given_the_constructors_then_they_hold_the_values_given() {
    let since = OffsetDateTime::UNIX_EPOCH;
    let detail = "the shared reader of table quotes cannot read".to_owned();
    let reason = HealthReason::new(HealthCondition::ReaderFailing, since, detail.clone());
    assert_eq!(
        reason,
        HealthReason {
            condition: HealthCondition::ReaderFailing,
            since,
            detail,
        }
    );
    let health = Health::new(HealthState::Degraded, vec![reason.clone()], since);
    assert_eq!(
        health,
        Health {
            state: HealthState::Degraded,
            reasons: vec![reason],
            since,
        }
    );
    assert_eq!(Health::new(HealthState::Ok, Vec::new(), since).reasons, []);
}
