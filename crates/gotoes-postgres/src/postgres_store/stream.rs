//! The public stream: the stream core on a pool, each call passed through.

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use deadpool_postgres::Pool;
use futures_core::{FusedStream, Stream};
use gotoes::{Clock, LiveStart, Seq, StreamEvent, SystemClock};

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

impl<C: Clock + 'static> LiveStart for QueryStream<C> {
    type Error = Error;

    /// Where a live query starts: the position Go's `startLive` resolves.
    /// For `Now`, the bound fixed when the stream opened (the shared
    /// reader's watermark, or on a reader not ready the persisted
    /// watermark; Go's `fixOpenBound`), `None` when it covers no sequence;
    /// for `AfterSeq`, its sequence. Both are given at once. For
    /// `LatestN(n)`, one below the first of the at most `n` latest
    /// matching events at or below that bound and the query's `to_seq`,
    /// `None` when none match or the first is sequence 1; for any other
    /// start, `None`. Those wait, as the first poll does, for the shared
    /// reader to be ready, and make the start's queries; the wait has no
    /// deadline of its own, as a poll's has none. A read in progress is
    /// finished first and its item kept for the next poll.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed, or closes during the wait; the reader's failure
    /// ([`Error::Read`]); a start query's error; [`Error::NotSupported`]
    /// for a historical or snapshot stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        self.core.start_after().await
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
