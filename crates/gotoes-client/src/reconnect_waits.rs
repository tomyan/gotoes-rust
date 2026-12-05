//! The waits between reconnects of `PROTOCOL.md` section 7: from 100 ms,
//! doubled each time, to at most 5 s. A live stream waits them between
//! its connections, and a request between its attempts.

use std::time::Duration;

/// The first wait: section 7's first wait between reconnects.
pub(crate) const FIRST_WAIT: Duration = Duration::from_millis(100);

/// The longest wait: section 7's longest wait between reconnects.
pub(crate) const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// The wait after `wait`: twice it, at most [`LONGEST_WAIT`].
pub(crate) fn next_wait(wait: Duration) -> Duration {
    wait.saturating_mul(2).min(LONGEST_WAIT)
}
