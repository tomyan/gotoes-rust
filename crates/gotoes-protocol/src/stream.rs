//! The live stream route (`PROTOCOL.md`, section 7): the numbers a server
//! and a client must agree on.

use std::time::Duration;

#[cfg(test)]
mod tests;

/// The response header in which a server states its heartbeat interval, in
/// milliseconds.
pub const HEARTBEAT_MS_HEADER: &str = "GoToES-Heartbeat-Ms";

/// A client treats a connection with no frame for this many heartbeat
/// intervals as closed.
pub const HEARTBEAT_INTERVALS_UNTIL_CLOSED: u32 = 3;

/// How long a client waits before its first reconnect attempt.
pub const RECONNECT_WAIT_INITIAL: Duration = Duration::from_millis(100);

/// The wait before each later attempt is the wait before the one before
/// it, multiplied by this.
pub const RECONNECT_WAIT_FACTOR: u32 = 2;

/// The longest a client waits between two reconnect attempts.
pub const RECONNECT_WAIT_MAX: Duration = Duration::from_secs(5);
