//! The numbers of the protocol: the highest sequence (`PROTOCOL.md`
//! section 2), the wait's time limit (section 9) and the Rust server's
//! default limits (section 11).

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

/// The `timeout_ms` of a wait when the request gives none.
pub const DEFAULT_WAIT_TIMEOUT_MS: u64 = 5_000;

/// The highest `timeout_ms` of a wait; a higher one is lowered to it.
pub const MAX_WAIT_TIMEOUT_MS: u64 = 60_000;

/// How long a live connection lasts before the server closes it and the
/// client reconnects: 5 minutes.
pub const MAX_LIVE_CONNECTION: Duration = Duration::from_mins(5);

/// The time between heartbeats on a live connection: 15 seconds.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15);

/// How long one frame may take to write before the server closes the
/// connection: 15 seconds.
pub const FRAME_WRITE_TIMEOUT: Duration = Duration::from_secs(15);

/// The time limit of a wait, in milliseconds, for the `timeout_ms` the
/// request gave: [`DEFAULT_WAIT_TIMEOUT_MS`] when it gave none, and at most
/// [`MAX_WAIT_TIMEOUT_MS`].
#[must_use]
pub fn wait_timeout_ms(requested: Option<u64>) -> u64 {
    requested
        .unwrap_or(DEFAULT_WAIT_TIMEOUT_MS)
        .min(MAX_WAIT_TIMEOUT_MS)
}
