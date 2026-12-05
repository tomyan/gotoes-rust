//! The step names, the cause's text and values, and the erase step's
//! report. A cause holding a PostgreSQL error is tested in
//! `database_tests::reader_error_tests`, which can make one.

use std::collections::BTreeMap;
use std::error::Error;
use std::time::Duration;

use crate::reader_failure::golden_tests::{NOT_DUE, golden, steps};
use crate::{ErasureOverdue, ErasureReport, ReaderFailureCause, ReaderStep};

/// Each step with the name of its Go constant, matched with no wildcard so
/// that a new variant must be given one.
fn go_constant(step: ReaderStep) -> &'static str {
    match step {
        ReaderStep::Read => "ReaderStepRead",
        ReaderStep::Fill => "ReaderStepFill",
        ReaderStep::Checkpoint => "ReaderStepCheckpoint",
        ReaderStep::Erase(_) => "ReaderStepErase",
    }
}

const STEPS: [ReaderStep; 4] = [
    ReaderStep::Read,
    ReaderStep::Fill,
    ReaderStep::Checkpoint,
    ReaderStep::Erase(NOT_DUE),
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

// No Go test: Go's ReaderStep is a string, which %10s pads. Finding 63:
// the name is padded, as the other name types' are.
#[test]
fn given_a_width_then_the_step_s_name_is_padded() {
    let padded: Vec<String> = STEPS
        .into_iter()
        .map(|step| format!("[{step:>10}|{step:<6}|{step:^9}|{step:.2}]"))
        .collect();
    assert_eq!(
        padded,
        [
            "[      read|read  |  read   |re]",
            "[      fill|fill  |  fill   |fi]",
            "[checkpoint|checkpoint|checkpoint|ch]",
            "[     erase|erase |  erase  |er]",
        ]
    );
}

// The name is a constant, whatever the erase step's report holds.
#[test]
fn given_the_erase_step_with_any_report_then_its_name_is_erase_and_known_at_compile_time() {
    const NAME: &str = ReaderStep::Erase(NOT_DUE).as_str();
    let reports = [
        NOT_DUE,
        ErasureReport {
            overdue: ErasureOverdue::Unknown,
            previous: Some(ErasureOverdue::By(Duration::from_hours(2))),
        },
    ];
    assert_eq!(NAME, "erase");
    for report in reports {
        assert_eq!(ReaderStep::Erase(report).as_str(), "erase");
        assert_eq!(ReaderStep::Erase(report).to_string(), "erase");
        assert_eq!(steps(report)[3], ReaderStep::Erase(report));
    }
    assert_ne!(ReaderStep::Erase(reports[0]), ReaderStep::Erase(reports[1]));
}

#[test]
fn given_a_cause_then_it_is_displayed_as_its_text_and_its_source_is_its_error() {
    let text = "read quotes above sequence 7: connection refused";
    let cause = ReaderFailureCause::new(
        text.to_owned(),
        std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused"),
    );

    let source = cause.source().expect("the error value");
    let errors: Vec<String> = cause.errors().map(ToString::to_string).collect();

    assert_eq!(cause.to_string(), text);
    assert_eq!(source.to_string(), "connection refused");
    let io = source
        .downcast_ref::<std::io::Error>()
        .expect("the io error");
    assert_eq!(io.kind(), std::io::ErrorKind::ConnectionRefused);
    assert_eq!(errors, ["connection refused"]);
    assert_eq!(cause.sqlstate(), None);
}

#[test]
fn given_a_cause_when_cloned_then_the_clone_shares_its_error_values() {
    let cause = ReaderFailureCause::new("fill gap".to_owned(), std::io::Error::other("refused"));

    let clone = cause.clone();

    let first = cause.source().expect("a value");
    let second = clone.source().expect("a value");
    assert!(std::ptr::addr_eq(first, second));
    assert_eq!(clone.to_string(), cause.to_string());
}

// Go: eraseExpiredAndReport joins the run's error and the measurement's
// with errors.Join (shared_reader_erasure.go), whose text is the two texts
// separated by a line feed.
#[test]
fn given_a_failed_run_whose_measurement_failed_then_the_cause_holds_both_errors_in_gos_order() {
    let cause = ReaderFailureCause::joined(
        "erase expired events: connection reset",
        std::io::Error::other("connection reset"),
        "measure the oldest row due for erasure: connection reset",
        std::io::Error::other("measurement reset"),
    );

    let errors: Vec<String> = cause.errors().map(ToString::to_string).collect();

    assert_eq!(
        cause.to_string(),
        "erase expired events: connection reset\nmeasure the oldest row due for erasure: connection reset"
    );
    assert_eq!(errors, ["connection reset", "measurement reset"]);
    assert_eq!(
        cause.source().map(ToString::to_string).as_deref(),
        Some("connection reset")
    );
    assert_eq!(cause.sqlstate(), None);
}
