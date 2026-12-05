//! The numbers of the protocol: the highest sequence (`PROTOCOL.md`
//! section 2) and the wait's default time limit (section 9). The limits of
//! section 11 are the Rust server's and belong to `gotoes-server` (founder
//! decisions 13 and 31); its filter limits are `gotoes-authorise`'s.

use std::time::Duration;

#[cfg(test)]
mod tests;

/// The highest sequence a server may issue: 2^53 - 1. A client refuses a
/// success response that holds a higher sequence, or one below 1.
pub const MAX_SEQUENCE: i64 = (1 << 53) - 1;

/// The time limit of a wait when the request gives no `timeout_ms`:
/// 5 seconds (section 9).
pub const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

/// The time limit of a wait, for the `timeout_ms` the request gave, read as
/// a `Duration`: [`DEFAULT_WAIT_TIMEOUT`] when it gave none, and at most
/// `cap`, the server's highest time limit of a wait (section 11; the Rust
/// server's is `gotoes_server::RequestLimits::max_wait_timeout`). A cap
/// below the default lowers the default too.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gotoes_protocol::{DEFAULT_WAIT_TIMEOUT, wait_timeout};
///
/// // A client waiting for the sequence of a carrier's quote, on a server
/// // whose cap is a minute.
/// let cap = Duration::from_mins(1);
/// assert_eq!(wait_timeout(None, cap), DEFAULT_WAIT_TIMEOUT);
/// assert_eq!(wait_timeout(Some(Duration::from_millis(250)), cap), Duration::from_millis(250));
/// assert_eq!(wait_timeout(Some(Duration::from_secs(600)), cap), cap);
/// ```
#[must_use]
pub fn wait_timeout(requested: Option<Duration>, cap: Duration) -> Duration {
    requested.unwrap_or(DEFAULT_WAIT_TIMEOUT).min(cap)
}
