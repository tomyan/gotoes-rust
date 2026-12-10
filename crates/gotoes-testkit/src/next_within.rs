//! The next item of a stream within a deadline, which the tests of several
//! crates read (factoring finding 128).

use std::fmt;
use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use tokio::time::Sleep;

#[cfg(test)]
mod tests;

/// The next item of `stream`, or `None` when it has ended, which must come
/// within `within`.
///
/// `within` is counted from the first poll of the future, which is when an
/// `.await` starts it, on Tokio's timer: the future is polled on a Tokio
/// runtime with time enabled, and on a paused clock `within` is counted on
/// that clock. A stream that is not [`Unpin`] is read through
/// `Pin<&mut S>` or `Pin<Box<S>>`.
///
/// # Panics
///
/// The future panics when neither an item nor the end has come within
/// `within`; the message names `within` and the place this function was
/// called from.
///
/// # Examples
///
/// A historical query of a store that holds no quotes ends at once:
///
/// ```
/// use std::time::Duration;
///
/// use gotoes::{EventStore, QueryOptions};
/// use gotoes_memorystore::MemoryStore;
/// use gotoes_testkit::next_within;
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// let store = MemoryStore::new();
/// let mut quotes = Box::pin(store.query_events(Vec::new(), QueryOptions::default()).await);
///
/// assert!(next_within(&mut quotes, Duration::from_secs(1)).await.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[track_caller]
pub fn next_within<S>(stream: &mut S, within: Duration) -> NextWithin<'_, S>
where
    S: Stream + Unpin + ?Sized,
{
    NextWithin {
        stream,
        within,
        caller: Location::caller(),
        deadline: None,
    }
}

/// The future [`next_within`] returns: the next item of a stream, or
/// `None` at its end, within a deadline.
#[must_use = "futures do nothing unless awaited"]
pub struct NextWithin<'a, S: ?Sized> {
    stream: &'a mut S,
    within: Duration,
    caller: &'static Location<'static>,
    /// The deadline's timer, made at the first poll.
    deadline: Option<Pin<Box<Sleep>>>,
}

impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
    type Output = Option<S::Item>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        if let Poll::Ready(item) = Pin::new(&mut *this.stream).poll_next(context) {
            return Poll::Ready(item);
        }
        let within = this.within;
        let deadline = this
            .deadline
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
        let passed = deadline.as_mut().poll(context).is_ready();
        assert!(
            !passed,
            "no item of the stream within {within:?}, read at {}",
            this.caller
        );
        Poll::Pending
    }
}

impl<S: ?Sized> fmt::Debug for NextWithin<'_, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NextWithin")
            .field("within", &self.within)
            .field("caller", &self.caller)
            .finish_non_exhaustive()
    }
}
