//! Which stored events a read can see: an event is hidden once its expiry
//! is not after the time of the read. A historical read, a live stream,
//! a read by sequence, a schema-type boundary and the erasure of expired
//! events all read an event's expiry here. Go: `eventMatchesRange`
//! (`memorystore/store.go`) and the expiry checks of
//! `memorystore/erase_expired.go`.

use gotoes::{Event, Seq};
use time::OffsetDateTime;

/// The time `event` expires at, or `None` when it does not expire.
pub(crate) fn expires_at(event: &Event) -> Option<OffsetDateTime> {
    event
        .metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
}

/// Whether `event`'s expiry is not after `now`: an expired event is not
/// returned by any read.
pub(crate) fn expired(event: &Event, now: OffsetDateTime) -> bool {
    expires_at(event).is_some_and(|expires_at| expires_at <= now)
}

/// The events a read sees: those not above `to_seq` and not expired at
/// `now`.
pub(crate) struct ReadRange {
    /// The highest sequence the read returns, or `None` for no limit.
    pub(crate) to_seq: Option<Seq>,
    /// The time of the read.
    pub(crate) now: OffsetDateTime,
}

/// Whether `event` is in `range`: visible at its time and not above its
/// `to_seq`. Go: `eventMatchesRange` with only `ToSequence` set.
pub(crate) fn within(event: &Event, range: &ReadRange) -> bool {
    !expired(event, range.now)
        && range
            .to_seq
            .is_none_or(|to_seq| event.metadata.seq <= to_seq)
}
