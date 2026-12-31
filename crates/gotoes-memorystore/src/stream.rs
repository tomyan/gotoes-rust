//! The stream a query gives: a refusal, the events of a historical read,
//! or a live read. Go: the three streams the memory store's `QueryEvents`
//! returns, `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over
//! a `stream.SliceStream`, and `liveEventStream` (`live_stream.go`).

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::vec;

use futures_core::{FusedStream, Stream};
use gotoes::query_rules::ResolvedStart;
use gotoes::{
    Clock, Event, EventMetadata, NotSupported, QueryStart, Seq, Start, StartWindow, StreamEvent,
    StreamPosition, StreamState, SystemClock,
};

use time::OffsetDateTime;

use crate::Error;
use crate::live::LiveRead;

/// The stream [`gotoes::EventStore::query_events`] gives on a
/// [`MemoryStore`](crate::MemoryStore): each item an event with its
/// state, or an error.
///
/// A refused query yields its refusal on every poll, as Go's stream
/// returns it from every `Next`. A historical read yields each event it
/// selected, in sequence order, offline and with its sequence as its
/// position, then ends. A live read yields every event the query
/// selects, in sequence order, as it is appended, and does not end, unless
/// the query has a limit, after whose last event it ends: once
/// the store is closed it yields [`Error::StreamClosed`] on every poll,
/// before any event it has not delivered. An error does not end the
/// stream, so a consumer stops at one, or reads through
/// [`gotoes::ErrorBackoff`], which ends at [`Error::StreamClosed`].
/// Dropping the stream releases what it holds.
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<C = SystemClock> {
    inner: Inner<C>,
    /// Where a query's stream started; `None` for a refused query, whose
    /// refusal answers, and for a snapshot's stream, which is not a
    /// query's.
    started: Option<Started>,
}

/// Where a query's stream started, fixed when the query was made: what
/// [`QueryStart`] reports.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Started {
    /// The sequence the stream starts after.
    pub(crate) after: Option<Seq>,
    /// The window of a `LatestN` query.
    pub(crate) window: Option<StartWindow>,
    /// The time of a `Time` start, or of an `Interval` start once
    /// resolved.
    pub(crate) time: Option<OffsetDateTime>,
}

impl Started {
    /// What a query of `start`, resolved as `resolved`, reports: the start
    /// and window of `resolved`, and the time of a `Time` start.
    pub(crate) fn of<E: AsRef<EventMetadata>>(resolved: &ResolvedStart<E>, start: &Start) -> Self {
        Self {
            after: resolved.start_after(),
            window: resolved.window(),
            time: match start {
                Start::Time(time) => Some(*time),
                _ => None,
            },
        }
    }
}

enum Inner<C> {
    Refused(Error),
    Historical(vec::IntoIter<Event>),
    Live(LiveRead<C>),
    Ended,
}

impl<C> QueryStream<C> {
    /// A stream that yields `refusal` on every poll.
    pub(crate) fn refused(refusal: Error) -> Self {
        Self {
            inner: Inner::Refused(refusal),
            started: None,
        }
    }

    /// A historical query's stream of `events`, offline, which started as
    /// `started` says.
    pub(crate) fn historical(events: Vec<Event>, started: Started) -> Self {
        Self {
            inner: Inner::Historical(events.into_iter()),
            started: Some(started),
        }
    }

    /// A snapshot's stream of `events`, offline: not a query's, so it
    /// reports no start.
    pub(crate) fn snapshot(events: Vec<Event>) -> Self {
        Self {
            inner: Inner::Historical(events.into_iter()),
            started: None,
        }
    }

    /// A stream of `read`, which started as `started` says.
    pub(crate) fn live(read: LiveRead<C>, started: Started) -> Self {
        Self {
            inner: Inner::Live(read),
            started: Some(started),
        }
    }

    /// Where the stream started: the refusal of a refused query;
    /// [`Error::StreamClosed`] once the store has closed a live stream;
    /// [`Error::NotSupported`] for a snapshot's stream.
    fn started(&self) -> Result<Started, Error> {
        match &self.inner {
            Inner::Refused(refusal) => return Err(refusal.clone()),
            Inner::Live(read) => {
                read.start()?;
            }
            Inner::Historical(_) | Inner::Ended => {}
        }
        self.started.ok_or_else(|| {
            Error::NotSupported(NotSupported::new("the start of a snapshot's stream"))
        })
    }
}

impl<C: Clock> FusedStream for QueryStream<C> {
    /// Whether the stream has ended: a historical stream once it has
    /// yielded its last event, and a live stream with a limit once it has
    /// yielded that many events.
    fn is_terminated(&self) -> bool {
        matches!(self.inner, Inner::Ended)
    }
}

impl<C: Clock> Stream for QueryStream<C> {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let inner = &mut self.inner;
        let item = match inner {
            Inner::Refused(refusal) => Some(Err(refusal.clone())),
            Inner::Historical(events) => {
                let next = events.next().map(|event| Ok(offline(event)));
                if next.is_none() {
                    *inner = Inner::Ended;
                }
                next
            }
            Inner::Live(read) => {
                let polled = read.poll_next(context);
                if let Poll::Ready(None) = polled {
                    // Dropping the read removes its registration.
                    *inner = Inner::Ended;
                }
                return polled;
            }
            Inner::Ended => None,
        };
        Poll::Ready(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.inner {
            Inner::Refused(_) | Inner::Live(_) => (0, None),
            Inner::Historical(events) => events.size_hint(),
            Inner::Ended => (0, Some(0)),
        }
    }
}

impl<C: Clock> QueryStart for QueryStream<C> {
    type Error = Error;

    /// Where a read starts, fixed when the query was made: for `Now`, the
    /// highest sequence assigned then (a historical `Now` selects nothing);
    /// for `AfterSeq`, its sequence; for `LatestN(n)`, one below the first
    /// of the last `n` events the query selected, and the highest sequence
    /// assigned when it selected none (founder decision 94; Go's
    /// `cursorBeforeLatestN` gives the stored event before the first, or 0);
    /// for `LatestOfSchemaType`, one below its one boundary, `None` when it
    /// has none or the boundary is the first sequence, whatever the filters
    /// (founder decisions 92, 103 and 106); for any other start, `None`.
    /// The future completes when first polled.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed a live stream; [`Error::NotSupported`] for a
    /// snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        self.started().map(|started| started.after)
    }

    /// The window of a `LatestN` read, fixed when the query was made: the
    /// latest `n` events it selected, then the oldest `limit` of them;
    /// on a live read, of the events stored then. `None` for any other
    /// start. The future completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        self.started().map(|started| started.window)
    }

    /// The time a `Time` or `Interval` read starts from, fixed when the
    /// query was made: an `Interval` resolved at the store clock's time
    /// then, to the nanosecond. `None` for any other start. The future
    /// completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        self.started().map(|started| started.time)
    }
}

/// A historical event with its state: offline, its sequence its position.
fn offline(event: Event) -> StreamEvent {
    let position = StreamPosition::default().with_seq(event.metadata.seq);
    StreamEvent {
        event,
        state: StreamState::default().with_position(position),
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "where the stream started is what `QueryStart` reports; `Debug` writes what the stream holds, as its row in MAPPING.md says"
)]
impl<C> fmt::Debug for QueryStream<C> {
    /// Writes what the stream holds: a refusal, how many historical
    /// events are left, a live position, or nothing once it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = formatter.debug_struct("QueryStream");
        match &self.inner {
            Inner::Refused(refusal) => debug.field("refused", refusal),
            Inner::Historical(events) => debug.field("historical_left", &events.len()),
            Inner::Live(read) => debug.field("live_after", &read.position()),
            Inner::Ended => debug.field("ended", &true),
        };
        debug.finish()
    }
}
