//! The stream a query gives: a refusal, the events of a historical read,
//! a live read, or a query whose reads failed, held to be tried again. Go:
//! the three streams the memory store's `QueryEvents` returns,
//! `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over a
//! `stream.SliceStream`, and `liveEventStream` (`live_stream.go`). The
//! first three are `gotoes-localstore`'s stream, over this store's read.

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::FusedStream;
use gotoes::{Clock, Filter, QueryOptions, StreamEvent};

use super::database::Database;
use super::live::Reader;
use super::store::Store;
use crate::Error;

mod start;

/// `gotoes-localstore`'s stream over this store's read, holding this
/// store's error as its own failure of a read.
pub(crate) type LocalStream<D, C> = gotoes_localstore::QueryStream<Reader<D, C>, Error>;

/// The stream a query gives, which each store's public `QueryStream`
/// wraps: a query opened (a refusal, a historical read or a live read), or
/// one whose reads failed when it was made, held to be made again at each
/// poll and each `QueryStart` call.
pub(crate) struct SharedStream<D, C> {
    inner: Inner<D, C>,
}

enum Inner<D, C> {
    Opened(LocalStream<D, C>),
    Unresolved(Unresolved<D, C>),
}

/// A query whose reads failed when it was made, and the last failure.
struct Unresolved<D, C> {
    store: Store<D, C>,
    filters: Vec<Filter>,
    options: QueryOptions,
    failure: Error,
}

impl<D, C> SharedStream<D, C> {
    /// The stream `opened`, as this store's.
    pub(crate) const fn opened(opened: LocalStream<D, C>) -> Self {
        Self {
            inner: Inner::Opened(opened),
        }
    }

    /// A stream that yields `refusal` on every poll.
    pub(crate) fn refused(refusal: Error) -> Self {
        Self::opened(LocalStream::refused(refusal.into_local()))
    }

    /// A snapshot's stream of `events`, offline: not a query's, so it
    /// reports no start.
    pub(crate) fn snapshot(events: Vec<gotoes::Event>) -> Self {
        Self::opened(LocalStream::snapshot(events))
    }

    /// The stream of the query of `filters` and `options` on `store`, whose
    /// reads failed with `failure`: made again at the next poll.
    pub(crate) fn unresolved(
        store: Store<D, C>,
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
            inner: Inner::Unresolved(unresolved),
        }
    }
}

impl<D: Database, C: Clock> SharedStream<D, C> {
    /// Makes an unresolved query again, and becomes its stream, which is
    /// unresolved again, with the new failure, when its reads fail again,
    /// and yields [`Error::StreamClosed`] when the store has been closed
    /// since the query was made. Any other stream is left as it is.
    fn retry_unresolved(&mut self) {
        let Inner::Unresolved(unresolved) = &self.inner else {
            return;
        };
        let Unresolved {
            store,
            filters,
            options,
            ..
        } = unresolved;
        *self = match store.try_open(filters.clone(), options) {
            // The query was made while the store was open, so a refusal of
            // the closed store ends it as the store's close ends a live
            // stream.
            Err(Error::StoreClosed) => Self::refused(Error::StreamClosed),
            opened => store.stream_of(opened, filters.clone(), options.clone()),
        };
    }

    /// The opened stream, once an unresolved query is made again; the
    /// query's last failure while its reads fail.
    fn retried(&mut self) -> Result<&mut LocalStream<D, C>, Error> {
        self.retry_unresolved();
        match &mut self.inner {
            Inner::Opened(opened) => Ok(opened),
            Inner::Unresolved(unresolved) => Err(unresolved.failure.clone()),
        }
    }
}

impl<D: Database, C: Clock> FusedStream for SharedStream<D, C> {
    /// Whether the stream has ended: a historical stream once it has
    /// yielded its last event, and a live stream with a limit once it has
    /// yielded that many events.
    fn is_terminated(&self) -> bool {
        match &self.inner {
            Inner::Opened(opened) => opened.is_terminated(),
            Inner::Unresolved(_) => false,
        }
    }
}

impl<D: Database, C: Clock> futures_core::Stream for SharedStream<D, C> {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.retry_unresolved();
        match &mut self.inner {
            Inner::Opened(opened) => Pin::new(opened)
                .poll_next(context)
                .map(|item| item.map(|item| item.map_err(Error::from_local))),
            Inner::Unresolved(unresolved) => Poll::Ready(Some(Err(unresolved.failure.clone()))),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.inner {
            Inner::Opened(opened) => opened.size_hint(),
            Inner::Unresolved(_) => (0, None),
        }
    }
}

impl<D, C> fmt::Debug for SharedStream<D, C> {
    /// Writes what the stream holds: a refusal, an unresolved query's last
    /// failure, how many historical events are left, a live position, or
    /// that it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.inner {
            Inner::Opened(opened) => fmt::Debug::fmt(opened, formatter),
            Inner::Unresolved(unresolved) => formatter
                .debug_struct("QueryStream")
                .field("unresolved", &unresolved.failure)
                .finish(),
        }
    }
}
