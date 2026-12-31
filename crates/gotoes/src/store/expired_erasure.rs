//! The erasure of expired events: how long past its expiry an event is
//! kept, how often a store runs the erasure, and the instant before which
//! an expiry is due (founder decision 109). Go keeps these once, in
//! `internal/store/erase_expired.go`; the memory store and the PostgreSQL
//! store apply them, and [`EventMetadata::is_erasable`] applies the rule to
//! one event.
//!
//! [`EventMetadata::is_erasable`]: crate::EventMetadata::is_erasable

use std::time::Duration;

use time::{OffsetDateTime, PrimitiveDateTime};

#[cfg(test)]
mod tests;

/// How long past its expiry an event is kept before the erasure of expired
/// events removes it: five minutes, so that an event that has only just
/// expired is not removed under a reader that judged it live a moment
/// before. Go's `store.ExpiredErasureMargin`, which Go records as chosen,
/// not measured.
pub const MARGIN: Duration = Duration::from_mins(5);

/// The time from a store's start to its first run of the erasure of
/// expired events, and between runs: one minute. Go's
/// `store.ExpiredErasureInterval`, which Go records as chosen, not measured
/// (`BUFFERING_PLAN.md`, section 2.12).
pub const INTERVAL: Duration = Duration::from_mins(1);

/// The expiry instant before which an event may be erased at `now`:
/// [`MARGIN`] before it, in UTC. An event is erased when its expiry is
/// before this instant, so one whose expiry is exactly the margin before
/// `now` is kept. Go's `store.ErasableBefore`.
///
/// `OffsetDateTime` holds the years -9999 to 9999. A result before the
/// earliest UTC time it holds is that earliest time, and one after the
/// latest is the latest. Go's `time.Time` holds both. No clock reads such
/// a time.
#[must_use]
pub fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
    let margin = i128::try_from(MARGIN.as_nanos()).unwrap_or(i128::MAX);
    let instant = now.unix_timestamp_nanos().saturating_sub(margin);
    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
        PrimitiveDateTime::MIN.assume_utc()
    } else {
        PrimitiveDateTime::MAX.assume_utc()
    })
}
