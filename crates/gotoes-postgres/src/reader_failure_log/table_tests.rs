//! The default handler's record against Go, case by case.
//! `golden/postgres_reader_error.json` records what Go's `logReaderError`
//! passes to its logger: under `levels`, the level, message and attribute
//! keys for every step, stopped or not, each duration around the two
//! thresholds and each combination of the three erasure fields; under
//! `records`, whole records with every attribute's value.

use std::collections::BTreeSet;

use std::num::NonZeroU32;

use super::tests::record::{LogValue, default_log_record};
use crate::erasure_overdue::ERASURE_OVERDUE_ALERT;
use crate::reader_failure::golden_tests::{
    Attribute, LevelCase, NOT_DUE, after, cause, golden, instant_of, moment, nanoseconds, next,
    report, since, step_with, watermark,
};
use crate::reader_failure_log::{LogLevel, READER_ERROR_ESCALATION, default_log_level};
use crate::table_name::tests::table_name;
use crate::{Next, ReaderFailure, ReaderStep};

/// The name Go's `slog.Level.String` gives each level, matched with no
/// wildcard.
fn go_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Warn => "WARN",
        LogLevel::Error => "ERROR",
    }
}

/// The `ReaderFailure` the generator's `zzLevels` builds for a case.
fn reader_error(case: &LevelCase) -> ReaderFailure {
    let (step_name, unrecoverable, lasted, overdue, previous, unknown, ..) = case;
    ReaderFailure {
        table: table_name("quote_events"),
        cause: cause("carrier database refused the connection"),
        watermark: watermark(7),
        since: since(),
        at: after(*lasted),
        attempt: NonZeroU32::new(4).expect("not zero"),
        step: step_with(step_name, report(*overdue, *previous, *unknown)),
        next: next(8_000_000_000, *unrecoverable),
        since_instant: instant_of(since()),
        at_instant: instant_of(after(*lasted)),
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
            input.next == Next::Stopped,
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

/// The Rust value of an attribute the generator wrote, for a record of a
/// failure at `step`. Go logs the step as its name; the Rust record holds
/// the step, so a step attribute is `step` once its name is checked.
fn value(attribute: &Attribute, step: ReaderStep) -> LogValue {
    let text = || attribute.value.as_str().expect("a string").to_owned();
    let number = || attribute.value.as_i64().expect("a whole number");
    match attribute.kind.as_str() {
        "string" => LogValue::Text(text()),
        "int" => LogValue::Int(number()),
        "duration" => LogValue::Duration(nanoseconds(number())),
        "time" => LogValue::Time(moment(&text())),
        "step" => {
            assert_eq!(text(), step.as_str());
            LogValue::Step(step)
        }
        "error" => LogValue::Error(text()),
        other => panic!("the generator wrote no such kind: {other}"),
    }
}

// Go: logReaderError and logErasureError, captured by the generator.
#[test]
fn given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order() {
    let records = golden().records;
    let mut steps = BTreeSet::new();
    // A watermark below 0 has no Rust form (decision 25, slice I5b).
    let with_rust_form: Vec<_> = records
        .iter()
        .filter(|record| record.input.watermark >= 0)
        .collect();
    for record in &with_rust_form {
        let input = record.input.to_rust();
        let logged = default_log_record(&input);
        let expected: Vec<(&str, LogValue)> = record
            .attributes
            .iter()
            .map(|attribute| (attribute.key.as_str(), value(attribute, input.step)))
            .collect();

        assert_eq!(go_name(logged.level), record.level, "{}", record.name);
        assert_eq!(logged.message, record.message, "{}", record.name);
        assert_eq!(logged.attributes, expected, "{}", record.name);
        steps.insert(input.step.as_str());
    }
    assert_eq!((records.len(), with_rust_form.len()), (15, 12));
    assert_eq!(
        steps,
        BTreeSet::from(["read", "fill", "checkpoint", "erase"])
    );
    assert_eq!(ReaderStep::Erase(NOT_DUE).as_str(), "erase");
}

// Go: logReaderError and logErasureError, captured by the generator, for
// the 3 whole records whose watermark is -3, which has no Rust form
// (decision 25, slice I5b). Every other attribute still has Go's key and
// value: they are the only records with a time below the microsecond,
// attempt 9, a retry of 90 s and overdue ages of 120 s and 180 s.
#[test]
fn given_the_whole_records_with_a_watermark_below_zero_then_every_other_attribute_is_gos() {
    let records = golden().records;
    let without_form: Vec<_> = records
        .iter()
        .filter(|record| record.input.watermark < 0)
        .collect();
    for record in &without_form {
        let input = record.input.to_rust_with_watermark(None);
        let logged = default_log_record(&input);
        let other_than_watermark = |(key, _): &(&str, LogValue)| *key != "watermark";
        let expected: Vec<(&str, LogValue)> = record
            .attributes
            .iter()
            .map(|attribute| (attribute.key.as_str(), value(attribute, input.step)))
            .filter(other_than_watermark)
            .collect();
        let attributes: Vec<_> = logged
            .attributes
            .into_iter()
            .filter(other_than_watermark)
            .collect();

        assert_eq!(go_name(logged.level), record.level, "{}", record.name);
        assert_eq!(logged.message, record.message, "{}", record.name);
        assert_eq!(attributes, expected, "{}", record.name);
    }
    assert_eq!(without_form.len(), 3);
}
