//! The details of a store's health reasons: a sentence naming the source
//! and the SQLSTATE where there is one, built once, when the input is first
//! recorded. Go: `describeFirstFailure`, `describeSQLState` and
//! `describeCause` (`health_details.go`) at commit d9c89c7.

use std::time::Duration;

use time::OffsetDateTime;

use crate::{ErasureOverdue, ErasureReport, ReaderFailure, ReaderFailureCause, ReaderStep};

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
        ReaderStep::Erase(ErasureReport {
            overdue: ErasureOverdue::Unknown,
            ..
        }) => {
            return format!(
                "the oldest row due for erasure could not be measured, and erasure runs have failed since {}",
                rfc3339(failure.since)
            );
        }
        ReaderStep::Erase(report) => (report.overdue, report.previous),
        _ => (ErasureOverdue::NotDue, None),
    };
    format!(
        "the oldest row due for erasure was overdue by {} at a failed run, and by {} at the failed run before it",
        go_seconds(age(Some(overdue))),
        go_seconds(age(previous)),
    )
}

/// The age Go's duration field holds for a measurement: zero for none.
const fn age(measured: Option<ErasureOverdue>) -> Duration {
    match measured {
        Some(ErasureOverdue::By(age)) => age,
        _ => Duration::ZERO,
    }
}

/// `duration` rounded to the second, halves away from zero, and written as
/// Go writes a `time.Duration`: `0s`, `45s`, `1m5s`, `1h55m0s`. Go:
/// `d.Round(time.Second).String()`.
pub(crate) fn go_seconds(duration: Duration) -> String {
    let seconds = duration.as_secs() + u64::from(duration.subsec_nanos() >= 500_000_000);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m{seconds}s"),
        _ => format!("{hours}h{minutes}m{seconds}s"),
    }
}

/// `time` as Go's `time.RFC3339` layout writes it: to the second, with
/// `Z` for UTC and the offset otherwise.
pub(crate) fn rfc3339(time: OffsetDateTime) -> String {
    let offset = time.offset();
    let zone = if offset.is_utc() {
        "Z".to_owned()
    } else {
        let sign = if offset.is_negative() { '-' } else { '+' };
        format!(
            "{sign}{:02}:{:02}",
            offset.whole_hours().unsigned_abs(),
            offset.minutes_past_hour().unsigned_abs()
        )
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{zone}",
        time.year(),
        u8::from(time.month()),
        time.day(),
        time.hour(),
        time.minute(),
        time.second(),
    )
}
