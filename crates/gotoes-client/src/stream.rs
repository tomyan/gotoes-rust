//! The stream of a query: a historical response (`PROTOCOL.md` section 6),
//! a live stream (section 7), or events already read.

mod body;
mod connection;
mod frame;
mod historical;
mod lines;
mod live;

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::{FusedStream, Stream};
use gotoes::{
    Event, Filter, LiveStart, QueryOptions, Seq, StreamEvent, StreamPosition, StreamState,
};

use crate::query::{Route, route};
use crate::{Client, Error, UnsupportedQuery, UnsupportedReason};
use historical::Historical;
use live::Live;

/// An item of a stream.
type Item = Result<StreamEvent, Error>;

/// Where a live stream starts, or why the stream has no start to report.
type StartAfter = Result<Option<Seq>, Error>;

/// The future of one item, which hands back the reader.
type Step = Pin<Box<dyn Future<Output = (Option<Item>, Reader)> + Send>>;

/// What a stream reads its items from.
#[derive(Debug)]
enum Reader {
    Historical(Historical),
    Live(Box<Live>),
    /// Events already read.
    Read(VecDeque<StreamEvent>),
    /// An error, the stream's one item.
    Failed(Error),
    Ended,
}

impl Reader {
    /// The next item, and the reader for the items after it.
    async fn step(self) -> (Option<Item>, Self) {
        match self {
            Self::Historical(mut historical) => {
                let item = historical.next().await;
                (item, Self::Historical(historical))
            }
            Self::Live(mut live) => {
                let item = live.next().await;
                (item, Self::Live(live))
            }
            Self::Read(mut events) => (events.pop_front().map(Ok), Self::Read(events)),
            Self::Failed(error) => (Some(Err(error)), Self::Ended),
            Self::Ended => (None, Self::Ended),
        }
    }

    /// What the reader reads, for [`QueryStream`]'s `Debug`.
    const fn reads(&self) -> &'static str {
        match self {
            Self::Historical(_) => "a historical response",
            Self::Live(_) => "a live stream",
            Self::Read(_) | Self::Ended => "events already read",
            Self::Failed(_) => "no response: the query was refused or not sent",
        }
    }
}

/// Where a stream is.
enum State {
    /// Waiting to be polled for its next item.
    Idle(Reader),
    /// Reading its next item.
    Reading(Step),
    /// Stopped at an error after which it reads nothing more, which it
    /// yields again on every poll.
    Failed(Error),
    /// Ended: it yields no more items.
    Ended,
}

/// The stream of a query of a [`Client`]: a historical query's response
/// (`PROTOCOL.md` section 6), a live stream (section 7), or the snapshot
/// a [`ConsistentSnapshotStore`](gotoes::ConsistentSnapshotStore) builder
/// is given.
///
/// Each item is an event with its state, or an error. The state is
/// [`StreamState::default`] with the event's sequence as its position:
/// `online` is false and `queued` 0, which a remote stream does not carry
/// (section 7). As in Go, an error does not end the stream: an error after
/// which the stream reads nothing more (a refusal of the query, an error
/// the server sent, a response the protocol does not allow, a response
/// cut off) is yielded again on every poll, as Go's `ErrorStream` returns
/// it from every `Next`. The stream ends (`None`) after a historical
/// response's last line, a live stream's `gotoes.stream_end`, or the last
/// of events already read. Dropping the stream closes its connection.
///
/// # Live streams
///
/// Opening a live stream is made again after an attempt with no response,
/// a 5xx, or a connection that closed before its first frame, until
/// [`Settings::retry_deadline`](crate::Settings::retry_deadline). Once
/// open, a connection that closes without `gotoes.stream_end` or
/// `gotoes.error`, breaks, or sends nothing for three heartbeat intervals
/// is made again with `Last-Event-ID`, after waiting 100 ms doubling to
/// 5 s, without end while the server is not reached or answers 5xx
/// (section 7); an error response that is not 5xx stops the stream at
/// that error.
///
/// # Examples
///
/// Every quote received for a delivery, read from a quote store:
///
/// ```no_run
/// use std::future::poll_fn;
/// use std::pin::Pin;
///
/// use futures_core::Stream;
/// use gotoes::{EventStore, Filter, QueryOptions};
/// use gotoes_client::{Client, Error};
///
/// async fn quotes(client: &Client) -> Result<Vec<String>, Error> {
///     let filter = Filter::default()
///         .with_aggregate_type("delivery")
///         .with_aggregate_ids(["delivery-1"])
///         .with_schema_types(["quote_received_v1"]);
///     let mut stream = client.query_events(vec![filter], QueryOptions::default()).await;
///     let mut quotes = Vec::new();
///     while let Some(item) = poll_fn(|context| Pin::new(&mut stream).poll_next(context)).await {
///         quotes.push(item?.event.data.get().to_owned());
///     }
///     Ok(quotes)
/// }
/// # let _ = quotes;
/// ```
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream {
    state: State,
    reads: &'static str,
    /// Where a live stream starts, fixed when it opened.
    start: StartAfter,
}

impl QueryStream {
    /// The stream of a query of `filters` with `options`, opened by
    /// `client`.
    pub(crate) async fn open(client: &Client, filters: &[Filter], options: &QueryOptions) -> Self {
        let (reader, start) = match route(filters, options) {
            Ok(Route::Historical(body)) => {
                let reader = Historical::open(client, body).await;
                let start = match &reader {
                    Reader::Failed(error) => Err(error.clone()),
                    _ => Err(not_live()),
                };
                (reader, start)
            }
            Ok(Route::Live(path)) => Live::open(client, path).await,
            Err(error) => (Reader::Failed(error.clone()), Err(error)),
        };
        Self::new(reader, start)
    }

    /// A stream of `events`, already read.
    pub(crate) fn read(events: VecDeque<StreamEvent>) -> Self {
        Self::new(Reader::Read(events), Err(not_live()))
    }

    fn new(reader: Reader, start: StartAfter) -> Self {
        Self {
            reads: reader.reads(),
            state: State::Idle(reader),
            start,
        }
    }
}

/// The refusal of the start of a stream that is not live.
fn not_live() -> Error {
    UnsupportedQuery::new(UnsupportedReason::NotLive).into()
}

impl LiveStart for QueryStream {
    type Error = Error;

    /// The `id` of the start frame a live stream received when it opened,
    /// `None` for `id: 0` and for an empty `id`, which a server sends for
    /// a stream that does not start at a sequence (`PROTOCOL.md` section
    /// 7); a reconnect does not change it. The future completes when first
    /// polled.
    ///
    /// # Errors
    ///
    /// The error of a stream that failed to open, or of a live stream
    /// whose first frame was `gotoes.error`; [`Error::Response`] for a
    /// live stream whose first frame was not a start frame;
    /// [`Error::NotSupported`] with [`UnsupportedReason::NotLive`] for a
    /// historical query's stream or a snapshot.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        self.start.clone()
    }
}

impl Stream for QueryStream {
    type Item = Item;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Item>> {
        let mut step = match std::mem::replace(&mut self.state, State::Ended) {
            State::Idle(reader) => Box::pin(reader.step()),
            State::Reading(step) => step,
            State::Failed(error) => {
                self.state = State::Failed(error.clone());
                return Poll::Ready(Some(Err(error)));
            }
            State::Ended => return Poll::Ready(None),
        };
        match step.as_mut().poll(context) {
            Poll::Pending => {
                self.state = State::Reading(step);
                Poll::Pending
            }
            Poll::Ready((Some(Ok(event)), reader)) => {
                self.state = State::Idle(reader);
                Poll::Ready(Some(Ok(event)))
            }
            Poll::Ready((Some(Err(error)), _)) => {
                self.state = State::Failed(error.clone());
                Poll::Ready(Some(Err(error)))
            }
            // The end: the state stays `Ended`.
            Poll::Ready((None, _)) => Poll::Ready(None),
        }
    }
}

impl FusedStream for QueryStream {
    /// Whether the stream has ended.
    fn is_terminated(&self) -> bool {
        matches!(self.state, State::Ended)
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "the start is what `start_after` reports; `Debug` writes what the stream is doing, as its row in MAPPING.md says"
)]
impl fmt::Debug for QueryStream {
    /// What the stream reads, whether it is reading an item, whether it
    /// has stopped at an error, and whether it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("QueryStream")
            .field("reads", &self.reads)
            .field("reading", &matches!(self.state, State::Reading(_)))
            .field("failed", &matches!(self.state, State::Failed(_)))
            .field("ended", &matches!(self.state, State::Ended))
            .finish()
    }
}

/// The item of `event`: its state as a remote stream reports it.
fn stream_event(event: Event) -> StreamEvent {
    let position = StreamPosition::default().with_seq(event.metadata.seq);
    StreamEvent {
        state: StreamState::default().with_position(position),
        event,
    }
}

/// The next item of `stream`.
pub(crate) async fn next(stream: &mut QueryStream) -> Option<Item> {
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}
