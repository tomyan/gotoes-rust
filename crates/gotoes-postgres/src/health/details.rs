//! The details of a store's health reasons: a sentence naming the source
//! and the SQLSTATE where there is one, built once, when the input is first
//! recorded. Go: `describeFirstFailure` and `describeSQLState`
//! (`health_details.go`) at commit d9c89c7.

use crate::{ReaderFailure, ReaderFailureCause};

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

/// `SQLSTATE <code>`, as Go names a refusal.
pub(crate) fn sqlstate_text(code: &str) -> String {
    format!("SQLSTATE {code}")
}
