//! The live form of the stream: one future at a time for the live read's
//! next event, which hands the read back. A live stream ends only once it
//! has delivered its limit (`StoreStream`'s step checks it): after
//! an error it yields the next item when polled again, which is the same
//! error for one that has ended (Go's `failure`, and `ErrStreamClosed`
//! after `Close`).

use std::future::Future;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use gotoes::{Clock, StreamEvent};

use super::{State, Step, StoreStream};
use crate::live_stream::LiveStream;
use crate::{ConnectionSource, Error};

/// An item of a live read.
pub(super) type Item = Result<StreamEvent, Error>;

/// The next event of a live read, with the read handed back.
pub(super) type LiveFetch<S, C> = Pin<Box<dyn Future<Output = (LiveStream<S, C>, Item)> + Send>>;

/// The future of `stream`'s next event.
pub(super) fn fetch<S, C>(mut stream: LiveStream<S, C>) -> LiveFetch<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    Box::pin(async move {
        let next = stream.next().await;
        (stream, next)
    })
}

impl<S, C> StoreStream<S, C> {
    /// A stream of what `stream` reads live.
    pub(crate) fn live(stream: LiveStream<S, C>) -> Self {
        Self {
            state: State::Live(Box::new(stream)),
            known: None,
        }
    }
}

impl<S, C> StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// One step of a live read waiting for its next event.
    pub(super) fn live_step(
        &mut self,
        mut pending: LiveFetch<S, C>,
        context: &mut Context<'_>,
    ) -> Step {
        match pending.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::LiveFetching(pending);
                ControlFlow::Break(Poll::Pending)
            }
            Poll::Ready((stream, next)) => {
                self.state = State::Live(Box::new(stream));
                ControlFlow::Break(Poll::Ready(Some(next)))
            }
        }
    }
}
