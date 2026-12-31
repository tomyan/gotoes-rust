//! The stream a query gives: a refusal, the events of a historical read,
//! or a live read. Go: the three streams the memory store's `QueryEvents`
//! returns, `stream.ErrorStream`, `deliveringStream` (`delivery.go`) over
//! a `stream.SliceStream`, and `liveEventStream` (`live_stream.go`).

use std::convert::Infallible;
use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::vec;

use futures_core::{FusedStream, Stream};
use gotoes::query_rules::ResolvedStart;
use gotoes::{
    Event, EventMetadata, NotSupported, QueryOptions, Seq, Start, StartWindow, StreamEvent,
    StreamPosition, StreamState,
};
use time::OffsetDateTime;

use crate::Error;
use crate::live::{LiveRead, LiveSource, Subscription};

mod start;
#[cfg(test)]
mod tests;

/// Where a query's stream started, fixed when the query is made: what its
/// [`QueryStart`](gotoes::QueryStart) answers report.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_localstore::Started;
///
/// let highest = Seq::try_from(4)?;
/// assert_eq!(Started::after(Some(highest)), Started::after(Some(highest)));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Started {
    after: Option<Seq>,
    window: Option<StartWindow>,
    time: Option<OffsetDateTime>,
}

impl Started {
    /// What a query of `start`, resolved as `resolved`, reports: the start
    /// and window `resolved` gives, and the time of a `Time` start (an
    /// `Interval` start is resolved to one before).
    #[must_use]
    pub fn of<M: AsRef<EventMetadata>>(resolved: &ResolvedStart<M>, start: &Start) -> Self {
        Self {
            after: resolved.start_after(),
            window: resolved.window(),
            time: match start {
                Start::Time(time) => Some(*time),
                _ => None,
            },
        }
    }

    /// A start after `highest`, with no window and no time: what a
    /// historical `Now` read reports without resolving a selection.
    #[must_use]
    pub const fn after(highest: Option<Seq>) -> Self {
        Self {
            after: highest,
            window: None,
            time: None,
        }
    }
}

/// The stream a query on a store gives: each item an event with its state,
/// or an error. `R` is the store's [`LiveSource`] and `E` its failure of a
/// read.
///
/// A refused query yields its refusal on every poll, as Go's stream
/// returns it from every `Next`. A historical read yields each event it
/// selected, offline and with its sequence as its position, then ends. A
/// live read yields every event its source gives, online when above the
/// highest sequence assigned when the query was made, and does not end,
/// unless the query has a limit, after whose last event it ends. Once the
/// store has closed a live stream it yields [`Error::StreamClosed`] on
/// every poll, before any event it has not delivered. A failed read is
/// yielded as [`Error::Store`], and the next poll reads again from the
/// same position. An error does not end the stream.
#[must_use = "a stream does nothing unless it is polled"]
pub struct QueryStream<R, E = Infallible> {
    inner: Inner<R, E>,
    /// Where a query's stream started; `None` for a refused query, whose
    /// refusal answers, and for a snapshot's stream, which is not a
    /// query's.
    started: Option<Started>,
}

enum Inner<R, E> {
    Refused(Error<E>),
    Historical(vec::IntoIter<Event>),
    Live(LiveRead<R>),
    Ended,
}

impl<R, E> QueryStream<R, E> {
    /// A stream that yields `refusal` on every poll, and answers every
    /// [`QueryStart`](gotoes::QueryStart) call with it.
    pub fn refused(refusal: Error<E>) -> Self {
        Self {
            inner: Inner::Refused(refusal),
            started: None,
        }
    }

    /// A historical query's stream of `events`, offline, which started as
    /// `started` says.
    pub fn historical(events: Vec<Event>, started: Started) -> Self {
        Self {
            inner: Inner::Historical(events.into_iter()),
            started: Some(started),
        }
    }

    /// A snapshot's stream of `events`, offline: not a query's, so its
    /// [`QueryStart`](gotoes::QueryStart) calls answer [`Error::NotSupported`].
    pub fn snapshot(events: Vec<Event>) -> Self {
        Self {
            inner: Inner::Historical(events.into_iter()),
            started: None,
        }
    }

    /// A live query's stream: reads through `source` from
    /// `resolved.position()`, held registered by `subscription`, which the
    /// caller registered under its locks; an event above `opened_at`, the
    /// highest sequence assigned when the query was made, is online; it
    /// ends after `options.limit` events when the query has a limit, and
    /// started as [`Started::of`] gives for `resolved` and
    /// `options.start`.
    pub fn live<M: AsRef<EventMetadata>>(
        source: R,
        subscription: Subscription,
        resolved: &ResolvedStart<M>,
        options: &QueryOptions,
        opened_at: Option<Seq>,
    ) -> Self
    where
        R: LiveSource<Error = E>,
    {
        let remaining = options.limit.map(std::num::NonZeroU32::get);
        let read = LiveRead::new(
            source,
            subscription,
            resolved.position(),
            opened_at,
            remaining,
        );
        Self {
            inner: Inner::Live(read),
            started: Some(Started::of(resolved, &options.start)),
        }
    }
}

impl<R, E: Clone> QueryStream<R, E> {
    /// Where the stream started: the refusal of a refused query;
    /// [`Error::StreamClosed`] once the store has closed a live stream;
    /// [`Error::NotSupported`] for a snapshot's stream.
    fn started(&self) -> Result<Started, Error<E>> {
        match &self.inner {
            Inner::Refused(refusal) => return Err(refusal.clone()),
            Inner::Live(read) if read.is_closed() => return Err(Error::StreamClosed),
            Inner::Live(_) | Inner::Historical(_) | Inner::Ended => {}
        }
        self.started.ok_or_else(|| {
            Error::NotSupported(NotSupported::new("the start of a snapshot's stream"))
        })
    }
}

impl<R, E> Unpin for QueryStream<R, E> {}

impl<R: LiveSource<Error = E>, E: Clone> FusedStream for QueryStream<R, E> {
    /// Whether the stream has ended: a historical stream once it has
    /// yielded its last event, and a live stream with a limit once it has
    /// yielded that many events.
    fn is_terminated(&self) -> bool {
        matches!(self.inner, Inner::Ended)
    }
}

impl<R: LiveSource<Error = E>, E: Clone> Stream for QueryStream<R, E> {
    type Item = Result<StreamEvent, Error<E>>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let inner = &mut self.inner;
        let item = match inner {
            Inner::Refused(refusal) => Some(Err(refusal.clone())),
            Inner::Historical(events) => {
                let next = events.next().map(|event| Ok(offline(event)));
                if next.is_none() {
                    *inner = Inner::Ended;
                }
                next
            }
            Inner::Live(read) => {
                let polled = read.poll_next(context);
                if let Poll::Ready(None) = polled {
                    // Dropping the read removes its registration.
                    *inner = Inner::Ended;
                }
                return polled;
            }
            Inner::Ended => None,
        };
        Poll::Ready(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.inner {
            Inner::Refused(_) | Inner::Live(_) => (0, None),
            Inner::Historical(events) => events.size_hint(),
            Inner::Ended => (0, Some(0)),
        }
    }
}

/// A historical event with its state: offline, its sequence its position.
fn offline(event: Event) -> StreamEvent {
    let position = StreamPosition::default().with_seq(event.metadata.seq);
    StreamEvent {
        event,
        state: StreamState::default().with_position(position),
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "where the stream started is what `QueryStart` reports; `Debug` writes what the stream holds, as its row in MAPPING.md says"
)]
impl<R, E: fmt::Debug> fmt::Debug for QueryStream<R, E> {
    /// Writes what the stream holds: a refusal, how many historical
    /// events are left, a live position, or that it has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = formatter.debug_struct("QueryStream");
        match &self.inner {
            Inner::Refused(refusal) => debug.field("refused", refusal),
            Inner::Historical(events) => debug.field("historical_left", &events.len()),
            Inner::Live(read) => debug.field("live_after", &read.position()),
            Inner::Ended => debug.field("ended", &true),
        };
        debug.finish()
    }
}
