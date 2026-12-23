//! The stream a query returns. Go: `postgresHistoricalStream`
//! (`historical_stream.go`), and the `ErrorStream` and `SliceStream` the
//! store returns for a refusal, a `FromNow` read and a snapshot, at commit
//! d9c89c7.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::{FusedStream, Stream};
use gotoes::{Clock, Event, StreamEvent, StreamPosition, StreamState, SystemClock};

use crate::live_stream::LiveStream;
use crate::ordered_reader::OrderedReader;
use crate::{ConnectionSource, Error};

mod live;
mod refusal;
mod start;

pub(crate) use refusal::Refusal;

#[cfg(test)]
mod tests;

/// The next batch of a historical read, with the reader handed back.
type Fetch<S, C> =
    Pin<Box<dyn Future<Output = (OrderedReader<S, C>, Result<Vec<Event>, Error>)> + Send>>;

/// The stream core of [`QueryStream`](crate::QueryStream), on any
/// connection source; the public stream wraps it on a pool.
#[must_use = "a stream does nothing unless it is polled"]
pub(crate) struct StoreStream<S = deadpool_postgres::Pool, C = SystemClock> {
    state: State<S, C>,
    /// Where the stream started, once it is known and no longer in the
    /// state: fixed when a historical `Now` read was made, or kept when a
    /// historical read ended.
    known: Option<crate::started::Started>,
}

/// Where the stream is.
enum State<S, C> {
    /// Refused: the same error from every poll, as Go's `ErrorStream`.
    Refused(Refusal),
    /// Events already read, without positions: a snapshot, or nothing.
    Events(VecDeque<Event>),
    /// A historical read, between batches.
    Idle(Box<OrderedReader<S, C>>, VecDeque<Event>),
    /// A historical read waiting for its next batch.
    Fetching(Fetch<S, C>),
    /// A historical read resolving its start, asked for between polls,
    /// with the events of a batch read before.
    Starting(start::StartFetch<S, C>, VecDeque<Event>),
    /// A historical read with the error of a batch that was being read
    /// while its start was asked for, kept for the next poll.
    HistoricalHeld(Box<OrderedReader<S, C>>, Error),
    /// A live read, between events.
    Live(Box<LiveStream<S, C>>),
    /// A live read waiting for its next event.
    LiveFetching(live::LiveFetch<S, C>),
    /// A live read reporting its start, with the item of a read that
    /// finished first, kept for the next poll.
    LiveStarting(live::LiveStartFetch<S, C>, Option<Box<live::Item>>),
    /// A live read with the item of a read that finished while its start
    /// was asked for, kept for the next poll.
    LiveHeld(Box<LiveStream<S, C>>, Box<live::Item>),
    /// Ended.
    Ended,
}

impl<S, C> StoreStream<S, C> {
    /// A stream whose every item is `refusal`'s error.
    pub(crate) const fn refused(refusal: Refusal) -> Self {
        Self {
            state: State::Refused(refusal),
            known: None,
        }
    }

    /// A stream of `events`, already read, each with no position, as Go's
    /// `SliceStream` gives the snapshot builder.
    pub(crate) fn of_events(events: Vec<Event>) -> Self {
        Self {
            state: State::Events(events.into()),
            known: None,
        }
    }

    /// A historical `Now` read's stream: no event, started after `after`.
    pub(crate) const fn of_now(after: Option<gotoes::Seq>) -> Self {
        Self {
            state: State::Events(VecDeque::new()),
            known: Some(crate::started::Started::after(after)),
        }
    }

    /// A stream of what `reader` reads.
    pub(crate) fn reading(reader: OrderedReader<S, C>) -> Self {
        Self {
            state: State::Idle(Box::new(reader), VecDeque::new()),
            known: None,
        }
    }
}

/// An event with its position: its sequence and its time. Go:
/// `historical_stream.go`'s `StreamState`.
fn positioned(event: Event) -> StreamEvent {
    let position = StreamPosition::default()
        .with_seq(event.metadata.seq)
        .with_timestamp(event.metadata.created);
    StreamEvent {
        event,
        state: StreamState::default().with_position(position),
    }
}

impl<S, C> Unpin for StoreStream<S, C> {}

impl<S, C> FusedStream for StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// True once the stream has ended: a refused stream never does.
    fn is_terminated(&self) -> bool {
        matches!(&self.state, State::Ended)
    }
}

impl<S, C> Stream for StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        loop {
            if let ControlFlow::Break(poll) = this.step(context) {
                return poll;
            }
        }
    }
}

/// What one step of the stream gives: what `poll_next` returns, or
/// `Continue` when the state changed and the stream steps again.
pub(super) type Step = ControlFlow<Poll<Option<Result<StreamEvent, Error>>>>;

impl<S, C> StoreStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// One step of the stream.
    fn step(&mut self, context: &mut Context<'_>) -> Step {
        match std::mem::replace(&mut self.state, State::Ended) {
            State::Ended => ControlFlow::Break(Poll::Ready(None)),
            State::Refused(refusal) => {
                let error = refusal.to_error();
                self.state = State::Refused(refusal);
                ControlFlow::Break(Poll::Ready(Some(Err(error))))
            }
            State::Events(mut events) => {
                let Some(event) = events.pop_front() else {
                    return ControlFlow::Break(Poll::Ready(None));
                };
                self.state = State::Events(events);
                let state = StreamState::default();
                ControlFlow::Break(Poll::Ready(Some(Ok(StreamEvent { event, state }))))
            }
            State::Idle(reader, batch) => self.next_of(*reader, batch),
            State::HistoricalHeld(reader, error) => {
                self.state = State::Idle(reader, VecDeque::new());
                ControlFlow::Break(Poll::Ready(Some(Err(error))))
            }
            State::Starting(pending, batch) => {
                self.historical_starting_step(pending, batch, context)
            }
            // A live read ends once it has delivered its limit; the read is
            // dropped, and its start kept.
            State::Live(stream) if stream.at_limit() => {
                self.known = stream.started();
                ControlFlow::Break(Poll::Ready(None))
            }
            State::Live(stream) => {
                self.state = State::LiveFetching(live::fetch(*stream));
                ControlFlow::Continue(())
            }
            State::LiveFetching(pending) => self.live_step(pending, context),
            State::LiveStarting(pending, held) => self.starting_step(pending, held, context),
            State::LiveHeld(stream, item) => {
                self.state = State::Live(stream);
                ControlFlow::Break(Poll::Ready(Some(*item)))
            }
            State::Fetching(pending) => self.fetching_step(pending, context),
        }
    }

    /// One step while a historical batch is being read.
    fn fetching_step(&mut self, mut pending: Fetch<S, C>, context: &mut Context<'_>) -> Step {
        match pending.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::Fetching(pending);
                ControlFlow::Break(Poll::Pending)
            }
            Poll::Ready((reader, Err(error))) => {
                // Go's next `Next` reads again from where the read was.
                self.state = State::Idle(Box::new(reader), VecDeque::new());
                ControlFlow::Break(Poll::Ready(Some(Err(error))))
            }
            Poll::Ready((reader, Ok(events))) => self.first_of(reader, events.into()),
        }
    }

    /// The next event of `batch`, or, when it has none, the read's next
    /// batch, which the next step polls.
    fn next_of(&mut self, reader: OrderedReader<S, C>, batch: VecDeque<Event>) -> Step {
        if batch.is_empty() {
            self.state = State::Fetching(fetch(reader));
            return ControlFlow::Continue(());
        }
        self.first_of(reader, batch)
    }

    /// The first event of a batch the read gave; none ends the stream, as
    /// Go's stream is done when a batch is empty.
    fn first_of(&mut self, reader: OrderedReader<S, C>, mut batch: VecDeque<Event>) -> Step {
        let Some(event) = batch.pop_front() else {
            self.known = reader.started();
            return ControlFlow::Break(Poll::Ready(None));
        };
        self.state = State::Idle(Box::new(reader), batch);
        ControlFlow::Break(Poll::Ready(Some(Ok(positioned(event)))))
    }
}

/// The future of `reader`'s next batch, which hands the reader back.
fn fetch<S, C>(mut reader: OrderedReader<S, C>) -> Fetch<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    Box::pin(async move {
        let batch = reader.next_batch().await;
        (reader, batch)
    })
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "the start is what `QueryStart` reports; `Debug` writes what the stream is doing"
)]
impl<S, C> fmt::Debug for StoreStream<S, C> {
    /// What the stream is doing: refused, reading, live or ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &self.state {
            State::Refused(_) => "refused",
            State::Events(events) if !events.is_empty() => "reading",
            State::Idle(..)
            | State::Fetching(_)
            | State::Starting(..)
            | State::HistoricalHeld(..) => "reading",
            State::Live(_)
            | State::LiveFetching(_)
            | State::LiveStarting(..)
            | State::LiveHeld(..) => "live",
            State::Events(_) | State::Ended => "ended",
        };
        formatter
            .debug_struct("QueryStream")
            .field("state", &state)
            .finish()
    }
}
