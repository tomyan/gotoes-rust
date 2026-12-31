//! A stream for a stand-in store whose items and `QueryStart` answers the
//! test gives (founder decision 111; factoring finding 172). Go has none:
//! each Go test writes its stand-in stream by hand, and Go has no
//! `QueryStart` (decision 77).

use std::collections::VecDeque;
use std::fmt;
use std::future::{Future, ready};
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{QueryStart, Seq, StartWindow, StreamEvent};
use time::OffsetDateTime;

#[cfg(test)]
mod tests;

/// What one poll of a scripted stream gives.
type Polled<E> = Poll<Option<Result<StreamEvent, E>>>;

/// The function that answers each poll.
type PollFn<E> = Box<dyn FnMut(&mut Context<'_>) -> Polled<E> + Send>;

/// A stream for a stand-in store's `EventStore::EventStream`, whose items
/// are given ([`new`](Self::new)) or made by a function the test gives
/// ([`polled_by`](Self::polled_by)), and whose [`QueryStart`] answers are
/// the ones the `with_` methods give: `Ok(None)` for each that is not
/// given, a stream from the first event with no window and no time.
#[must_use = "streams do nothing unless polled"]
pub struct ScriptedStream<E> {
    poll: PollFn<E>,
    start_after: Result<Option<Seq>, E>,
    window: Result<Option<StartWindow>, E>,
    start_time: Result<Option<OffsetDateTime>, E>,
}

impl<E: Send + 'static> ScriptedStream<E> {
    /// A stream that yields `items` in order, one at each poll, then ends:
    /// `None` at every poll after. An `Err` item is yielded as an item and
    /// the stream goes on after it.
    pub fn new(items: impl IntoIterator<Item = Result<StreamEvent, E>>) -> Self {
        let mut items: VecDeque<_> = items.into_iter().collect();
        Self::polled_by(move |_| Poll::Ready(items.pop_front()))
    }

    /// A stream whose every poll is answered by `poll`, given the poll's
    /// context. Dropping the stream drops `poll`.
    pub fn polled_by(poll: impl FnMut(&mut Context<'_>) -> Polled<E> + Send + 'static) -> Self {
        Self {
            poll: Box::new(poll),
            start_after: Ok(None),
            window: Ok(None),
            start_time: Ok(None),
        }
    }
}

impl<E> ScriptedStream<E> {
    /// The stream with [`QueryStart::start_after`] answering `answer` at
    /// every call. A second call replaces the first answer.
    pub fn with_start_after(self, answer: Result<Option<Seq>, E>) -> Self {
        Self {
            start_after: answer,
            ..self
        }
    }

    /// The stream with [`QueryStart::window`] answering `answer` at every
    /// call. A second call replaces the first answer.
    pub fn with_window(self, answer: Result<Option<StartWindow>, E>) -> Self {
        Self {
            window: answer,
            ..self
        }
    }

    /// The stream with [`QueryStart::start_time`] answering `answer` at
    /// every call. A second call replaces the first answer.
    pub fn with_start_time(self, answer: Result<Option<OffsetDateTime>, E>) -> Self {
        Self {
            start_time: answer,
            ..self
        }
    }
}

impl<E> Stream for ScriptedStream<E> {
    type Item = Result<StreamEvent, E>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Polled<E> {
        (self.poll)(context)
    }
}

/// The stream pins nothing of its own: its items come from a boxed
/// function, and its answers are cloned, never polled.
impl<E> Unpin for ScriptedStream<E> {}

impl<E: Clone + Send> QueryStart for ScriptedStream<E> {
    type Error = E;

    fn start_after(&mut self) -> impl Future<Output = Result<Option<Seq>, E>> + Send {
        ready(self.start_after.clone())
    }

    fn window(&mut self) -> impl Future<Output = Result<Option<StartWindow>, E>> + Send {
        ready(self.window.clone())
    }

    fn start_time(&mut self) -> impl Future<Output = Result<Option<OffsetDateTime>, E>> + Send {
        ready(self.start_time.clone())
    }
}

/// Writes the three answers; the items cannot be shown, since they may be
/// made by a function.
impl<E: fmt::Debug> fmt::Debug for ScriptedStream<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ScriptedStream")
            .field("start_after", &self.start_after)
            .field("window", &self.window)
            .field("start_time", &self.start_time)
            .finish_non_exhaustive()
    }
}
