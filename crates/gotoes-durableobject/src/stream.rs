//! The stream a query gives: the shared code's stream on this store, with
//! this store's error. Go: the three streams the memory store's
//! `QueryEvents` returns, `stream.ErrorStream`, `deliveringStream`
//! (`delivery.go`) over a `stream.SliceStream`, and `liveEventStream`
//! (`live_stream.go`).

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::{FusedStream, Stream};
use gotoes::{Clock, StreamEvent};

use crate::binding::Sql;
use crate::common;
use crate::{Error, WorkersClock};

mod start;

#[cfg(test)]
mod tests;

/// The stream [`gotoes::EventStore::query_events`] gives on a
/// [`DurableObjectStore`](crate::DurableObjectStore): each item an event
/// with its state, or an error. The same stream as
/// `gotoes_memorystore::QueryStream`, on this store.
///
/// A refused query yields its refusal on every poll, as Go's stream
/// returns it from every `Next`. A historical read yields each event it
/// selected, in sequence order, offline and with its sequence as its
/// position, then ends. A live read yields every event the query selects,
/// in sequence order, as it is appended; it does not end unless the query
/// has a limit, after whose last event it ends. The store has no `close`,
/// so a live read ends only when it is dropped, or with the object. It
/// holds a position and nothing that runs between polls: when the object
/// hibernates, it goes with the object's memory, and the application opens
/// it again from its client's last sequence (`Start::AfterSeq`). An error
/// does not end the stream, so a consumer stops at one, or reads through
/// [`gotoes::ErrorBackoff`]. Dropping the stream releases what it holds.
///
/// Where the reads a query makes when it is made fail, the stream holds the
/// query unresolved: each poll, and each [`QueryStart`](gotoes::QueryStart)
/// call, makes the query again, and yields [`Error::Storage`] while its
/// reads fail ([`Error::Unusable`] while the counter is one the store did
/// not write). A live read's poll whose read fails yields
/// [`Error::Storage`] (or [`Error::Unusable`]), and its next poll reads
/// again from the same position.
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<C = WorkersClock> {
    inner: common::SharedStream<Sql, C>,
}

impl<C> QueryStream<C> {
    /// The stream that wraps `inner`.
    pub(crate) fn new(inner: common::SharedStream<Sql, C>) -> Self {
        Self { inner }
    }
}

impl<C: Clock> FusedStream for QueryStream<C> {
    fn is_terminated(&self) -> bool {
        self.inner.is_terminated()
    }
}

impl<C: Clock> Stream for QueryStream<C> {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(context)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<C> fmt::Debug for QueryStream<C> {
    /// As the memory store's: a refusal, how many historical events are
    /// left, a live position, or ended; or the last failure of a query held
    /// unresolved.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, formatter)
    }
}
