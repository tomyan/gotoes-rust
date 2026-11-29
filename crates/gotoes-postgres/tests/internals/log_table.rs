//! The default handler's record against Go, case by case.
//! `golden/postgres_reader_error.json` records what Go's `logReaderError`
//! passes to its logger: under `levels`, the level, message and attribute
//! keys for every step, stopped or not, each duration around the two
//! thresholds and each combination of the three erasure fields; under
//! `records`, whole records with every attribute's value.

use std::collections::BTreeSet;

use crate::golden::{Attribute, LevelCase, after, cause, golden, moment, nanoseconds, since, step};
use crate::reader_error_log::{
    ERASURE_OVERDUE_ALERT, LogLevel, LogValue, READER_ERROR_ESCALATION, default_log_level,
    default_log_record,
};
use gotoes_postgres::{ReaderError, ReaderErrorCause, ReaderStep};

/// The name Go's `slog.Level.String` gives each level, matched with no
/// wildcard.
fn go_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Warn => "WARN",
        LogLevel::Error => "ERROR",
    }
}

/// The `ReaderError` the generator's `zzLevels` builds for a case.
fn reader_error(case: &LevelCase) -> ReaderError {
    let (step_name, unrecoverable, lasted, overdue, previous, unknown, ..) = case;
    ReaderError {
        table: "quote_events".to_owned(),
        err: cause("carrier database refused the connection"),
        watermark: 7,
        since: since(),
        at: after(*lasted),
        attempt: 4,
        retry_in: nanoseconds(8_000_000_000),
        step: step(step_name),
        erasure_overdue: nanoseconds(*overdue),
        erasure_overdue_unknown: *unknown,
        erasure_overdue_previous: nanoseconds(*previous),
        unrecoverable: *unrecoverable,
    }
}

// Go: logReaderError and logErasureError, captured by the generator.
#[test]
fn given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos() {
    let table = golden().levels;
    let mut seen = BTreeSet::new();
    for case in &table.cases {
        let input = reader_error(case);
        let record = default_log_record(&input);
        let keys: Vec<&str> = record.attributes.iter().map(|(key, _)| *key).collect();

        assert_eq!(go_name(record.level), case.6, "level of {case:?}");
        assert_eq!(
            go_name(default_log_level(&input)),
            case.6,
            "level alone of {case:?}"
        );
        assert_eq!(
            record.message, table.messages[case.7],
            "message of {case:?}"
        );
        assert_eq!(
            keys.join(","),
            table.attribute_keys[case.8],
            "keys of {case:?}"
        );
        seen.insert((
            input.step.as_str(),
            input.unrecoverable,
            go_name(record.level),
        ));
    }
    // 4 steps, stopped or not, 11 durations, 4 x 4 measurements, known or not.
    assert_eq!(table.cases.len(), 4 * 2 * 11 * 16 * 2);
    // Every step is seen at both levels while running and at Error stopped.
    assert_eq!(seen.len(), 4 * 3, "{seen:?}");
}

// The table's durations are placed around Go's thresholds; this fails if
// the Rust constants are not the values the generator read from Go.
#[test]
fn given_the_thresholds_then_they_are_gos() {
    let constants = golden().constants;
    assert_eq!(
        READER_ERROR_ESCALATION,
        nanoseconds(constants["reader_error_escalation_ns"])
    );
    assert_eq!(
        ERASURE_OVERDUE_ALERT,
        nanoseconds(constants["erasure_overdue_alert_ns"])
    );
}

/// The Rust value of an attribute the generator wrote.
fn value(attribute: &Attribute) -> LogValue {
    let text = || attribute.value.as_str().expect("a string").to_owned();
    let number = || attribute.value.as_i64().expect("a whole number");
    match attribute.kind.as_str() {
        "string" => LogValue::Text(text()),
        "int" => LogValue::Int(number()),
        "duration" => LogValue::Duration(nanoseconds(number())),
        "time" => LogValue::Time(moment(&text())),
        "step" => LogValue::Step(step(&text())),
        "error" => LogValue::Error(text()),
        other => panic!("the generator wrote no such kind: {other}"),
    }
}

/// `input` with a cause that also holds a SQLSTATE, as every failure the
/// server reports does. Go logs the error's text, so the record is the same.
fn with_sqlstate(input: &ReaderError) -> ReaderError {
    ReaderError {
        err: ReaderErrorCause {
            sqlstate: Some("57P01".to_owned()),
            ..input.err.clone()
        },
        ..input.clone()
    }
}

// Go: logReaderError and logErasureError, captured by the generator.
#[test]
fn given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order() {
    let records = golden().records;
    let mut steps = BTreeSet::new();
    for record in &records {
        let input = record.input.to_rust();
        let logged = default_log_record(&input);
        let expected: Vec<(&str, LogValue)> = record
            .attributes
            .iter()
            .map(|attribute| (attribute.key.as_str(), value(attribute)))
            .collect();

        assert_eq!(go_name(logged.level), record.level, "{}", record.name);
        assert_eq!(logged.message, record.message, "{}", record.name);
        assert_eq!(logged.attributes, expected, "{}", record.name);
        steps.insert(input.step.as_str());
    }
    assert_eq!(records.len(), 15);
    assert_eq!(
        steps,
        BTreeSet::from(["read", "fill", "checkpoint", "erase"])
    );
    assert_eq!(ReaderStep::Erase.as_str(), "erase");
}

// Go: logReaderError logs the error's text, so a cause that also holds a
// SQLSTATE gives the record of the same cause without one.
#[test]
fn given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing() {
    for record in &golden().records {
        let input = record.input.to_rust();
        let logged = default_log_record(&with_sqlstate(&input));
        assert_eq!(logged, default_log_record(&input), "{}", record.name);
    }
}
