//! A live stream's read of its store: the position it reads from, the
//! limit it ends at, and what each poll yields. Go: `liveEventStream.Next`.

use std::sync::atomic::Ordering;
use std::task::{Context, Poll};

use gotoes::{Seq, StreamEvent, StreamPosition, StreamState};

use super::{LiveSource, Subscription};
use crate::Error;

/// A live stream's read of its store. Go: `liveEventStream`.
pub(crate) struct LiveRead<R> {
    source: R,
    subscription: Subscription,
    /// The sequence of the last event delivered, or where the stream
    /// starts; `None` before the first event.
    position: Option<Seq>,
    /// The highest sequence assigned when the stream was made: an event
    /// above it is online.
    opened_at: Option<Seq>,
    /// How many more events the stream yields before it ends, under the
    /// query's limit; `None` for no limit.
    remaining: Option<u32>,
}

impl<R> LiveRead<R> {
    pub(crate) fn new(
        source: R,
        subscription: Subscription,
        position: Option<Seq>,
        opened_at: Option<Seq>,
        remaining: Option<u32>,
    ) -> Self {
        Self {
            source,
            subscription,
            position,
            opened_at,
            remaining,
        }
    }

    /// Where the stream is: the sequence of the last event delivered, or
    /// where it starts.
    pub(crate) fn position(&self) -> Option<Seq> {
        self.position
    }

    /// Whether the store has closed the stream.
    pub(crate) fn is_closed(&self) -> bool {
        self.subscription.is_closed()
    }
}

impl<R: LiveSource> LiveRead<R> {
    /// The next event, the refusal of a closed stream, a failed read, a
    /// wait, or `None` once the stream has yielded as many events as its
    /// limit allows. Go: `liveEventStream.Next`, less the limit, which Go
    /// does not have.
    pub(crate) fn poll_next(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<StreamEvent, Error<R::Error>>>> {
        if self.remaining == Some(0) {
            return Poll::Ready(None);
        }
        self.poll_event(context).map(|item| {
            if item.is_ok() {
                self.remaining = self.remaining.map(|remaining| remaining.saturating_sub(1));
            }
            Some(item)
        })
    }

    /// The next event, the refusal of a closed stream, a failed read, or a
    /// wait.
    fn poll_event(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Result<StreamEvent, Error<R::Error>>> {
        // The waker is kept before the checks, so that a close or an
        // append after them wakes this poll's task.
        let registration = &self.subscription.registration;
        registration.wait_with(context.waker());
        if registration.closed.load(Ordering::SeqCst) {
            return Poll::Ready(Err(Error::StreamClosed));
        }
        let event = match self
            .source
            .next_event(self.position, &registration.selection)
        {
            Ok(Some(event)) => event,
            Ok(None) => return Poll::Pending,
            Err(error) => return Poll::Ready(Err(Error::Store(error))),
        };
        let seq = event.metadata.seq;
        self.position = Some(seq);
        let state = StreamState::default()
            .with_online(Some(seq) > self.opened_at)
            .with_position(StreamPosition::default().with_seq(seq));
        Poll::Ready(Ok(StreamEvent { event, state }))
    }
}
