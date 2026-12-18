//! The record Go's default `OnReaderError` passes to its logger for a
//! [`ReaderFailure`]: the level, the message and the attributes, which
//! the tests of this module hold to Go's. The store does not log (founder
//! decision 72); a handler is given the level and the message
//! (`ReaderFailure::log_level`, `ReaderFailure::log_message`), so the
//! attributes are the tests' alone.

use std::time::Duration;

use gotoes::Seq;
use time::OffsetDateTime;

use crate::reader_failure::go_age;
use crate::reader_failure_log::{default_log_level, default_log_message};
use crate::{ErasureOverdue, ErasureReport, LogLevel, Next, ReaderFailure, ReaderStep};

/// The value of one attribute of a log record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LogValue {
    /// A string.
    Text(String),
    /// A whole number.
    Int(i64),
    /// A length of time.
    Duration(Duration),
    /// A moment.
    Time(OffsetDateTime),
    /// A step, logged in Go as its string value.
    Step(ReaderStep),
    /// The text of the attempt's error.
    Error(String),
}

/// The record the default handler logs for one reader error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LogRecord {
    /// The level.
    pub(crate) level: LogLevel,
    /// The message.
    pub(crate) message: &'static str,
    /// The attributes, in the order Go logs them.
    pub(crate) attributes: Vec<(&'static str, LogValue)>,
}

/// The record the default handler logs for `failure`: the level,
/// message and attributes Go's `logReaderError` passes to its logger.
pub(crate) fn default_log_record(failure: &ReaderFailure) -> LogRecord {
    let attributes = match (failure.next, failure.step) {
        (Next::Stopped, _) => stopped_attributes(failure),
        (Next::RetryIn(delay), ReaderStep::Erase(report)) => {
            erasure_attributes(failure, report, delay)
        }
        (Next::RetryIn(delay), _) => retried_attributes(failure, delay),
    };
    LogRecord {
        level: default_log_level(failure),
        message: default_log_message(failure),
        attributes,
    }
}

type Attributes = Vec<(&'static str, LogValue)>;

fn table(failure: &ReaderFailure) -> LogValue {
    LogValue::Text(failure.table.to_string())
}

/// The watermark as Go logs it: an integer, 0 for none.
fn watermark(failure: &ReaderFailure) -> LogValue {
    LogValue::Int(failure.watermark.map_or(0, Seq::get))
}

fn error(failure: &ReaderFailure) -> LogValue {
    LogValue::Error(failure.cause.to_string())
}

/// The attributes for an unrecoverable failure.
fn stopped_attributes(failure: &ReaderFailure) -> Attributes {
    vec![
        ("table", table(failure)),
        ("watermark", watermark(failure)),
        ("error", error(failure)),
    ]
}

/// The attributes for a recoverable failure of the reader or the
/// checkpoint.
fn retried_attributes(failure: &ReaderFailure, retry_in: Duration) -> Attributes {
    vec![
        ("table", table(failure)),
        ("watermark", watermark(failure)),
        ("attempt", LogValue::Int(i64::from(failure.attempt.get()))),
        ("step", LogValue::Step(failure.step)),
        ("since", LogValue::Time(failure.since)),
        ("retry_in", LogValue::Duration(retry_in)),
        ("error", error(failure)),
    ]
}

/// The attributes for a failed erasure run. `overdue` is the text
/// `unknown` when the age could not be measured. Go's `logErasureError`.
fn erasure_attributes(
    failure: &ReaderFailure,
    report: ErasureReport,
    retry_in: Duration,
) -> Attributes {
    let overdue = if report.overdue == ErasureOverdue::Unknown {
        LogValue::Text("unknown".to_owned())
    } else {
        LogValue::Duration(go_age(Some(report.overdue)))
    };
    let previous = LogValue::Duration(go_age(report.previous));
    vec![
        ("table", table(failure)),
        ("overdue", overdue),
        ("previous_overdue", previous),
        ("attempt", LogValue::Int(i64::from(failure.attempt.get()))),
        ("since", LogValue::Time(failure.since)),
        ("retry_in", LogValue::Duration(retry_in)),
        ("step", LogValue::Step(failure.step)),
        ("error", error(failure)),
    ]
}
