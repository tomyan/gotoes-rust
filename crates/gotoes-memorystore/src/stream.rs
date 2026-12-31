//! The stream a query gives: a refusal, the events of a historical read,
//! or a live read. Go: the three streams the memory store's `QueryEvents`
//! returns, `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over
//! a `stream.SliceStream`, and `liveEventStream` (`live_stream.go`). The
//! stream is `gotoes-localstore`'s, over this store's read.

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::{FusedStream, Stream};
use gotoes::{Clock, Event, QueryStart, Seq, StartWindow, StreamEvent, SystemClock};
use gotoes_localstore::Started;
use time::OffsetDateTime;

use crate::Error;
use crate::live::Reader;

/// The stream [`gotoes::EventStore::query_events`] gives on a
/// [`MemoryStore`](crate::MemoryStore): each item an event with its
/// state, or an error.
///
/// A refused query yields its refusal on every poll, as Go's stream
/// returns it from every `Next`. A historical read yields each event it
/// selected, in sequence order, offline and with its sequence as its
/// position, then ends. A live read yields every event the query selects,
/// in sequence order, as it is appended; it does not end unless the query
/// has a limit, after whose last event it ends. Once the store is closed,
/// a live read yields [`Error::StreamClosed`] on every poll, before any
/// event it has not delivered. An error does not end the stream, so a
/// consumer stops at one, or reads through [`gotoes::ErrorBackoff`], which
/// ends at [`Error::StreamClosed`]. Dropping the stream releases what it
/// holds.
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<C = SystemClock> {
    inner: gotoes_localstore::QueryStream<Reader<C>>,
}

impl<C> QueryStream<C> {
    /// The stream `inner`, as this store's.
    pub(crate) const fn of(inner: gotoes_localstore::QueryStream<Reader<C>>) -> Self {
        Self { inner }
    }

    /// A stream that yields `refusal` on every poll.
    pub(crate) fn refused(refusal: gotoes_localstore::Error) -> Self {
        Self::of(gotoes_localstore::QueryStream::refused(refusal))
    }

    /// A historical query's stream of `events`, offline, which started as
    /// `started` says.
    pub(crate) fn historical(events: Vec<Event>, started: Started) -> Self {
        Self::of(gotoes_localstore::QueryStream::historical(events, started))
    }

    /// A snapshot's stream of `events`, offline: not a query's, so it
    /// reports no start.
    pub(crate) fn snapshot(events: Vec<Event>) -> Self {
        Self::of(gotoes_localstore::QueryStream::snapshot(events))
    }
}

impl<C: Clock> FusedStream for QueryStream<C> {
    /// Whether the stream has ended: a historical stream once it has
    /// yielded its last event, and a live stream with a limit once it has
    /// yielded that many events.
    fn is_terminated(&self) -> bool {
        self.inner.is_terminated()
    }
}

impl<C: Clock> Stream for QueryStream<C> {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner)
            .poll_next(context)
            .map(|item| item.map(|item| item.map_err(Error::from_local)))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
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
        self.inner.start_after().await.map_err(Error::from_local)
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
        self.inner.window().await.map_err(Error::from_local)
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
        self.inner.start_time().await.map_err(Error::from_local)
    }
}

impl<C> fmt::Debug for QueryStream<C> {
    /// Writes what the stream holds: a refusal, how many historical
    /// events are left, a live position, or that it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, formatter)
    }
}
