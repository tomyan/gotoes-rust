//! The details of a store's health reasons: a sentence naming the source
//! and the SQLSTATE where there is one, built once, when the input is first
//! recorded. Go: `describeFirstFailure`, `describeSQLState` and
//! `describeCause` (`health_details.go`) at commit d9c89c7.

use std::time::Duration;

use crate::erasure_overdue::detail;
use crate::reader_failure::go_ages;
use crate::{ReaderFailure, ReaderFailureCause, ReaderStep};

/// A problem's detail: its first failure's step and SQLSTATE, or its
/// error's text when it has none. Go: `describeFirstFailure`.
pub(crate) fn first_failure(failure: &ReaderFailure) -> String {
    match failure.cause.sqlstate() {
        Some(code) => format!(
            "first failure at step {}, SQLSTATE {}",
            failure.step,
            code.code()
        ),
        None => format!("first failure at step {}: {}", failure.step, failure.cause),
    }
}

/// A cause's SQLSTATE, or its text when it has none. Go:
/// `describeSQLState`.
pub(crate) fn sqlstate_of(cause: &ReaderFailureCause) -> String {
    cause
        .sqlstate()
        .map_or_else(|| cause.to_string(), |code| sqlstate_text(code.code()))
}

/// An endpoint's cause of being down, or `not reached` when none was
/// recorded. Go: `describeCause`.
pub(crate) fn cause(cause: Option<&dyn std::fmt::Display>) -> String {
    cause.map_or_else(|| "not reached".to_owned(), ToString::to_string)
}

/// `SQLSTATE <code>`, as Go names a refusal.
pub(crate) fn sqlstate_text(code: &str) -> String {
    format!("SQLSTATE {code}")
}

/// `erasure_overdue`'s detail: the two runs' measurements, or since when
/// the runs have failed when this one could not measure. Go:
/// `describeErasureOverdue`.
pub(crate) fn erasure_overdue(failure: &ReaderFailure) -> String {
    let (overdue, previous) = match failure.step {
        ReaderStep::Erase(report) => go_ages(report),
        _ => (Some(Duration::ZERO), Duration::ZERO),
    };
    detail(overdue, previous, failure.since)
}
