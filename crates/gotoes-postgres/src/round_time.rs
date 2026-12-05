//! A start by time rounded to the microsecond, the precision of a
//! `PostgreSQL` timestamp, so that the read compares with one value. Go:
//! `roundFromTime` (`postgresstore/query_match.go`) at commit d9c89c7.

use gotoes::Start;
use time::OffsetDateTime;

#[cfg(test)]
mod tests;

/// `start` with a time rounded to the nearest microsecond, a half up, as
/// Go's `Time.Round(time.Microsecond)` rounds; any other start as it is.
pub(crate) fn round_time_start(start: Start) -> Start {
    let Start::Time(time) = start else {
        return start;
    };
    Start::Time(round_to_microsecond(time))
}

/// `time` rounded to the nearest microsecond, a half up. A time whose
/// rounding passes the last time `OffsetDateTime` holds is kept.
fn round_to_microsecond(time: OffsetDateTime) -> OffsetDateTime {
    let nanoseconds = time.unix_timestamp_nanos();
    let below = nanoseconds - nanoseconds.rem_euclid(1_000);
    let rounded = if nanoseconds - below < 500 {
        below
    } else {
        below + 1_000
    };
    OffsetDateTime::from_unix_timestamp_nanos(rounded).unwrap_or(time)
}
