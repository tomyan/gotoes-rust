//! The start a live stream reports (`gotoes::LiveStart`, founder decision
//! 77): asked of the stream between polls, with nothing lost when the
//! asking future is dropped, since every step of it is held in the
//! stream's state. Go keeps the start to itself (`startLive`).

use std::future::{Future, poll_fn};
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use gotoes::{Clock, LiveStart, NotSupported, Seq};

use super::live::Item;
use super::{State, Step, StoreStream};
use crate::live_stream::LiveStream;
use crate::{ConnectionSource, Error};

/// A live read's start, with the read handed back.
pub(super) type LiveStartFetch<S, C> =
    Pin<Box<dyn Future<Output = (LiveStream<S, C>, Result<Option<Seq>, Error>)> + Send>>;

/// The future of `stream`'s start.
fn fetch_start<S, C>(mut stream: LiveStream<S, C>) -> LiveStartFetch<S, C>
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

impl<S, C> StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// One poll of the stream's start: the refusal of a refused stream,
    /// `NotSupported` for one that is not live, or the live read's start,
    /// once a read in progress has finished.
    fn poll_start(&mut self, context: &mut Context<'_>) -> Poll<Result<Option<Seq>, Error>> {
        loop {
            match std::mem::replace(&mut self.state, State::Ended) {
                State::Refused(refusal) => {
                    let error = refusal.to_error();
                    self.state = State::Refused(refusal);
                    return Poll::Ready(Err(error));
                }
                State::Live(stream) => {
                    self.state = State::LiveStarting(fetch_start(*stream), None);
                }
                State::LiveHeld(stream, item) => {
                    self.state = State::LiveStarting(fetch_start(*stream), Some(item));
                }
                State::LiveFetching(mut pending) => match pending.as_mut().poll(context) {
                    Poll::Pending => {
                        self.state = State::LiveFetching(pending);
                        return Poll::Pending;
                    }
                    Poll::Ready((stream, item)) => {
                        self.state = State::LiveHeld(Box::new(stream), Box::new(item));
                    }
                },
                State::LiveStarting(mut pending, held) => match pending.as_mut().poll(context) {
                    Poll::Pending => {
                        self.state = State::LiveStarting(pending, held);
                        return Poll::Pending;
                    }
                    Poll::Ready((stream, start)) => {
                        self.state = after_start(stream, held);
                        return Poll::Ready(start);
                    }
                },
                other => {
                    self.state = other;
                    let operation = "the start of a stream that is not live";
                    return Poll::Ready(Err(Error::NotSupported(NotSupported::new(operation))));
                }
            }
        }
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

impl<S, C> LiveStart for StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    type Error = Error;

    /// As [`QueryStream`](crate::QueryStream)'s.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        poll_fn(|context| self.poll_start(context)).await
    }
}
