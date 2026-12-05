//! Tests for names a client must accept when it does not know them
//! (`PROTOCOL.md` sections 9 and 10, W12).

use gotoes::{HealthCondition, HealthState, IdempotencyConflictReason};
use serde_json::Value;

use super::{WireName, read};

/// Go's names of each health state and condition, generated from Go's
/// source (`golden/SOURCE`).
const GOLDEN: &str = include_str!("../../../../golden/health.json");

/// The values of the list `list` of `golden/health.json`.
fn golden(list: &str) -> Vec<String> {
    let golden: Value = serde_json::from_str(GOLDEN).expect("golden/health.json decodes");
    let entries = golden[list].as_array().expect("the list is an array");
    let value = |entry: &Value| entry["value"].as_str().expect("a value").to_owned();
    entries.iter().map(value).collect()
}

#[test]
fn given_each_name_go_defines_then_it_is_read_as_known() {
    let states = golden("states");
    assert_eq!(states.len(), 3);
    for name in states {
        let state: WireName<HealthState> = read(name.clone());
        let known = state.known().expect("the state is known");
        assert_eq!(known.as_str(), name);
    }
    let conditions = golden("conditions");
    assert_eq!(conditions.len(), 14);
    for name in conditions {
        let condition: WireName<HealthCondition> = read(name.clone());
        let known = condition.known().expect("the condition is known");
        assert_eq!(known.as_str(), name);
    }
}

#[test]
fn given_each_reason_go_defines_then_it_is_read_as_known() {
    for (name, reason) in [
        (
            "schema type differs",
            IdempotencyConflictReason::SchemaTypeDiffers,
        ),
        ("payload differs", IdempotencyConflictReason::PayloadDiffers),
    ] {
        assert_eq!(read(name.to_owned()), WireName::from(reason));
    }
}

#[test]
fn given_any_other_text_then_it_is_kept_as_other() {
    for text in [
        "",
        "starting",
        "OK",
        "ok ",
        " degraded",
        "Failed",
        "hole open",
        "Payload differs",
        "payload differs.",
        "payload",
        "schema type",
        "hole-open",
        "reader-failing",
        "Hole_Open",
    ] {
        let state: WireName<HealthState> = read(text.to_owned());
        assert_eq!((state.known(), state.to_string()), (None, text.to_owned()));
        let condition: WireName<HealthCondition> = read(text.to_owned());
        assert_eq!(condition.known(), None);
        assert_eq!(condition.to_string(), text);
        let reason: WireName<IdempotencyConflictReason> = read(text.to_owned());
        assert_eq!(
            (reason.known(), reason.to_string()),
            (None, text.to_owned())
        );
    }
}

#[test]
fn given_a_name_then_known_display_and_encoding_give_it() {
    let known = WireName::from(IdempotencyConflictReason::PayloadDiffers);
    let payload = IdempotencyConflictReason::PayloadDiffers;
    assert_eq!(known, read("payload differs".to_owned()));
    assert_eq!(known.known(), Some(&payload));
    assert_eq!(known.to_string(), "payload differs");
    let encoded = serde_json::to_string(&known).expect("it encodes");
    assert_eq!(encoded, r#""payload differs""#);
}

#[test]
fn given_other_text_then_display_and_encoding_give_it() {
    let other: WireName<HealthState> = read("starting \"now\"".to_owned());
    assert_eq!(other.known(), None);
    assert_eq!(other.to_string(), "starting \"now\"");
    let encoded = serde_json::to_string(&other).expect("it encodes");
    assert_eq!(encoded, r#""starting \"now\"""#);
    let state = WireName::from(HealthState::Failed);
    let encoded = serde_json::to_string(&state).expect("it encodes");
    assert_eq!(encoded, r#""failed""#);
}

#[test]
fn given_two_names_then_they_are_equal_exactly_when_their_text_is() {
    let first: WireName<HealthState> = read("starting".to_owned());
    let second: WireName<HealthState> = read("starting".to_owned());
    let third: WireName<HealthState> = read("stopping".to_owned());
    assert_eq!(first, second);
    assert_ne!(first, third);
    assert_eq!(
        read::<HealthState>("ok".to_owned()),
        WireName::from(HealthState::Ok)
    );
    assert_ne!(
        read::<HealthState>("ok".to_owned()),
        WireName::from(HealthState::Failed)
    );
    assert_ne!(read::<HealthState>("ok".to_owned()), first);
}

#[test]
fn given_a_width_then_known_and_other_names_are_padded_alike() {
    let known = WireName::from(HealthState::Degraded);
    let other: WireName<HealthState> = read("starting".to_owned());
    assert_eq!(format!("[{known:>10}]"), "[  degraded]");
    assert_eq!(format!("[{other:>10}]"), "[  starting]");
    assert_eq!(format!("[{other:-<10}]"), "[starting--]");
    assert_eq!(format!("[{other:.4}]"), "[star]");
    assert_eq!(format!("[{other}]"), "[starting]");
}
