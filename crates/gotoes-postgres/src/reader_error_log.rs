//! What the default handler of reader errors logs for a [`ReaderFailure`]:
//! the level and the message; the attributes are in the tests'
//! `record.rs`, which hold them to Go's. Port of `logReaderError`,
//! `logErasureError` and `readerErrorMessage` of Go's
//! `postgresstore/reader_error.go`, and of the two rules they call,
//! `problemEscalated` and `erasureOverdueAlerting`
//! (`postgresstore/health_evaluate.go`). Nothing here logs: the functions
//! return what Go passes to its logger.

use std::time::{Duration, Instant};

use crate::reader_failure::go_age;
use crate::{ErasureOverdue, LogLevel, Next, ReaderFailure, ReaderStep};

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

/// Says whether a problem that began at `since` has lasted
/// [`READER_ERROR_ESCALATION`] at `at`. It is the rule for logging a
/// recoverable attempt at Error. Go's `problemEscalated`, whose
/// `at.Sub(since)` uses the monotonic readings Go's times carry; here the
/// times are monotonic readings (founder decision 29). `at` before `since`
/// counts as no time.
pub(crate) fn problem_escalated(since: Instant, at: Instant) -> bool {
    at.saturating_duration_since(since) >= READER_ERROR_ESCALATION
}

/// Says whether a failed erasure run is one the default handler logs at
/// Error: this run and the previous failed run each measured the oldest
/// row due for erasure as due longer than [`ERASURE_OVERDUE_ALERT`], or,
/// when this run could not measure it, the runs have been failing longer
/// than that. False for every other step, which has no measurement, as Go's
/// zero values give. Go's `erasureOverdueAlerting`.
pub(crate) fn erasure_overdue_alerting(failure: &ReaderFailure) -> bool {
    let ReaderStep::Erase(report) = failure.step else {
        return false;
    };
    if report.overdue == ErasureOverdue::Unknown {
        return failure.age() > ERASURE_OVERDUE_ALERT;
    }
    go_age(Some(report.overdue)) > ERASURE_OVERDUE_ALERT
        && go_age(report.previous) > ERASURE_OVERDUE_ALERT
}

/// The level the default handler logs `failure` at: an unrecoverable
/// failure at Error; a failed erasure run at Error when
/// [`erasure_overdue_alerting`] says so, otherwise at Warn; another
/// recoverable failure at Warn, or at Error once its problem has lasted
/// [`READER_ERROR_ESCALATION`]. The levels of Go's `logReaderError` and
/// `logErasureError`.
pub(crate) fn default_log_level(failure: &ReaderFailure) -> LogLevel {
    let at_error = match (failure.next, failure.step) {
        (Next::Stopped, _) => true,
        (Next::RetryIn(_), ReaderStep::Erase(_)) => erasure_overdue_alerting(failure),
        (Next::RetryIn(_), _) => problem_escalated(failure.since_instant, failure.at_instant),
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

/// The message the default handler logs `failure` with: the stopped
/// reader's for an unrecoverable failure, otherwise the step's.
pub(crate) fn default_log_message(failure: &ReaderFailure) -> &'static str {
    match failure.next {
        Next::Stopped => READER_STOPPED_MESSAGE,
        Next::RetryIn(_) => reader_error_message(failure.step),
    }
}

#[cfg(test)]
mod table_tests;
#[cfg(test)]
pub(crate) mod tests;
