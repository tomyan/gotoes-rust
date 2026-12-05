//! The stream a query returns. Go: `postgresHistoricalStream`
//! (`historical_stream.go`), and the `ErrorStream` and `SliceStream` the
//! store returns for a refusal, a `FromNow` read and a snapshot, at commit
//! d9c89c7.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::{FusedStream, Stream};
use gotoes::{Clock, Event, StreamEvent, StreamPosition, StreamState, SystemClock};

use crate::ordered_reader::OrderedReader;
use crate::{ConnectionSource, Error, ReadError};

#[cfg(test)]
mod tests;

/// The next batch of a historical read, with the reader handed back.
type Fetch<S, C> =
    Pin<Box<dyn Future<Output = (OrderedReader<S, C>, Result<Vec<Event>, Error>)> + Send>>;

/// The events a query returns, in sequence order, each with its position.
/// A historical read reads 100 matching events at a time as it is polled,
/// never past the contiguous watermark (Go's `docs/design/event-storage.md`,
/// section "Stream ordering invariant"), and waits for a transaction that
/// holds a sequence below the highest it can see. An error does not end
/// the stream: a refusal is every item, a row that does not read is
/// every item once the events before it have been given, and any other
/// failure is given once, the next poll reading again from where the read
/// was. Dropping the stream drops the read in progress.
/// Go: the `EventStream` `QueryEvents` returns.
///
/// # Examples
///
/// ```no_run
/// use gotoes::{EventStore, QueryOptions};
/// use gotoes_postgres::PostgresStore;
///
/// # async fn read(store: PostgresStore) -> Result<(), gotoes_postgres::Error> {
/// let mut quotes = store.query_events(Vec::new(), QueryOptions::default()).await;
/// while let Some(item) =
///     std::future::poll_fn(|context| std::pin::Pin::new(&mut quotes).poll_next(context)).await
/// {
///     let event = item?.event;
///     println!("quote {} at {}", event.metadata.id, event.metadata.seq);
/// }
/// # Ok(())
/// # }
/// # use futures_core::{FusedStream, Stream};
/// ```
#[cfg(feature = "deadpool")]
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<S = deadpool_postgres::Pool, C = SystemClock> {
    state: State<S, C>,
}

/// The events a query returns, in sequence order, each with its position.
/// Go: the `EventStream` `QueryEvents` returns.
#[cfg(not(feature = "deadpool"))]
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<S, C = SystemClock> {
    state: State<S, C>,
}

/// Why a query was refused, from which each item's error is made.
#[derive(Debug, Clone)]
pub(crate) enum Refusal {
    /// A live query on a store not started.
    NotStarted,
    /// An option the store does not know.
    NotSupported(&'static str),
    /// A read the query made before it returned failed.
    Read(ReadError),
}

impl Refusal {
    fn to_error(&self) -> Error {
        match self {
            Self::NotStarted => Error::StoreNotStarted,
            Self::NotSupported(operation) => Error::NotSupported { operation },
            Self::Read(error) => Error::Read(error.clone()),
        }
    }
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
    /// Ended.
    Ended,
}

impl<S, C> QueryStream<S, C> {
    /// A stream whose every item is `refusal`'s error.
    pub(crate) const fn refused(refusal: Refusal) -> Self {
        Self {
            state: State::Refused(refusal),
        }
    }

    /// A stream of `events`, already read, each with no position, as Go's
    /// `SliceStream` gives the snapshot builder.
    pub(crate) fn of_events(events: Vec<Event>) -> Self {
        Self {
            state: State::Events(events.into()),
        }
    }

    /// A stream of what `reader` reads.
    pub(crate) fn reading(reader: OrderedReader<S, C>) -> Self {
        Self {
            state: State::Idle(Box::new(reader), VecDeque::new()),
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

impl<S, C> Unpin for QueryStream<S, C> {}

impl<S, C> FusedStream for QueryStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// True once the stream has ended: a refused stream never does.
    fn is_terminated(&self) -> bool {
        matches!(&self.state, State::Ended)
    }
}

impl<S, C> Stream for QueryStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        loop {
            if let Some(poll) = this.step(context) {
                return poll;
            }
        }
    }
}

impl<S, C> QueryStream<S, C>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    /// One step of the stream: what `poll_next` returns, or `None` when
    /// the state changed and the stream steps again.
    fn step(
        &mut self,
        context: &mut Context<'_>,
    ) -> Option<Poll<Option<Result<StreamEvent, Error>>>> {
        match std::mem::replace(&mut self.state, State::Ended) {
            State::Ended => Some(Poll::Ready(None)),
            State::Refused(refusal) => {
                let error = refusal.to_error();
                self.state = State::Refused(refusal);
                Some(Poll::Ready(Some(Err(error))))
            }
            State::Events(mut events) => {
                let event = events.pop_front()?;
                self.state = State::Events(events);
                let state = StreamState::default();
                Some(Poll::Ready(Some(Ok(StreamEvent { event, state }))))
            }
            State::Idle(reader, mut batch) => {
                if let Some(event) = batch.pop_front() {
                    self.state = State::Idle(reader, batch);
                    return Some(Poll::Ready(Some(Ok(positioned(event)))));
                }
                self.state = State::Fetching(fetch(*reader));
                None
            }
            State::Fetching(mut pending) => match pending.as_mut().poll(context) {
                Poll::Pending => {
                    self.state = State::Fetching(pending);
                    Some(Poll::Pending)
                }
                Poll::Ready((reader, Err(error))) => {
                    // Go's next `Next` reads again from where the read was.
                    self.state = State::Idle(Box::new(reader), VecDeque::new());
                    Some(Poll::Ready(Some(Err(error))))
                }
                Poll::Ready((_, Ok(events))) if events.is_empty() => Some(Poll::Ready(None)),
                Poll::Ready((reader, Ok(events))) => {
                    self.state = State::Idle(Box::new(reader), events.into());
                    None
                }
            },
        }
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

impl<S, C> fmt::Debug for QueryStream<S, C> {
    /// What the stream is doing: refused, reading or ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &self.state {
            State::Refused(_) => "refused",
            State::Events(events) if !events.is_empty() => "reading",
            State::Idle(..) | State::Fetching(_) => "reading",
            State::Events(_) | State::Ended => "ended",
        };
        formatter
            .debug_struct("QueryStream")
            .field("state", &state)
            .finish()
    }
}
