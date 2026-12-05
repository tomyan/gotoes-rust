//! The numbers of the protocol: the highest sequence (`PROTOCOL.md`
//! section 2), the wait's time limits (section 9) and the limits of
//! section 11 that a client needs to know. The Rust server's limits on a
//! live connection belong to `gotoes-server` (founder decision 13).

use std::time::Duration;

#[cfg(test)]
mod tests;

/// The highest sequence a server may issue: 2^53 - 1. A client refuses a
/// success response that holds a higher sequence, or one below 1.
pub const MAX_SEQUENCE: i64 = (1 << 53) - 1;

/// The largest request body, in bytes: 16 MiB. A larger one is answered
/// with 413 and kind `body_too_large`.
pub const MAX_REQUEST_BODY_BYTES: usize = 16 * 1024 * 1024;

/// The most events in one batch. More is answered with 400 and kind
/// `invalid_request`.
pub const MAX_BATCH_EVENTS: usize = 1_000;

/// The most filters in one query. More is answered with 400 and kind
/// `invalid_request`, on a server with authorisation or without.
pub const MAX_QUERY_FILTERS: usize = 64;

/// The most values in one list of a filter. More is answered as too many
/// filters are.
pub const MAX_FILTER_VALUES: usize = 100;

/// The time limit of a wait when the request gives no `timeout_ms`:
/// 5 seconds (section 9).
pub const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

/// The highest time limit of a wait, the Rust server's cap: 60 seconds
/// (section 11). A higher one is lowered to it.
pub const MAX_WAIT_TIMEOUT: Duration = Duration::from_mins(1);

/// The time between heartbeats on a live connection: 15 seconds.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15);

/// The time limit of a wait, for the `timeout_ms` the request gave, read as
/// a `Duration`: [`DEFAULT_WAIT_TIMEOUT`] when it gave none, and at most
/// [`MAX_WAIT_TIMEOUT`].
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gotoes_protocol::{DEFAULT_WAIT_TIMEOUT, MAX_WAIT_TIMEOUT, wait_timeout};
///
/// // A client waiting for the sequence of a carrier's quote.
/// assert_eq!(wait_timeout(None), DEFAULT_WAIT_TIMEOUT);
/// assert_eq!(wait_timeout(Some(Duration::from_millis(250))), Duration::from_millis(250));
/// assert_eq!(wait_timeout(Some(Duration::from_secs(600))), MAX_WAIT_TIMEOUT);
/// ```
#[must_use]
pub fn wait_timeout(requested: Option<Duration>) -> Duration {
    requested
        .unwrap_or(DEFAULT_WAIT_TIMEOUT)
        .min(MAX_WAIT_TIMEOUT)
}
