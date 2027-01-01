//! The text of the `erasure_overdue` reason's detail, as Go writes it:
//! `describeErasureOverdue` (`postgresstore/health_details.go`, commit
//! 8fb72a1), with a duration and a time in Go's layouts. `go_seconds` and
//! `format_rfc3339` are copies of the PostgreSQL store's
//! (`gotoes-postgres`, `health/details.rs` and `go_time.rs`), which are
//! crate-private there (`TIDY.md`, "2027-01-01, slice SQ3").

use std::time::Duration;

use time::OffsetDateTime;

/// The detail: the two runs' measurements, or, when this run measured
/// none (`overdue` `None`), since when the runs have failed. Go:
/// `describeErasureOverdue`.
pub(super) fn erasure_overdue(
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
pub(super) fn go_seconds(duration: Duration) -> String {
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
pub(super) fn format_rfc3339(time: OffsetDateTime) -> String {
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
