//! The public stream: the stream core on a pool, each call passed through.

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use deadpool_postgres::Pool;
use futures_core::{FusedStream, Stream};
use gotoes::{Clock, QueryStart, Seq, StartWindow, StreamEvent, SystemClock};
use time::OffsetDateTime;

use crate::{Error, StoreStream};

/// The events a query returns, in sequence order, each with its position.
/// A historical read reads 100 matching events at a time as it is polled,
/// or fewer when the query's limit leaves fewer, never past the contiguous watermark (Go's `docs/design/event-storage.md`,
/// section "Stream ordering invariant"), and waits for a transaction that
/// holds a sequence below the highest it can see. An error does not end
/// the stream: a refusal is every item, a row that does not read is
/// every item once the events before it have been given, and any other
/// failure is given once, the next poll reading again from where the read
/// was. A query with a limit ends once it has yielded that many events,
/// historical or live. Dropping the stream drops the read in progress.
/// Go: the `EventStream` `QueryEvents` returns.
///
/// # Examples
///
/// ```no_run
/// use gotoes::{EventStore, QueryOptions};
/// use gotoes_postgres::PostgresStore;
///
/// # async fn read(store: PostgresStore) -> Result<(), gotoes_postgres::Error> {
/// let mut quotes = store.query_events(Vec::new(), QueryOptions::default()).await;
/// while let Some(item) =
///     std::future::poll_fn(|context| std::pin::Pin::new(&mut quotes).poll_next(context)).await
/// {
///     let event = item?.event;
///     println!("quote {} at {}", event.metadata.id, event.metadata.seq);
/// }
/// # Ok(())
/// # }
/// # use futures_core::{FusedStream, Stream};
/// ```
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<C = SystemClock> {
    core: StoreStream<Pool, C>,
}

impl<C> QueryStream<C> {
    /// The public stream over `core`.
    pub(crate) const fn wrapping(core: StoreStream<Pool, C>) -> Self {
        Self { core }
    }
}

impl<C: Clock + 'static> Stream for QueryStream<C> {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.get_mut().core).poll_next(context)
    }
}

impl<C: Clock + 'static> QueryStart for QueryStream<C> {
    type Error = Error;

    /// Where a query starts. A live query: the position Go's `startLive`
    /// resolves. For `Now`, the bound fixed when the stream opened (the
    /// shared reader's watermark, or on a reader not ready the persisted
    /// watermark; Go's `fixOpenBound`), `None` when it covers no sequence;
    /// for `AfterSeq`, its sequence. Both are given at once. For
    /// `LatestN(n)`, one below the first of the at most `n` latest
    /// matching events at or below that bound and the query's `to_seq`
    /// (`None` when the first is sequence 1), and that bound when none
    /// match, as `Now` reports it (founder decision 94); for
    /// `LatestOfSchemaType` with one filter whose schema types are empty
    /// or hold the type, one below its boundary, `None` when it has none
    /// (founder decision 92); for any other start, `None`. Those wait, as the first poll does, for the shared
    /// reader to be ready, and make the start's queries; the wait has no
    /// deadline of its own, as a poll's has none. A read in progress is
    /// finished first and its item kept for the next poll. A historical
    /// read: the position its start resolves (Go's `resolveStart`), by the
    /// same rules, its checks made first as its first poll makes them;
    /// for `Now`, the highest sequence the table had assigned when the
    /// query was made, though the read yields nothing, and for a `LatestN`
    /// read that matches nothing, the highest it has assigned when the
    /// start is resolved. A batch being read
    /// is finished first and kept.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed a live stream, or closes during the wait; the
    /// reader's failure ([`Error::Read`]); a start query's error, or an
    /// error of a historical read's checks
    /// ([`Error::SequenceNotCommitted`]); [`Error::NotSupported`] for a
    /// snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        self.core.start_after().await
    }

    /// The window of a `LatestN` query, read by the query that resolves
    /// its start: the latest `n` matching events (on a live stream, at or
    /// below the bound fixed when it opened), then the oldest `limit` of
    /// them; `None` for any other start. A historical `LatestN` read
    /// delivers no event above the window's last sequence.
    ///
    /// # Errors
    ///
    /// As [`start_after`](QueryStart::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        self.core.window().await
    }

    /// The time a `Time` or `Interval` query starts from: the `Interval`
    /// resolved at the store clock's time when the query was made, and
    /// either rounded to the microsecond, as the read compares it (Go's
    /// `roundFromTime`); `None` for any other start. A query that starts
    /// at that time selects what this stream selects.
    ///
    /// # Errors
    ///
    /// As [`start_after`](QueryStart::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        self.core.start_time().await
    }
}

impl<C: Clock + 'static> FusedStream for QueryStream<C> {
    /// True once the stream has ended: a refused stream never does.
    fn is_terminated(&self) -> bool {
        self.core.is_terminated()
    }
}

impl<C> fmt::Debug for QueryStream<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.core.fmt(formatter)
    }
}
