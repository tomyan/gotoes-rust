//! Where a stream starts (`gotoes::LiveStart`, founder decisions 77 and
//! 90): asked of the stream between polls, with nothing lost when the
//! asking future is dropped, since every step of it is held in the
//! stream's state. Go keeps the start to itself (`startLive`,
//! `resolveStart`) and has no window.

use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use gotoes::{Clock, Event, LiveStart, NotSupported, Seq, StartWindow};

use super::live::Item;
use super::{State, Step, StoreStream};
use crate::live_stream::LiveStream;
use crate::ordered_reader::OrderedReader;
use crate::{ConnectionSource, Error};

/// Where a stream started: the sequence it starts after, and the window
/// of a `LatestN` query.
pub(super) type Started = (Option<Seq>, Option<StartWindow>);

/// A live read's start, with the read handed back.
pub(super) type LiveStartFetch<S, C> =
    Pin<Box<dyn Future<Output = (LiveStream<S, C>, Result<Started, Error>)> + Send>>;

/// A historical read's start, with the read handed back.
pub(super) type StartFetch<S, C> =
    Pin<Box<dyn Future<Output = (OrderedReader<S, C>, Result<(), Error>)> + Send>>;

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

/// The future of `reader`'s start.
fn fetch_historical_start<S, C>(mut reader: OrderedReader<S, C>) -> StartFetch<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    Box::pin(async move {
        let start = reader.start().await;
        (reader, start)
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

/// The refusal of the start of a snapshot's stream.
fn snapshot_start() -> Error {
    Error::NotSupported(NotSupported::new("the start of a snapshot's stream"))
}

impl<S, C> StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// One poll of the stream's start: the refusal of a refused stream,
    /// what was fixed when the stream was made, a historical read's start
    /// once a batch in progress has been read, or a live read's start once
    /// a read in progress has finished.
    fn poll_start(&mut self, context: &mut Context<'_>) -> Poll<Result<Started, Error>> {
        loop {
            if let Some(known) = self.known {
                return Poll::Ready(Ok(known));
            }
            let state = std::mem::replace(&mut self.state, State::Ended);
            if let ControlFlow::Break(poll) = self.start_step(state, context) {
                return poll;
            }
        }
    }

    /// One step of the stream's start from `state`.
    fn start_step(
        &mut self,
        state: State<S, C>,
        context: &mut Context<'_>,
    ) -> ControlFlow<Poll<Result<Started, Error>>> {
        match state {
            State::Refused(refusal) => {
                let error = refusal.to_error();
                self.state = State::Refused(refusal);
                ControlFlow::Break(Poll::Ready(Err(error)))
            }
            State::Idle(reader, batch) => {
                if let Some(started) = reader.started() {
                    self.state = State::Idle(reader, batch);
                    return ControlFlow::Break(Poll::Ready(Ok(started)));
                }
                self.state = State::Starting(fetch_historical_start(*reader), batch);
                ControlFlow::Continue(())
            }
            State::Starting(pending, batch) => self.poll_historical_start(pending, batch, context),
            State::Fetching(mut pending) => match pending.as_mut().poll(context) {
                Poll::Pending => {
                    self.state = State::Fetching(pending);
                    ControlFlow::Break(Poll::Pending)
                }
                Poll::Ready((reader, read)) => {
                    self.held_batch(reader, read);
                    ControlFlow::Continue(())
                }
            },
            State::Live(_)
            | State::LiveHeld(..)
            | State::LiveFetching(_)
            | State::LiveStarting(..) => self.live_start_step(state, context),
            other => {
                self.state = other;
                ControlFlow::Break(Poll::Ready(Err(snapshot_start())))
            }
        }
    }

    /// One step of a live read's start from `state`, a live state.
    fn live_start_step(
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

    /// One poll of a historical read's start: once resolved, the read is
    /// idle again with `batch`; a failure is given, and the next call or
    /// poll resolves the start again.
    fn poll_historical_start(
        &mut self,
        mut pending: StartFetch<S, C>,
        batch: VecDeque<Event>,
        context: &mut Context<'_>,
    ) -> ControlFlow<Poll<Result<Started, Error>>> {
        match pending.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::Starting(pending, batch);
                ControlFlow::Break(Poll::Pending)
            }
            Poll::Ready((reader, started)) => {
                self.state = State::Idle(Box::new(reader), batch);
                match started {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(error) => ControlFlow::Break(Poll::Ready(Err(error))),
                }
            }
        }
    }

    /// One step of a poll while a historical read's start, asked for
    /// between polls, is being resolved. A failed start is resolved again
    /// by the next batch, which yields its error.
    pub(super) fn historical_starting_step(
        &mut self,
        mut pending: StartFetch<S, C>,
        batch: VecDeque<Event>,
        context: &mut Context<'_>,
    ) -> Step {
        match pending.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::Starting(pending, batch);
                ControlFlow::Break(Poll::Pending)
            }
            Poll::Ready((reader, _)) => {
                self.state = State::Idle(Box::new(reader), batch);
                ControlFlow::Continue(())
            }
        }
    }

    /// A historical batch read while the start was asked for: its events
    /// are kept for the polls; its error, once the start is resolved, is
    /// kept for the next poll, and before then is the start's failure.
    fn held_batch(&mut self, reader: OrderedReader<S, C>, read: Result<Vec<Event>, Error>) {
        match read {
            Ok(events) => self.state = State::Idle(Box::new(reader), events.into()),
            Err(error) if reader.started().is_some() => {
                self.state = State::HistoricalHeld(Box::new(reader), error);
            }
            Err(_) => self.state = State::Idle(Box::new(reader), VecDeque::new()),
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
        poll_fn(|context| self.poll_start(context))
            .await
            .map(|(after, _)| after)
    }

    /// As [`QueryStream`](crate::QueryStream)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        poll_fn(|context| self.poll_start(context))
            .await
            .map(|(_, window)| window)
    }
}
