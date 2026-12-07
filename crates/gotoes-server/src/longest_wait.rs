//! The cap on every timer of the server: the stream route's heartbeat and
//! connection deadline, and a connection's write timeout. Each reads a
//! [`NonZeroDuration`](crate::NonZeroDuration) setting, which may be
//! longer than a timer can wait.

use std::time::Duration;

use tokio::time::Instant;

/// The longest time a timer of the server waits: 30 years, as `tokio` caps
/// a sleep it cannot otherwise reach. A longer setting is read as this, so
/// that no instant overflows; no connection lasts as long.
pub(crate) const LONGEST_WAIT: Duration = Duration::from_hours(24 * 365 * 30);

/// The instant `duration` from now, at most [`LONGEST_WAIT`] from now.
pub(crate) fn after(duration: Duration) -> Instant {
    Instant::now() + duration.min(LONGEST_WAIT)
}
