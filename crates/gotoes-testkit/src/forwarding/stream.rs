//! The stream of a [`ForwardingStore`](crate::ForwardingStore).

use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use futures_core::Stream;
use futures_core::stream::FusedStream;
use gotoes::{QueryStart, Seq, StreamEvent};

use super::MakeError;

/// The stream of a [`ForwardingStore`](crate::ForwardingStore): the
/// store's stream, each item, its size hint, whether it has ended and its
/// start passed through unchanged; or, for a query that
/// [`with_refusal`](crate::ForwardingStore::with_refusal) answers, the
/// error from every poll and every start, never ending, as a stream the
/// store refused does. Its drop is counted by
/// [`streams_dropped`](crate::ForwardingStore::streams_dropped).
#[must_use = "streams do nothing unless polled"]
pub struct ForwardedStream<St, E> {
    inner: Inner<St, E>,
    dropped: Arc<AtomicUsize>,
}

/// What a [`ForwardedStream`] passes on.
enum Inner<St, E> {
    /// The store's stream.
    Forwarding(St),
    /// A refusal, given from every poll and start.
    Refused(MakeError<E>),
}

impl<St, E> ForwardedStream<St, E> {
    /// The store's stream `stream`, its drop counted in `dropped`.
    pub(super) fn forwarding(stream: St, dropped: Arc<AtomicUsize>) -> Self {
        Self {
            inner: Inner::Forwarding(stream),
            dropped,
        }
    }

    /// A stream refused with the error `error` makes, its drop counted in
    /// `dropped`.
    pub(super) fn refused(error: MakeError<E>, dropped: Arc<AtomicUsize>) -> Self {
        Self {
            inner: Inner::Refused(error),
            dropped,
        }
    }
}

impl<St, E> Stream for ForwardedStream<St, E>
where
    St: Stream<Item = Result<StreamEvent, E>> + Unpin,
{
    type Item = Result<StreamEvent, E>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match &mut self.get_mut().inner {
            Inner::Forwarding(stream) => Pin::new(stream).poll_next(context),
            Inner::Refused(error) => Poll::Ready(Some(Err(error()))),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.inner {
            Inner::Forwarding(stream) => stream.size_hint(),
            Inner::Refused(_) => (0, None),
        }
    }
}

impl<St, E> FusedStream for ForwardedStream<St, E>
where
    St: FusedStream<Item = Result<StreamEvent, E>> + Unpin,
{
    fn is_terminated(&self) -> bool {
        match &self.inner {
            Inner::Forwarding(stream) => stream.is_terminated(),
            Inner::Refused(_) => false,
        }
    }
}

impl<St, E> QueryStart for ForwardedStream<St, E>
where
    St: QueryStart<Error = E> + Send,
    E: Send,
{
    type Error = E;

    async fn start_after(&mut self) -> Result<Option<Seq>, E> {
        match &mut self.inner {
            Inner::Forwarding(stream) => stream.start_after().await,
            Inner::Refused(error) => Err(error()),
        }
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, E> {
        match &mut self.inner {
            Inner::Forwarding(stream) => stream.window().await,
            Inner::Refused(error) => Err(error()),
        }
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, E> {
        match &mut self.inner {
            Inner::Forwarding(stream) => stream.start_time().await,
            Inner::Refused(error) => Err(error()),
        }
    }
}

impl<St: fmt::Debug, E> fmt::Debug for ForwardedStream<St, E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.inner {
            Inner::Forwarding(stream) => formatter
                .debug_struct("ForwardedStream")
                .field("stream", stream)
                .field("dropped", &self.dropped)
                .finish(),
            Inner::Refused(_) => formatter
                .debug_struct("ForwardedStream")
                .field("refused", &true)
                .field("dropped", &self.dropped)
                .finish(),
        }
    }
}

impl<St, E> Drop for ForwardedStream<St, E> {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}
