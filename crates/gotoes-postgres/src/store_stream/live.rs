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

use super::start::Started;
use super::{State, Step, StoreStream};
use crate::live_stream::LiveStream;
use crate::{ConnectionSource, Error};

/// An item of a live read.
pub(super) type Item = Result<StreamEvent, Error>;

/// The next event of a live read, with the read handed back.
pub(super) type LiveFetch<S, C> = Pin<Box<dyn Future<Output = (LiveStream<S, C>, Item)> + Send>>;

/// A live read's start, with the read handed back.
pub(super) type LiveStartFetch<S, C> =
    Pin<Box<dyn Future<Output = (LiveStream<S, C>, Result<Started, Error>)> + Send>>;

/// The future of `stream`'s start.
pub(super) fn fetch_start<S, C>(mut stream: LiveStream<S, C>) -> LiveStartFetch<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    Box::pin(async move {
        let start = stream.start().await;
        (stream, start)
    })
}

/// The state a live read goes back to once its start is known: holding
/// `held`, the item of a read that finished first, if there is one.
fn after_start<S, C>(stream: LiveStream<S, C>, held: Option<Box<Item>>) -> State<S, C> {
    match held {
        Some(item) => State::LiveHeld(Box::new(stream), item),
        None => State::Live(Box::new(stream)),
    }
}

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

    /// One step of a live read's start from `state`, a live state.
    pub(super) fn live_start_step(
        &mut self,
        state: State<S, C>,
        context: &mut Context<'_>,
    ) -> ControlFlow<Poll<Result<Started, Error>>> {
        match state {
            State::Live(stream) => {
                self.state = State::LiveStarting(fetch_start(*stream), None);
            }
            State::LiveHeld(stream, item) => {
                self.state = State::LiveStarting(fetch_start(*stream), Some(item));
            }
            State::LiveFetching(mut pending) => match pending.as_mut().poll(context) {
                Poll::Pending => {
                    self.state = State::LiveFetching(pending);
                    return ControlFlow::Break(Poll::Pending);
                }
                Poll::Ready((stream, item)) => {
                    self.state = State::LiveHeld(Box::new(stream), Box::new(item));
                }
            },
            State::LiveStarting(mut pending, held) => match pending.as_mut().poll(context) {
                Poll::Pending => {
                    self.state = State::LiveStarting(pending, held);
                    return ControlFlow::Break(Poll::Pending);
                }
                Poll::Ready((stream, start)) => {
                    self.state = after_start(stream, held);
                    return ControlFlow::Break(Poll::Ready(start));
                }
            },
            other => self.state = other,
        }
        ControlFlow::Continue(())
    }

    /// One step of a poll while the live read's start is being reported:
    /// once it is known, the read goes on, from the held item if there is
    /// one. A failed start is not yielded: the next read resolves the
    /// start again and yields its error.
    pub(super) fn starting_step(
        &mut self,
        mut pending: LiveStartFetch<S, C>,
        held: Option<Box<Item>>,
        context: &mut Context<'_>,
    ) -> Step {
        match pending.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::LiveStarting(pending, held);
                ControlFlow::Break(Poll::Pending)
            }
            Poll::Ready((stream, _)) => {
                self.state = after_start(stream, held);
                ControlFlow::Continue(())
            }
        }
    }
}
