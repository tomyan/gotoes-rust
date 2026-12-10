//! The endpoint's input: `primary_unreachable` and
//! `endpoint_check_failed`. Go: `recordUnreachable`, `recordCheckFailed`,
//! `recordDown`, `recordReachable` (`health_inputs.go`), `endpointsDown`
//! (`health_evaluate.go`) and `describeCause` (`health_details.go`), which
//! Go's tests reach only through a store (`unreachable_*_test.go`).

use std::time::Duration;

use gotoes::{HealthCondition, HealthReason, HealthState};

use super::{FIRST, at, started_inputs};
use crate::health::details::cause;
use crate::health::endpoint::EndpointDown;
use crate::health::evaluate::evaluate_health;

#[test]
fn given_an_endpoint_down_then_primary_unreachable_names_the_latest_cause_since_it_went_down() {
    let mut inputs = started_inputs(at(Duration::ZERO));
    assert!(inputs.record_down(EndpointDown::new("refused", false, at(Duration::ZERO))));
    assert!(!inputs.record_down(EndpointDown::new(
        "refused",
        false,
        at(Duration::from_secs(1))
    )));
    assert!(inputs.record_down(EndpointDown::new(
        "starting up",
        false,
        at(Duration::from_secs(3))
    )));
    let health = evaluate_health(&inputs, at(Duration::from_secs(4)));
    assert_eq!(health.state, HealthState::Degraded);
    assert_eq!(
        health.reasons,
        [HealthReason::new(
            HealthCondition::PrimaryUnreachable,
            FIRST,
            "primary: starting up".to_owned()
        )]
    );
}

#[test]
fn given_a_later_attempt_that_failed_a_check_then_endpoint_check_failed_replaces_primary_unreachable()
 {
    let mut inputs = started_inputs(at(Duration::ZERO));
    inputs.record_down(EndpointDown::new("refused", false, at(Duration::ZERO)));
    assert!(inputs.record_down(EndpointDown::new(
        "refused",
        true,
        at(Duration::from_secs(1))
    )));
    let health = evaluate_health(&inputs, at(Duration::from_secs(2)));
    assert_eq!(
        health.reasons,
        [HealthReason::new(
            HealthCondition::EndpointCheckFailed,
            FIRST,
            "primary: refused".to_owned()
        )]
    );
}

#[test]
fn given_an_endpoint_down_when_it_is_reached_then_the_outage_clears_and_a_refusal_it_found_is_writes_refused()
 {
    let mut inputs = started_inputs(at(Duration::ZERO));
    assert!(!inputs.record_reachable(None, at(Duration::ZERO)));
    inputs.record_down(EndpointDown::new("refused", false, at(Duration::ZERO)));
    assert!(inputs.record_reachable(None, at(Duration::from_secs(1))));
    assert_eq!(
        evaluate_health(&inputs, at(Duration::from_secs(1))).state,
        HealthState::Ok
    );
    inputs.record_down(EndpointDown::new(
        "refused",
        false,
        at(Duration::from_secs(2)),
    ));
    let refusal = Some("primary: connection is read-only at Start".to_owned());
    assert!(inputs.record_reachable(refusal, at(Duration::from_secs(3))));
    let health = evaluate_health(&inputs, at(Duration::from_secs(3)));
    let conditions: Vec<_> = health
        .reasons
        .iter()
        .map(|reason| reason.condition)
        .collect();
    assert_eq!(conditions, [HealthCondition::WritesRefused]);
}

// Go: describeCause.
#[test]
fn given_no_cause_then_it_is_not_reached_and_otherwise_its_text() {
    assert_eq!(cause(None), "not reached");
    assert_eq!(cause(Some(&"connection refused")), "connection refused");
}
