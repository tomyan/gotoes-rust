//! Tests for the names of the health types. Go's `internal/health` has no
//! tests of its own; the names are held to Go's by `golden/health.json`,
//! which `golden/gen/main.go` reads from the source of
//! `internal/health/health.go`. The tests of the values and the reporter are
//! in `value_tests.rs`, and those over generated strings in
//! `crate::generated_tests`.

use std::collections::HashSet;
use std::fmt::{Debug, Display};
use std::str::FromStr;

use serde::Deserialize;

use super::go_name::GoName;
use super::{HealthCondition, HealthState, ParseHealthError};

mod value_tests;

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

/// What the tests of a name enum need of it beside [`GoName`]: the test's
/// own list of its variants, the word a refusal names it by, and Go's
/// constants of it.
trait Named: GoName + FromStr<Err = ParseHealthError> + Display + Debug + PartialEq {
    /// The other name enum, whose names this one refuses.
    type Other: Named;

    /// The test's own list of the variants, in the order they are declared.
    const LISTED: &'static [Self];

    /// The word a refusal names the type by.
    const KIND: &'static str;

    /// The refusal of `name`.
    fn unknown(name: String) -> ParseHealthError;

    /// Go's constants of this type, from the reference file.
    fn go(names: Names) -> Vec<Name>;

    /// The name of the Go constant the variant is the port of. A new
    /// variant does not compile until it is given one.
    fn go_identifier(self) -> &'static str;
}

impl Named for HealthState {
    type Other = HealthCondition;

    const LISTED: &'static [Self] = &STATES;

    const KIND: &'static str = "state";

    fn unknown(name: String) -> ParseHealthError {
        ParseHealthError::UnknownState(name)
    }

    fn go(names: Names) -> Vec<Name> {
        names.states
    }

    fn go_identifier(self) -> &'static str {
        match self {
            Self::Ok => "HealthOK",
            Self::Degraded => "HealthDegraded",
            Self::Failed => "HealthFailed",
        }
    }
}

impl Named for HealthCondition {
    type Other = HealthState;

    const LISTED: &'static [Self] = &CONDITIONS;

    const KIND: &'static str = "condition";

    fn unknown(name: String) -> ParseHealthError {
        ParseHealthError::UnknownCondition(name)
    }

    fn go(names: Names) -> Vec<Name> {
        names.conditions
    }

    fn go_identifier(self) -> &'static str {
        match self {
            Self::ErasureOverdue => "ConditionErasureOverdue",
            Self::ReaderFailing => "ConditionReaderFailing",
            Self::ReaderStopped => "ConditionReaderStopped",
            Self::ReplicaOnWritableConnection => "ConditionReplicaOnWritableConnection",
            Self::WritesRefused => "ConditionWritesRefused",
            Self::PrimaryUnreachable => "ConditionPrimaryUnreachable",
            Self::ReplicaUnreachable => "ConditionReplicaUnreachable",
            Self::EndpointCheckFailed => "ConditionEndpointCheckFailed",
            Self::ReplicaMissedReadDeadline => "ConditionReplicaMissedReadDeadline",
            Self::HoleOpen => "ConditionHoleOpen",
            Self::CheckpointsNotAdvancing => "ConditionCheckpointsNotAdvancing",
            Self::NotStreamingFromPrimary => "ConditionNotStreamingFromPrimary",
            Self::NotStarted => "ConditionNotStarted",
            Self::Closed => "ConditionClosed",
        }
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
    assert_eq!(STATES.map(HealthState::go_identifier).to_vec(), go_names);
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
    assert_eq!(
        CONDITIONS.map(HealthCondition::go_identifier).to_vec(),
        go_names
    );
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

/// Each variant's string is Go's, is written as a string is, and parses
/// back to the variant.
fn assert_strings_are_gos<T: Named>() {
    let go = T::go(golden());
    assert_eq!(go.len(), T::LISTED.len());
    for (&variant, go) in T::LISTED.iter().zip(&go) {
        assert_eq!(variant.go_name(), go.value, "{}", go.name);
        assert_eq!(variant.to_string(), go.value, "{}", go.name);
        assert_same_formatting(&variant, &go.value);
        assert_eq!(go.value.parse::<T>(), Ok(variant), "{}", go.name);
    }
}

#[test]
fn given_each_state_then_its_string_is_gos_and_parses_back_to_it() {
    assert_strings_are_gos::<HealthState>();
}

#[test]
fn given_each_condition_then_its_string_is_gos_and_parses_back_to_it() {
    assert_strings_are_gos::<HealthCondition>();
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

/// Every string near a variant's name that is no variant's name is refused,
/// naming it.
fn assert_near_misses_refused<T: Named>() {
    let known: HashSet<&str> = T::LISTED.iter().map(|variant| variant.go_name()).collect();
    let mut refused = 0;
    for variant in T::LISTED {
        for text in near_misses(variant.go_name()) {
            if known.contains(text.as_str()) {
                continue;
            }
            assert_eq!(text.parse::<T>(), Err(T::unknown(text.clone())), "{text:?}");
            refused += 1;
        }
    }
    assert!(
        refused > T::LISTED.len() * 15,
        "the near misses were tried: {refused}"
    );
}

#[test]
fn given_a_string_near_a_state_when_parsed_then_it_is_refused_naming_it() {
    assert_near_misses_refused::<HealthState>();
}

#[test]
fn given_a_string_near_a_condition_when_parsed_then_it_is_refused_naming_it() {
    assert_near_misses_refused::<HealthCondition>();
}

/// The other enum's names, Go's identifiers and the variants' Rust names
/// are refused.
fn assert_other_names_refused<T: Named>() {
    for &variant in T::LISTED {
        let name = variant.go_name();
        assert!(
            name.parse::<T::Other>().is_err(),
            "{name} is not a {}",
            T::Other::KIND
        );
        let go_name = variant.go_identifier();
        assert!(
            go_name.parse::<T>().is_err(),
            "{go_name} is Go's identifier"
        );
        let variant = format!("{variant:?}");
        assert!(
            variant.parse::<T>().is_err(),
            "{variant} is the variant's name"
        );
    }
}

#[test]
fn given_a_name_that_is_not_a_states_string_when_parsed_then_it_is_refused() {
    assert_other_names_refused::<HealthState>();
}

#[test]
fn given_a_name_that_is_not_a_conditions_string_when_parsed_then_it_is_refused() {
    assert_other_names_refused::<HealthCondition>();
}

/// The refusal of `unknown` is `text`, and every refusal quotes the string
/// it names.
fn assert_unknown_named<T: Named>(unknown: &str, text: &str) {
    let error = unknown.parse::<T>().expect_err("not a name");
    assert_eq!(error, T::unknown(unknown.to_owned()));
    assert_eq!(error.to_string(), text);
    let prefix = format!("unknown health {}", T::KIND);
    let empty = "".parse::<T>().expect_err("the empty string is not a name");
    assert_eq!(empty.to_string(), format!(r#"{prefix} """#));
    let quoted = T::unknown("a\"b\n".to_owned());
    assert_eq!(quoted.to_string(), format!(r#"{prefix} "a\"b\n""#));
    // An apostrophe and a letter outside ASCII are written as they are.
    let accented = T::unknown("d'été".to_owned());
    assert_eq!(accented.to_string(), format!(r#"{prefix} "d'été""#));
    let parsed = "d'été".parse::<T>();
    assert_eq!(parsed, Err(accented));
    let standard: &dyn std::error::Error = &error;
    assert!(standard.source().is_none());
}

#[test]
fn given_an_unknown_state_then_the_error_names_the_string() {
    assert_unknown_named::<HealthState>("unwell", r#"unknown health state "unwell""#);
}

#[test]
fn given_an_unknown_condition_then_the_error_names_the_string() {
    assert_unknown_named::<HealthCondition>("on_fire", r#"unknown health condition "on_fire""#);
}
