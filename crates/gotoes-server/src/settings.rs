//! The settings of a stream handler that can be checked without a store:
//! the heartbeat interval, the two limits and the configured query options.

use std::fmt;
use std::time::Duration;

use gotoes::QueryOptions;

#[cfg(test)]
mod tests;

/// The maximum lifetime of one connection when the settings do not give
/// one. Go's `DefaultMaxConnectionDuration`.
pub const DEFAULT_MAX_CONNECTION_DURATION: Duration = Duration::from_mins(5);

/// The limit on each write and flush when the settings do not give one.
/// Go's `DefaultWriteTimeout`.
pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(15);

/// The settings of a stream handler that do not depend on a store or a
/// resolver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSettings {
    /// The interval between heartbeat frames. One is written each time the
    /// interval passes, whether or not events were sent in it. Must be
    /// greater than zero.
    pub heartbeat: Duration,
    /// How long one connection may stay open. Zero means
    /// [`DEFAULT_MAX_CONNECTION_DURATION`].
    pub max_connection_duration: Duration,
    /// The limit on each write and flush. Zero means
    /// [`DEFAULT_WRITE_TIMEOUT`].
    pub write_timeout: Duration,
    /// The first connection's rewind options. Each connection's query is
    /// live, and a valid `Last-Event-ID` replaces the start (see
    /// [`crate::stream_options`]).
    pub query_options: QueryOptions,
}

/// Why [`StreamSettings::validate`] refused a set of settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamSettingsError {
    /// The heartbeat interval is zero.
    HeartbeatNotPositive,
}

impl fmt::Display for StreamSettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeartbeatNotPositive => {
                formatter.write_str("SSE heartbeat must be greater than zero")
            }
        }
    }
}

impl std::error::Error for StreamSettingsError {}

impl StreamSettings {
    /// The settings with each limit that is zero replaced by its default.
    #[must_use]
    pub fn with_defaults(mut self) -> Self {
        if self.max_connection_duration.is_zero() {
            self.max_connection_duration = DEFAULT_MAX_CONNECTION_DURATION;
        }
        if self.write_timeout.is_zero() {
            self.write_timeout = DEFAULT_WRITE_TIMEOUT;
        }
        self
    }

    /// Refuses a heartbeat interval of zero. The query options Go's rule
    /// refuses cannot be written ([`gotoes::QueryOptions`]).
    ///
    /// # Errors
    ///
    /// Returns [`StreamSettingsError::HeartbeatNotPositive`] for a heartbeat
    /// of zero.
    pub const fn validate(&self) -> Result<(), StreamSettingsError> {
        if self.heartbeat.is_zero() {
            return Err(StreamSettingsError::HeartbeatNotPositive);
        }
        Ok(())
    }
}
