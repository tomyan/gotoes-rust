//! Go's `erasure_overdue` rule and the text of its detail, over plain
//! durations and times: the alert threshold, `erasureOverdueAlerting`
//! (`postgresstore/health_evaluate.go`) and `describeErasureOverdue`
//! (`postgresstore/health_details.go`), at commit 8fb72a1, with the
//! duration and the time in the layouts Go writes them in. The PostgreSQL
//! store applies them to a [`ReaderFailure`](crate::ReaderFailure)'s
//! measurements; the `SQLite` store, which compiles this file from
//! `gotoes-postgres/src/` with `#[path]`, to its own erasure runs' (founder
//! decision 115), so that a change to Go's rule or text is one edit
//! (factoring finding 192). Every item here is used by both crates.

use std::time::Duration;

use time::OffsetDateTime;

#[cfg(test)]
#[path = "erasure_overdue/tests.rs"]
mod tests;

/// How long the oldest row due for erasure may have been due, at a failed
/// run and the one before it, before `erasure_overdue` is set and the
/// PostgreSQL store's default handler logs the run at Error and not Warn:
/// one hour. Go's `erasureOverdueAlert`
/// (`postgresstore/shared_reader_erasure.go`, founder decision
/// 2026-10-14), which says it was chosen, not measured: sixty runs of the
/// erasure loop.
pub(crate) const ERASURE_OVERDUE_ALERT: Duration = Duration::from_hours(1);

/// Whether a failed erasure run alerts: when it measured an age
/// (`overdue`), that age and the one the failed run before it measured
/// (`previous`, zero when there was none or it measured none) are both
/// over [`ERASURE_OVERDUE_ALERT`]; when it measured none, the failed runs
/// have `lasted` over it. Go: `erasureOverdueAlerting`.
pub(crate) fn alerting(overdue: Option<Duration>, previous: Duration, lasted: Duration) -> bool {
    match overdue {
        Some(age) => age > ERASURE_OVERDUE_ALERT && previous > ERASURE_OVERDUE_ALERT,
        None => lasted > ERASURE_OVERDUE_ALERT,
    }
}

/// The detail of `erasure_overdue`: the two runs' measurements, or, when
/// this run measured none (`overdue` `None`), since when the runs have
/// failed. Go: `describeErasureOverdue`.
pub(crate) fn detail(
    overdue: Option<Duration>,
    previous: Duration,
    since: OffsetDateTime,
) -> String {
    match overdue {
        Some(overdue) => format!(
            "the oldest row due for erasure was overdue by {} at a failed run, and by {} at the failed run before it",
            go_seconds(overdue),
            go_seconds(previous),
        ),
        None => format!(
            "the oldest row due for erasure could not be measured, and erasure runs have failed since {}",
            format_rfc3339(since)
        ),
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
pub(crate) fn format_rfc3339(time: OffsetDateTime) -> String {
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
