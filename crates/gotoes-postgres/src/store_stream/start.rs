//! Where a stream starts (`gotoes::QueryStart`, founder decisions 77 and
//! 90): asked of the stream between polls, with nothing lost when the
//! asking future is dropped, since every step of it is held in the
//! stream's state. Go keeps the start to itself (`startLive`,
//! `resolveStart`) and has no window.

use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use gotoes::{Clock, Event, NotSupported, QueryStart, Seq, StartWindow};
use time::OffsetDateTime;

use super::{State, Step, StoreStream};
use crate::ordered_reader::OrderedReader;
use crate::{ConnectionSource, Error};

pub(super) use crate::started::Started;

/// A historical read's start, with the read handed back.
pub(super) type StartFetch<S, C> =
    Pin<Box<dyn Future<Output = (OrderedReader<S, C>, Result<(), Error>)> + Send>>;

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
            State::HistoricalHeld(reader, error) => self.held_start(reader, error),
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
    /// are kept for the polls, and its error is held (`held_start`).
    fn held_batch(&mut self, reader: OrderedReader<S, C>, read: Result<Vec<Event>, Error>) {
        self.state = match read {
            Ok(events) => State::Idle(Box::new(reader), events.into()),
            Err(error) => State::HistoricalHeld(Box::new(reader), error),
        };
    }

    /// The start of a historical read that holds `error`: once the start
    /// is resolved, the error is kept for the next poll; before then the
    /// start is resolved again, and its failure is the one given.
    fn held_start(
        &mut self,
        reader: Box<OrderedReader<S, C>>,
        error: Error,
    ) -> ControlFlow<Poll<Result<Started, Error>>> {
        if let Some(started) = reader.started() {
            self.state = State::HistoricalHeld(reader, error);
            return ControlFlow::Break(Poll::Ready(Ok(started)));
        }
        self.state = State::Idle(reader, VecDeque::new());
        ControlFlow::Continue(())
    }
}

impl<S, C> QueryStart for StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    type Error = Error;

    /// As [`QueryStream`](crate::QueryStream)'s.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        poll_fn(|context| self.poll_start(context))
            .await
            .map(|started| started.after)
    }

    /// As [`QueryStream`](crate::QueryStream)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        poll_fn(|context| self.poll_start(context))
            .await
            .map(|started| started.window)
    }

    /// As [`QueryStream`](crate::QueryStream)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        poll_fn(|context| self.poll_start(context))
            .await
            .map(|started| started.time)
    }
}
