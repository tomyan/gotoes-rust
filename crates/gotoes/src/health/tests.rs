//! Tests for the health types. Go's `internal/health` has no tests of its
//! own; the names are held to Go's by `golden/health.json`, which
//! `golden/gen/main.go` reads from the source of `internal/health/health.go`.

use std::collections::HashSet;

use serde::Deserialize;
use time::OffsetDateTime;

use super::go_name::GoName;
use super::{Health, HealthCondition, HealthReason, HealthReporter, HealthState, ParseHealthError};

const GOLDEN: &str = include_str!("../../../../golden/health.json");

/// One Go constant: its name and the string it holds.
#[derive(Deserialize)]
struct Name {
    name: String,
    value: String,
}

/// The constants of each type, in Go's declaration order.
#[derive(Deserialize)]
struct Names {
    states: Vec<Name>,
    conditions: Vec<Name>,
}

fn golden() -> Names {
    serde_json::from_str(GOLDEN).expect("golden/health.json decodes")
}

/// The name of the Go constant a state is the port of. A new variant does
/// not compile until it is given one.
fn go_state_name(state: HealthState) -> &'static str {
    match state {
        HealthState::Ok => "HealthOK",
        HealthState::Degraded => "HealthDegraded",
        HealthState::Failed => "HealthFailed",
    }
}

/// The name of the Go constant a condition is the port of.
fn go_condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::ErasureOverdue => "ConditionErasureOverdue",
        HealthCondition::ReaderFailing => "ConditionReaderFailing",
        HealthCondition::ReaderStopped => "ConditionReaderStopped",
        HealthCondition::ReplicaOnWritableConnection => "ConditionReplicaOnWritableConnection",
        HealthCondition::WritesRefused => "ConditionWritesRefused",
        HealthCondition::PrimaryUnreachable => "ConditionPrimaryUnreachable",
        HealthCondition::ReplicaUnreachable => "ConditionReplicaUnreachable",
        HealthCondition::EndpointCheckFailed => "ConditionEndpointCheckFailed",
        HealthCondition::ReplicaMissedReadDeadline => "ConditionReplicaMissedReadDeadline",
        HealthCondition::HoleOpen => "ConditionHoleOpen",
        HealthCondition::CheckpointsNotAdvancing => "ConditionCheckpointsNotAdvancing",
        HealthCondition::NotStreamingFromPrimary => "ConditionNotStreamingFromPrimary",
        HealthCondition::NotStarted => "ConditionNotStarted",
        HealthCondition::Closed => "ConditionClosed",
    }
}

/// The test's own list of the states, in the order they are declared.
const STATES: [HealthState; 3] = [HealthState::Ok, HealthState::Degraded, HealthState::Failed];

/// The test's own list of the conditions, in the order they are declared.
const CONDITIONS: [HealthCondition; 14] = [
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

#[test]
fn given_gos_states_then_there_are_as_many_variants_in_the_same_order() {
    let golden = golden();
    assert_eq!(golden.states.len(), 3, "Go declares three states");
    let go_names: Vec<&str> = golden.states.iter().map(|go| go.name.as_str()).collect();
    assert_eq!(STATES.map(go_state_name).to_vec(), go_names);
    assert_eq!(HealthState::ALL, STATES);
    // The last variant's position is the count less one, so the enum
    // declares no variant the lists above leave out before it.
    assert_eq!(HealthState::Failed as usize, 2);
    for (position, state) in STATES.into_iter().enumerate() {
        assert_eq!(
            state as usize, position,
            "{state:?} is declared in Go's order"
        );
    }
}

#[test]
fn given_gos_conditions_then_there_are_as_many_variants_in_the_same_order() {
    let golden = golden();
    assert_eq!(
        golden.conditions.len(),
        14,
        "Go declares fourteen conditions"
    );
    let go_names: Vec<&str> = golden
        .conditions
        .iter()
        .map(|go| go.name.as_str())
        .collect();
    assert_eq!(CONDITIONS.map(go_condition_name).to_vec(), go_names);
    assert_eq!(HealthCondition::ALL, CONDITIONS);
    assert_eq!(HealthCondition::Closed as usize, 13);
    for (position, condition) in CONDITIONS.into_iter().enumerate() {
        assert_eq!(
            condition as usize, position,
            "{condition:?} is declared in Go's order"
        );
    }
}

/// A name is written as its string is: Go's types are strings, to which
/// Go applies a width (`%12s`, `%-12s`) and a precision (`%.3s`).
fn assert_same_formatting(name: &impl std::fmt::Display, text: &str) {
    assert_eq!(format!("{name:>40}"), format!("{text:>40}"));
    assert_eq!(format!("{name:<40}|"), format!("{text:<40}|"));
    assert_eq!(format!("{name:*^41}"), format!("{text:*^41}"));
    assert_eq!(format!("{name:.3}"), format!("{text:.3}"));
    assert_eq!(
        format!("{name:40}|"),
        format!("{text:40}|"),
        "a width with no alignment puts the name on the left"
    );
    assert_eq!(format!("{name:>10.3}|"), format!("{text:>10.3}|"));
    assert_eq!(
        format!("{name:1}"),
        text,
        "a width below the length adds nothing"
    );
}

#[test]
fn given_a_width_fill_alignment_or_precision_then_a_name_is_written_as_a_string_is() {
    assert_eq!(format!("[{:>12}]", HealthState::Ok), "[          ok]");
    assert_eq!(format!("[{:<12}]", HealthState::Ok), "[ok          ]");
    assert_eq!(format!("[{:-^10}]", HealthState::Failed), "[--failed--]");
    assert_eq!(format!("[{:.3}]", HealthState::Degraded), "[deg]");
    assert_eq!(format!("[{:>8}]", HealthCondition::Closed), "[  closed]");
    assert_eq!(
        format!("[{:<10}]", HealthCondition::HoleOpen),
        "[hole_open ]"
    );
    assert_eq!(format!("[{:.4}]", HealthCondition::NotStarted), "[not_]");
}

#[test]
fn given_a_width_alone_or_with_a_precision_then_a_name_is_written_as_a_string_is() {
    assert_eq!(format!("[{:12}]", HealthState::Ok), "[ok          ]");
    assert_eq!(format!("[{:10}]", HealthCondition::Closed), "[closed    ]");
    assert_eq!(format!("[{:>10.3}]", HealthState::Degraded), "[       deg]");
}

#[test]
fn given_each_state_then_its_string_is_gos_and_parses_back_to_it() {
    let golden = golden();
    assert_eq!(golden.states.len(), STATES.len());
    for (state, go) in STATES.into_iter().zip(&golden.states) {
        assert_eq!(state.as_str(), go.value, "{}", go.name);
        assert_eq!(state.to_string(), go.value, "{}", go.name);
        assert_same_formatting(&state, &go.value);
        assert_eq!(go.value.parse::<HealthState>(), Ok(state), "{}", go.name);
    }
}

#[test]
fn given_each_condition_then_its_string_is_gos_and_parses_back_to_it() {
    let golden = golden();
    assert_eq!(golden.conditions.len(), CONDITIONS.len());
    for (condition, go) in CONDITIONS.into_iter().zip(&golden.conditions) {
        assert_eq!(condition.as_str(), go.value, "{}", go.name);
        assert_eq!(condition.to_string(), go.value, "{}", go.name);
        assert_same_formatting(&condition, &go.value);
        assert_eq!(
            go.value.parse::<HealthCondition>(),
            Ok(condition),
            "{}",
            go.name
        );
    }
}

#[test]
fn given_the_strings_as_go_writes_them_then_each_variant_has_that_string() {
    // Written out here as well as read from the reference file, so that a
    // reference file changed by mistake is seen.
    assert_eq!(
        STATES.map(HealthState::as_str),
        ["ok", "degraded", "failed"]
    );
    assert_eq!(
        CONDITIONS.map(HealthCondition::as_str),
        [
            "erasure_overdue",
            "reader_failing",
            "reader_stopped",
            "replica_on_writable_connection",
            "writes_refused",
            "primary_unreachable",
            "replica_unreachable",
            "endpoint_check_failed",
            "replica_missed_read_deadline",
            "hole_open",
            "checkpoints_not_advancing",
            "not_streaming_from_primary",
            "not_started",
            "closed",
        ]
    );
}

#[test]
fn given_every_name_then_no_two_are_the_same() {
    let states: HashSet<&str> = STATES.map(HealthState::as_str).into_iter().collect();
    assert_eq!(states.len(), STATES.len());
    let conditions: HashSet<&str> = CONDITIONS
        .map(HealthCondition::as_str)
        .into_iter()
        .collect();
    assert_eq!(conditions.len(), CONDITIONS.len());
}

/// Strings near `name` that are not it: another case, white space around
/// it, a character more, and every part of it.
fn near_misses(name: &str) -> Vec<String> {
    let mut capitalised = name.to_owned();
    capitalised[..1].make_ascii_uppercase();
    let mut out = vec![
        name.to_ascii_uppercase(),
        capitalised,
        format!(" {name}"),
        format!("{name} "),
        format!("{name}\n"),
        format!("\n{name}"),
        format!("{name}\r\n"),
        format!("\r\n{name}"),
        format!("{name}\r"),
        format!("{name}\t"),
        format!("\t{name}"),
        format!("{name}\0"),
        format!("{name}_"),
        format!("{name}{name}"),
        name.replace('_', "-"),
        name.replace('_', " "),
        name.replace('_', ""),
    ];
    // Every part of it: each beginning, each ending and each middle.
    for start in 0..name.len() {
        out.extend((start..name.len()).map(|end| name[start..end].to_owned()));
        out.push(name[start..].to_owned());
    }
    out.retain(|near| near != name);
    out
}

#[test]
fn given_a_string_near_a_state_when_parsed_then_it_is_refused_naming_it() {
    let known: HashSet<&str> = STATES.map(HealthState::as_str).into_iter().collect();
    let mut refused = 0;
    for state in STATES {
        for text in near_misses(state.as_str()) {
            if known.contains(text.as_str()) {
                continue;
            }
            let expected = ParseHealthError::UnknownState(text.clone());
            assert_eq!(text.parse::<HealthState>(), Err(expected), "{text:?}");
            refused += 1;
        }
    }
    assert!(refused > 3 * 15, "the near misses were tried: {refused}");
}

#[test]
fn given_a_string_near_a_condition_when_parsed_then_it_is_refused_naming_it() {
    let known: HashSet<&str> = CONDITIONS
        .map(HealthCondition::as_str)
        .into_iter()
        .collect();
    let mut refused = 0;
    for condition in CONDITIONS {
        for text in near_misses(condition.as_str()) {
            if known.contains(text.as_str()) {
                continue;
            }
            let expected = ParseHealthError::UnknownCondition(text.clone());
            assert_eq!(text.parse::<HealthCondition>(), Err(expected), "{text:?}");
            refused += 1;
        }
    }
    assert!(refused > 14 * 15, "the near misses were tried: {refused}");
}

#[test]
fn given_a_name_that_is_not_a_states_string_when_parsed_then_it_is_refused() {
    for state in STATES {
        let name = state.as_str();
        assert!(
            name.parse::<HealthCondition>().is_err(),
            "{name} is not a condition"
        );
        let go_name = go_state_name(state);
        assert!(
            go_name.parse::<HealthState>().is_err(),
            "{go_name} is Go's identifier"
        );
        let variant = format!("{state:?}");
        assert!(
            variant.parse::<HealthState>().is_err(),
            "{variant} is the variant's name"
        );
    }
}

#[test]
fn given_a_name_that_is_not_a_conditions_string_when_parsed_then_it_is_refused() {
    for condition in CONDITIONS {
        let name = condition.as_str();
        assert!(
            name.parse::<HealthState>().is_err(),
            "{name} is not a state"
        );
        let go_name = go_condition_name(condition);
        assert!(
            go_name.parse::<HealthCondition>().is_err(),
            "{go_name} is Go's identifier"
        );
        let variant = format!("{condition:?}");
        assert!(
            variant.parse::<HealthCondition>().is_err(),
            "{variant} is the variant's name"
        );
    }
}

#[test]
fn given_an_unknown_state_then_the_error_names_the_string() {
    let error = "unwell".parse::<HealthState>().expect_err("not a state");
    assert_eq!(error, ParseHealthError::UnknownState("unwell".to_owned()));
    assert_eq!(error.to_string(), r#"unknown health state "unwell""#);
    let empty = ""
        .parse::<HealthState>()
        .expect_err("the empty string is not a state");
    assert_eq!(empty.to_string(), r#"unknown health state """#);
    let quoted = ParseHealthError::UnknownState("a\"b\n".to_owned());
    assert_eq!(quoted.to_string(), r#"unknown health state "a\"b\n""#);
    // An apostrophe and a letter outside ASCII are written as they are.
    let accented = ParseHealthError::UnknownState("d'été".to_owned());
    assert_eq!(accented.to_string(), r#"unknown health state "d'été""#);
    let parsed = "d'été".parse::<HealthState>();
    assert_eq!(parsed, Err(accented));
    let standard: &dyn std::error::Error = &error;
    assert!(standard.source().is_none());
}

#[test]
fn given_an_unknown_condition_then_the_error_names_the_string() {
    let error = "on_fire"
        .parse::<HealthCondition>()
        .expect_err("not a condition");
    assert_eq!(
        error,
        ParseHealthError::UnknownCondition("on_fire".to_owned())
    );
    assert_eq!(error.to_string(), r#"unknown health condition "on_fire""#);
    let empty = ""
        .parse::<HealthCondition>()
        .expect_err("the empty string is not a condition");
    assert_eq!(empty.to_string(), r#"unknown health condition """#);
    let quoted = ParseHealthError::UnknownCondition("a\"b\n".to_owned());
    assert_eq!(quoted.to_string(), r#"unknown health condition "a\"b\n""#);
    // An apostrophe and a letter outside ASCII are written as they are.
    let accented = ParseHealthError::UnknownCondition("d'été".to_owned());
    assert_eq!(accented.to_string(), r#"unknown health condition "d'été""#);
    let parsed = "d'été".parse::<HealthCondition>();
    assert_eq!(parsed, Err(accented));
    let standard: &dyn std::error::Error = &error;
    assert!(standard.source().is_none());
}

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
