//! What a stream handler reports about an accepted connection: that it
//! opened, each event and heartbeat sent, and why it closed.

use std::fmt;

#[cfg(test)]
mod tests;

/// Identifies a stream lifecycle or delivery observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationType {
    /// The connection was accepted and its stream opened.
    ConnectionOpened,
    /// The connection ended; the observation carries the reason.
    ConnectionClosed,
    /// One event frame was written; the observation carries its sequence.
    EventSent,
    /// One heartbeat frame was written.
    HeartbeatSent,
}

impl ObservationType {
    /// The value Go's `ObservationType` constant holds, for metrics and logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConnectionOpened => "connection_opened",
            Self::ConnectionClosed => "connection_closed",
            Self::EventSent => "event_sent",
            Self::HeartbeatSent => "heartbeat_sent",
        }
    }
}

impl fmt::Display for ObservationType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Explains why an accepted connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    /// The request was cancelled, for example because the client went away.
    RequestCancelled,
    /// The connection reached its maximum duration.
    MaxDuration,
    /// A write or flush did not finish within the write timeout.
    WriteTimeout,
    /// A write or flush failed for another reason.
    WriteError,
    /// The event stream ended.
    StreamEnded,
    /// The event stream returned an error.
    StreamError,
    /// An event's data could not be encoded.
    MarshalError,
}

impl CloseReason {
    /// The value Go's `CloseReason` constant holds, for metrics and logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RequestCancelled => "request_cancelled",
            Self::MaxDuration => "maximum_duration",
            Self::WriteTimeout => "write_timeout",
            Self::WriteError => "write_error",
            Self::StreamEnded => "stream_ended",
            Self::StreamError => "stream_error",
            Self::MarshalError => "marshal_error",
        }
    }
}

impl fmt::Display for CloseReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Describes one thing that happened on an accepted connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observation {
    /// What happened.
    pub kind: ObservationType,
    /// The sequence of the event sent. Set only for
    /// [`ObservationType::EventSent`]; zero otherwise, as in Go.
    pub sequence: i64,
    /// Why the connection ended. Set only for
    /// [`ObservationType::ConnectionClosed`].
    pub close_reason: Option<CloseReason>,
}
