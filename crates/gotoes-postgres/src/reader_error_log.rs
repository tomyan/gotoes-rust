//! What the default handler of reader errors logs for a [`ReaderError`]:
//! the level, the message and the attributes. Port of `logReaderError`,
//! `logErasureError` and `readerErrorMessage` of Go's
//! `postgresstore/reader_error.go`, and of the two rules they call,
//! `problemEscalated` and `erasureOverdueAlerting`
//! (`postgresstore/health_evaluate.go`). Nothing here logs: the functions
//! return the record Go passes to its logger.

use std::time::Duration;

use time::OffsetDateTime;

use crate::{ErasureOverdue, ErasureReport, Next, ReaderError, ReaderStep};

/// How long a problem lasts before the default handler logs its attempts
/// at Error and not Warn: five minutes. Go's `readerErrorEscalation`
/// (`postgresstore/reader_error.go`), which says it was chosen, not
/// measured: past the first seven retries (about two minutes) and longer
/// than a database restart or a replica's failover usually takes.
pub(crate) const READER_ERROR_ESCALATION: Duration = Duration::from_mins(5);

/// How long the oldest row due for erasure may have been due before the
/// default handler logs a failed run at Error and not Warn: one hour. Go's
/// `erasureOverdueAlert` (`postgresstore/shared_reader_erasure.go`, founder
/// decision 2026-10-14), which says it was chosen, not measured: sixty runs
/// of the erasure loop.
pub(crate) const ERASURE_OVERDUE_ALERT: Duration = Duration::from_hours(1);

/// The message of the record for an unrecoverable failure.
pub(crate) const READER_STOPPED_MESSAGE: &str =
    "shared reader stopped: retrying cannot fix the failure; live reads return it until Close";

/// The level the default handler logs a reader error at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogLevel {
    /// Go's `slog.LevelWarn`.
    Warn,
    /// Go's `slog.LevelError`.
    Error,
}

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

/// Says whether a problem that began at `since` has lasted
/// [`READER_ERROR_ESCALATION`] at `at`. It is the rule for logging a
/// recoverable attempt at Error. Go's `problemEscalated`. The time lasted
/// is the difference of two wall-clock times: Go's `at.Sub(since)` uses
/// the monotonic readings its times carry when both have one, which these
/// times do not have (`MAPPING.md`, slice P9).
pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bool {
    at - since >= READER_ERROR_ESCALATION
}

/// Says whether a failed erasure run is one the default handler logs at
/// Error: this run and the previous failed run each measured the oldest
/// row due for erasure as due longer than [`ERASURE_OVERDUE_ALERT`], or,
/// when this run could not measure it, the runs have been failing longer
/// than that. False for every other step, which has no measurement, as Go's
/// zero values give. Go's `erasureOverdueAlerting`.
pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
    let ReaderStep::Erase(report) = reader_error.step else {
        return false;
    };
    if report.overdue == ErasureOverdue::Unknown {
        return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
    }
    overdue_age(Some(report.overdue)) > ERASURE_OVERDUE_ALERT
        && overdue_age(report.previous) > ERASURE_OVERDUE_ALERT
}

/// The age Go's duration field holds for a measurement: zero when no row
/// is due, when the measurement failed, and, for the previous run, when
/// there was none.
fn overdue_age(measured: Option<ErasureOverdue>) -> Duration {
    match measured {
        Some(ErasureOverdue::By(age)) => age,
        Some(ErasureOverdue::NotDue | ErasureOverdue::Unknown) | None => Duration::ZERO,
    }
}

/// The level the default handler logs `reader_error` at: an unrecoverable
/// failure at Error; a failed erasure run at Error when
/// [`erasure_overdue_alerting`] says so, otherwise at Warn; another
/// recoverable failure at Warn, or at Error once its problem has lasted
/// [`READER_ERROR_ESCALATION`]. The levels of Go's `logReaderError` and
/// `logErasureError`.
pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
    let at_error = match (reader_error.next, reader_error.step) {
        (Next::Stopped, _) => true,
        (Next::RetryIn(_), ReaderStep::Erase(_)) => erasure_overdue_alerting(reader_error),
        (Next::RetryIn(_), _) => problem_escalated(reader_error.since, reader_error.at),
    };
    if at_error {
        LogLevel::Error
    } else {
        LogLevel::Warn
    }
}

/// The default handler's message for a recoverable failure at `step`. Go's
/// `readerErrorMessage`.
pub(crate) fn reader_error_message(step: ReaderStep) -> &'static str {
    match step {
        ReaderStep::Checkpoint => {
            "shared reader could not load the persisted watermark or record its checkpoint; live reads go on and it tries again"
        }
        ReaderStep::Erase(_) => {
            "store could not erase expired events; it tries again at the next run, and overdue says how long the oldest row due for erasure has waited"
        }
        ReaderStep::Read | ReaderStep::Fill => {
            "shared reader could not advance the watermark; live reads wait and it tries again"
        }
    }
}

/// The record the default handler logs for `reader_error`: the level,
/// message and attributes Go's `logReaderError` passes to its logger.
pub(crate) fn default_log_record(reader_error: &ReaderError) -> LogRecord {
    let message = reader_error_message(reader_error.step);
    let (message, attributes) = match (reader_error.next, reader_error.step) {
        (Next::Stopped, _) => (READER_STOPPED_MESSAGE, stopped_attributes(reader_error)),
        (Next::RetryIn(delay), ReaderStep::Erase(report)) => {
            (message, erasure_attributes(reader_error, report, delay))
        }
        (Next::RetryIn(delay), _) => (message, retried_attributes(reader_error, delay)),
    };
    LogRecord {
        level: default_log_level(reader_error),
        message,
        attributes,
    }
}

type Attributes = Vec<(&'static str, LogValue)>;

fn table(reader_error: &ReaderError) -> LogValue {
    LogValue::Text(reader_error.table.to_string())
}

fn error(reader_error: &ReaderError) -> LogValue {
    LogValue::Error(reader_error.cause.to_string())
}

/// The attributes for an unrecoverable failure.
fn stopped_attributes(reader_error: &ReaderError) -> Attributes {
    vec![
        ("table", table(reader_error)),
        ("watermark", LogValue::Int(reader_error.watermark)),
        ("error", error(reader_error)),
    ]
}

/// The attributes for a recoverable failure of the reader or the
/// checkpoint.
fn retried_attributes(reader_error: &ReaderError, retry_in: Duration) -> Attributes {
    vec![
        ("table", table(reader_error)),
        ("watermark", LogValue::Int(reader_error.watermark)),
        (
            "attempt",
            LogValue::Int(i64::from(reader_error.attempt.get())),
        ),
        ("step", LogValue::Step(reader_error.step)),
        ("since", LogValue::Time(reader_error.since)),
        ("retry_in", LogValue::Duration(retry_in)),
        ("error", error(reader_error)),
    ]
}

/// The attributes for a failed erasure run. `overdue` is the text
/// `unknown` when the age could not be measured. Go's `logErasureError`.
fn erasure_attributes(
    reader_error: &ReaderError,
    report: ErasureReport,
    retry_in: Duration,
) -> Attributes {
    let overdue = if report.overdue == ErasureOverdue::Unknown {
        LogValue::Text("unknown".to_owned())
    } else {
        LogValue::Duration(overdue_age(Some(report.overdue)))
    };
    let previous = LogValue::Duration(overdue_age(report.previous));
    vec![
        ("table", table(reader_error)),
        ("overdue", overdue),
        ("previous_overdue", previous),
        (
            "attempt",
            LogValue::Int(i64::from(reader_error.attempt.get())),
        ),
        ("since", LogValue::Time(reader_error.since)),
        ("retry_in", LogValue::Duration(retry_in)),
        ("step", LogValue::Step(reader_error.step)),
        ("error", error(reader_error)),
    ]
}

#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;
