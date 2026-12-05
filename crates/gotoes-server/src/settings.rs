//! The settings of a stream handler that can be checked without a store:
//! the heartbeat interval, the two limits and the configured query options.

use gotoes::QueryOptions;

use crate::NonZeroDuration;

#[cfg(test)]
mod tests;

/// The settings of a stream handler that do not depend on a store or a
/// resolver.
///
/// Each time limit is a [`NonZeroDuration`], so a limit of zero cannot be
/// written. [`StreamSettings::default`] holds the defaults.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gotoes::{QueryOptions, Start};
/// use gotoes_server::{NonZeroDuration, StreamSettings};
///
/// // A stream of carriers' quotes that starts from now and sends a
/// // heartbeat every five seconds.
/// let settings = StreamSettings::default()
///     .with_heartbeat(NonZeroDuration::try_from(Duration::from_secs(5))?)
///     .with_query_options(QueryOptions::default().with_start(Start::Now));
/// assert_eq!(settings.heartbeat.get(), Duration::from_secs(5));
/// assert_eq!(settings.write_timeout, StreamSettings::DEFAULT_WRITE_TIMEOUT);
/// # Ok::<(), gotoes_server::ZeroDurationError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StreamSettings {
    /// The interval between heartbeat frames. One is written each time the
    /// interval passes, whether or not events were sent in it.
    pub heartbeat: NonZeroDuration,
    /// How long one connection may stay open.
    pub max_connection_duration: NonZeroDuration,
    /// The limit on each write and flush.
    pub write_timeout: NonZeroDuration,
    /// The first connection's rewind options. Each connection's query is
    /// live, and a valid `Last-Event-ID` replaces the start (see
    /// [`crate::stream_options`]).
    pub query_options: QueryOptions,
}

impl StreamSettings {
    /// The heartbeat interval when the settings do not give one: 15
    /// seconds, the heartbeat of `PROTOCOL.md` section 11.
    pub const DEFAULT_HEARTBEAT: NonZeroDuration = NonZeroDuration::from_secs(15);

    /// The maximum lifetime of one connection when the settings do not
    /// give one: 5 minutes. Go's `DefaultMaxConnectionDuration`.
    pub const DEFAULT_MAX_CONNECTION_DURATION: NonZeroDuration = NonZeroDuration::from_secs(300);

    /// The limit on each write and flush when the settings do not give
    /// one: 15 seconds. Go's `DefaultWriteTimeout`.
    pub const DEFAULT_WRITE_TIMEOUT: NonZeroDuration = NonZeroDuration::from_secs(15);

    /// The settings with `heartbeat` as the heartbeat interval.
    #[must_use]
    pub const fn with_heartbeat(mut self, heartbeat: NonZeroDuration) -> Self {
        self.heartbeat = heartbeat;
        self
    }

    /// The settings with `limit` as the maximum lifetime of a connection.
    #[must_use]
    pub const fn with_max_connection_duration(mut self, limit: NonZeroDuration) -> Self {
        self.max_connection_duration = limit;
        self
    }

    /// The settings with `limit` as the limit on each write and flush.
    #[must_use]
    pub const fn with_write_timeout(mut self, limit: NonZeroDuration) -> Self {
        self.write_timeout = limit;
        self
    }

    /// The settings with `query_options` as the first connection's rewind
    /// options.
    #[must_use]
    pub fn with_query_options(mut self, query_options: QueryOptions) -> Self {
        self.query_options = query_options;
        self
    }
}

impl Default for StreamSettings {
    /// The three `DEFAULT_` limits and [`QueryOptions::default`].
    fn default() -> Self {
        Self {
            heartbeat: Self::DEFAULT_HEARTBEAT,
            max_connection_duration: Self::DEFAULT_MAX_CONNECTION_DURATION,
            write_timeout: Self::DEFAULT_WRITE_TIMEOUT,
            query_options: QueryOptions::default(),
        }
    }
}
