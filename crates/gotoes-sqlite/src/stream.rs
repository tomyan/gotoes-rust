//! The stream a query gives: a refusal, the events of a historical read,
//! a live read, or a query whose reads failed, held to be tried again. Go:
//! the three streams the memory store's `QueryEvents` returns,
//! `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over a
//! `stream.SliceStream`, and `liveEventStream` (`live_stream.go`).

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::vec;

use futures_core::{FusedStream, Stream};
use gotoes::{
    Clock, Event, Filter, NotSupported, QueryOptions, Seq, StartWindow, StreamEvent,
    StreamPosition, StreamState, SystemClock,
};

use time::OffsetDateTime;

use crate::live::LiveRead;
use crate::{Error, SqliteStore};

mod start;

/// The stream [`gotoes::EventStore::query_events`] gives on a
/// [`SqliteStore`]: each item an event with its state, or an error. The
/// same stream as `gotoes_memorystore::QueryStream`, on this store.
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
///
/// Where the reads a query makes when it is made fail, the stream holds the
/// query unresolved: each poll, and each [`QueryStart`](gotoes::QueryStart)
/// call, makes the query again, and yields [`Error::Storage`] while its
/// reads fail. A live read's poll whose read fails yields
/// [`Error::Storage`], and its next poll reads again from the same
/// position.
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<C = SystemClock> {
    inner: Inner<C>,
    /// Where a query's stream started; `None` for a refused query, whose
    /// refusal answers, and for a snapshot's stream, which is not a
    /// query's.
    started: Option<Started>,
}

/// Where a query's stream started, fixed when the query was made: what
/// [`QueryStart`](gotoes::QueryStart) reports.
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

enum Inner<C> {
    Refused(Error),
    Unresolved(Box<Unresolved<C>>),
    Historical(vec::IntoIter<Event>),
    Live(LiveRead<C>),
    Ended,
}

/// A query whose reads failed when it was made, and the last failure.
struct Unresolved<C> {
    store: SqliteStore<C>,
    filters: Vec<Filter>,
    options: QueryOptions,
    failure: Error,
}

impl<C> QueryStream<C> {
    /// The stream of the query of `filters` and `options` on `store`, whose
    /// reads failed with `failure`: made again at the next poll.
    pub(crate) fn unresolved(
        store: SqliteStore<C>,
        filters: Vec<Filter>,
        options: QueryOptions,
        failure: Error,
    ) -> Self {
        let unresolved = Unresolved {
            store,
            filters,
            options,
            failure,
        };
        Self {
            inner: Inner::Unresolved(Box::new(unresolved)),
            started: None,
        }
    }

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
            Inner::Unresolved(unresolved) => return Err(unresolved.failure.clone()),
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

impl<C: Clock> QueryStream<C> {
    /// Makes an unresolved query again, and becomes its stream, which is
    /// unresolved again, with the new failure, when its reads fail again,
    /// and yields [`Error::StreamClosed`] when the store has been closed
    /// since the query was made. Any other stream is left as it is.
    fn resolve(&mut self) {
        let Inner::Unresolved(unresolved) = &self.inner else {
            return;
        };
        let Unresolved {
            store,
            filters,
            options,
            ..
        } = unresolved.as_ref();
        let again = store.open_query(filters.clone(), options.clone());
        // The query was made while the store was open, so a refusal of the
        // closed store ends it as the store's close ends a live stream.
        *self = match again.inner {
            Inner::Refused(Error::StoreClosed) => Self::refused(Error::StreamClosed),
            _ => again,
        };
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
        self.resolve();
        let inner = &mut self.inner;
        let item = match inner {
            Inner::Refused(refusal) => Some(Err(refusal.clone())),
            Inner::Unresolved(unresolved) => Some(Err(unresolved.failure.clone())),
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
            Inner::Refused(_) | Inner::Unresolved(_) | Inner::Live(_) => (0, None),
            Inner::Historical(events) => events.size_hint(),
            Inner::Ended => (0, Some(0)),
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

#[expect(
    clippy::missing_fields_in_debug,
    reason = "where the stream started is what `QueryStart` reports; `Debug` writes what the stream holds: the shapes its row in MAPPING.md lists, and an unresolved query's last failure (TIDY.md, slice SQ1, item 6)"
)]
impl<C> fmt::Debug for QueryStream<C> {
    /// Writes what the stream holds: a refusal, an unresolved query's last
    /// failure, how many historical events are left, a live position, or
    /// that it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = formatter.debug_struct("QueryStream");
        match &self.inner {
            Inner::Refused(refusal) => debug.field("refused", refusal),
            Inner::Unresolved(unresolved) => debug.field("unresolved", &unresolved.failure),
            Inner::Historical(events) => debug.field("historical_left", &events.len()),
            Inner::Live(read) => debug.field("live_after", &read.position()),
            Inner::Ended => debug.field("ended", &true),
        };
        debug.finish()
    }
}
