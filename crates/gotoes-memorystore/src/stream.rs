//! The stream a query gives: a refusal, the events of a historical read,
//! or a live read. Go: the three streams the memory store's `QueryEvents`
//! returns, `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over
//! a `stream.SliceStream`, and `liveEventStream` (`live_stream.go`).

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::vec;

use futures_core::{FusedStream, Stream};
use gotoes::{
    Clock, Event, LiveStart, NotSupported, Seq, StreamEvent, StreamPosition, StreamState,
    SystemClock,
};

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
        }
    }

    /// A stream of `events`, offline.
    pub(crate) fn historical(events: Vec<Event>) -> Self {
        Self {
            inner: Inner::Historical(events.into_iter()),
        }
    }

    /// A stream of `read`.
    pub(crate) fn live(read: LiveRead<C>) -> Self {
        Self {
            inner: Inner::Live(read),
        }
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

impl<C: Clock> LiveStart for QueryStream<C> {
    type Error = Error;

    /// Where a live read starts, fixed when the query was made: for
    /// `Now`, the highest sequence assigned then; for `AfterSeq`, its
    /// sequence; for `LatestN(n)`, the sequence of the stored event just
    /// before the first of the last `n` events the query selected, `None`
    /// when it selected `n` or fewer or that first is the first stored;
    /// for any other start, `None`. Go: the cursor of `liveStartCursor`
    /// (`cursorBeforeLatestN`), `createFromNowLiveStream` and
    /// `createLatestSchemaLiveStream`. The future completes when first
    /// polled.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed the stream; [`Error::NotSupported`] for a
    /// historical read.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        match &self.inner {
            Inner::Refused(refusal) => Err(refusal.clone()),
            Inner::Live(read) => read.start(),
            Inner::Historical(_) | Inner::Ended => Err(Error::NotSupported(NotSupported::new(
                "the start of a stream that is not live",
            ))),
        }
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
