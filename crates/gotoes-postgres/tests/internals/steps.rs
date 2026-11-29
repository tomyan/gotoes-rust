//! The step names and the cause's text.

use std::collections::BTreeMap;

use gotoes_postgres::{ReaderErrorCause, ReaderStep};

use crate::golden::golden;

/// Each step with the name of its Go constant, matched with no wildcard so
/// that a new variant must be given one.
fn go_constant(step: ReaderStep) -> &'static str {
    match step {
        ReaderStep::Read => "ReaderStepRead",
        ReaderStep::Fill => "ReaderStepFill",
        ReaderStep::Checkpoint => "ReaderStepCheckpoint",
        ReaderStep::Erase => "ReaderStepErase",
    }
}

const STEPS: [ReaderStep; 4] = [
    ReaderStep::Read,
    ReaderStep::Fill,
    ReaderStep::Checkpoint,
    ReaderStep::Erase,
];

// The string values of Go's ReaderStep constants (reader_error.go), which
// the generator writes under "steps".
#[test]
fn given_each_step_then_its_name_is_the_string_value_of_the_go_constant() {
    let named: BTreeMap<String, String> = STEPS
        .into_iter()
        .map(|step| (go_constant(step).to_owned(), step.as_str().to_owned()))
        .collect();
    assert_eq!(named, golden().steps);
}

// Go's values, restated, so that the names are checked without the golden
// file as well: reader_error.go, the ReaderStep constants.
#[test]
fn given_each_step_then_it_is_displayed_as_its_name() {
    let displayed: Vec<String> = STEPS.into_iter().map(|step| step.to_string()).collect();
    assert_eq!(displayed, ["read", "fill", "checkpoint", "erase"]);
    let names: Vec<&str> = STEPS.into_iter().map(ReaderStep::as_str).collect();
    assert_eq!(names, ["read", "fill", "checkpoint", "erase"]);
}

#[test]
fn given_a_cause_then_it_is_displayed_as_its_text_and_has_no_source() {
    let cause = ReaderErrorCause {
        text: "read quotes above sequence 7: relation \"quote_events\" does not exist".to_owned(),
        sqlstate: Some("42P01".to_owned()),
    };
    assert_eq!(
        cause.to_string(),
        "read quotes above sequence 7: relation \"quote_events\" does not exist"
    );
    let as_standard: &dyn std::error::Error = &cause;
    assert!(as_standard.source().is_none());
}
