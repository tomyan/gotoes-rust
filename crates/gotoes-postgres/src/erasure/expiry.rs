//! When an expired event may be erased. Go's `internal/store/erase_expired.go`
//! holds these for both of its stores.

use time::{Duration, OffsetDateTime, PrimitiveDateTime};

/// The time from a store's start to its first erasure run, and between
/// runs: one minute. Go's `store.ExpiredErasureInterval`, which Go records
/// as chosen, not measured (`BUFFERING_PLAN.md`, section 2.12, decided
/// 2026-10-12).
pub(crate) const EXPIRED_ERASURE_INTERVAL: Duration = Duration::minutes(1);

/// How long past its expiry an event must be before it is erased: five
/// minutes, so that an event that has only just expired is not deleted
/// under a reader that judged it live a moment before. Go's
/// `store.ExpiredErasureMargin`, which Go records as chosen, not measured.
pub(crate) const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);

/// The expiry instant before which an event may be erased at `now`:
/// [`EXPIRED_ERASURE_MARGIN`] before it, in UTC. An event is erased when its
/// expiry is before this instant, so one whose expiry is exactly the margin
/// before `now` is kept. Go's `store.ErasableBefore`.
///
/// `OffsetDateTime` holds the years -9999 to 9999. When the result would be
/// before the earliest UTC time it holds, the result is that earliest time,
/// and when `now` is so late that the result is after the latest, it is the
/// latest. Go's `time.Time` holds both. No clock reads such a time.
pub(crate) fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
        PrimitiveDateTime::MIN.assume_utc()
    } else {
        PrimitiveDateTime::MAX.assume_utc()
    })
}
