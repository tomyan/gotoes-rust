//! What a store's event stream yields for each event: the event and the
//! state of the stream at it. Go: the event and the `StreamState` that
//! `EventStream.Next` returns (`internal/stream/stream.go`), and
//! `StreamState` and `StreamPosition` of `internal/event/event.go`.

use time::OffsetDateTime;

use crate::{Event, Seq};

#[cfg(test)]
mod tests;

/// An event a store's stream delivered, with the state of the stream at
/// it. Go: the first two values `EventStream.Next` returns when the stream
/// has not ended.
#[derive(Debug, Clone)]
pub struct StreamEvent {
    /// The event, its payload as stored JSON.
    pub event: Event,
    /// The state of the stream at the event.
    pub state: StreamState,
}

/// The state of a stream at the event it is given with. Go:
/// `StreamState`, whose `Done` is here the end of the stream, so a state
/// is only ever given with an event.
///
/// # Examples
///
/// The state a live stream gives a quote it delivered from memory, with
/// two more quotes waiting:
///
/// ```
/// use gotoes::{Seq, StreamPosition, StreamState};
///
/// let state = StreamState::default()
///     .with_online(true)
///     .with_queued(2)
///     .with_position(StreamPosition::default().with_seq(Seq::try_from(7)?));
/// assert!(state.online);
/// assert_eq!(state.position.seq, Some(Seq::try_from(7)?));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StreamState {
    /// Whether the event was delivered live: for the memory store,
    /// appended after the stream was created; for the PostgreSQL store,
    /// delivered from the store's buffer, not read from the table.
    pub online: bool,
    /// How many events were queued after this one when it was delivered.
    /// Go: `QueuedCount`.
    pub queued: usize,
    /// Where a consumer resumes from after this event.
    pub position: StreamPosition,
}

impl StreamState {
    /// This state with `online` set.
    #[must_use]
    pub const fn with_online(mut self, online: bool) -> Self {
        self.online = online;
        self
    }

    /// This state with `queued` set.
    #[must_use]
    pub const fn with_queued(mut self, queued: usize) -> Self {
        self.queued = queued;
        self
    }

    /// This state with `position` set.
    #[must_use]
    pub const fn with_position(mut self, position: StreamPosition) -> Self {
        self.position = position;
        self
    }
}

/// The position a consumer resumes a stream from. Go: `StreamPosition`,
/// whose zero values are `None` here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamPosition {
    /// The sequence of the position.
    pub seq: Option<Seq>,
    /// The time of the position.
    pub timestamp: Option<OffsetDateTime>,
}

impl StreamPosition {
    /// This position with `seq` set.
    #[must_use]
    pub const fn with_seq(mut self, seq: Seq) -> Self {
        self.seq = Some(seq);
        self
    }

    /// This position with `timestamp` set.
    #[must_use]
    pub const fn with_timestamp(mut self, timestamp: OffsetDateTime) -> Self {
        self.timestamp = Some(timestamp);
        self
    }
}
