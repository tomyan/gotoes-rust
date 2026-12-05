//! Waiting before each error of a stream is passed on, so that a consumer
//! that reads on after an error does not read in a tight loop. Go: the
//! channel of `EventStream.GetChannel` and `GetChannelWithOptions`
//! (`internal/stream/channel.go`, `StreamToChannelWithOptions`).

mod error;
mod options;

#[cfg(test)]
mod tests;

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use futures_core::Stream;

use crate::{Clock, StoreError, StoreErrorKind, StreamEvent};
pub use error::BackoffError;
pub use options::{BackoffOptions, ZeroBackoff};

/// A wait before an error is passed on, and the item holding the error.
type Waiting<S, C> = (Pin<Box<<C as Clock>::Sleep>>, <S as Stream>::Item);

/// What an [`ErrorBackoff`] yields.
type Item<E> = Result<StreamEvent, BackoffError<E>>;

/// A stream that passes on the events of the stream it wraps and waits on
/// its clock before passing on each error. Go: the channel
/// `EventStream.GetChannelWithOptions` returns, as a stream.
///
/// Go's rules, in Go's order, for each item of the wrapped stream:
/// - an event resets the count of consecutive errors and is passed on;
/// - the end of the wrapped stream ends this one;
/// - an error adds one to the count; then an error whose kind is
///   [`StreamClosed`](StoreErrorKind::StreamClosed) is passed on at once
///   and ends this stream; a count above
///   [`max_error_retries`](BackoffOptions::max_error_retries) is answered
///   with [`BackoffError::RetriesExceeded`] in place of the error, and
///   ends this stream; any other error is passed on once the clock has
///   slept `initial_backoff` doubled once for each consecutive error
///   before it (saturating), at most `max_backoff`, and ends this stream
///   when [`close_on_error`](BackoffOptions::close_on_error) is set.
///
/// Once ended it yields `None`. It does its work when polled, so it needs
/// no task of its own; dropping it drops the wrapped stream and any wait.
///
/// # Examples
///
/// A carrier's quote stream that fails once, read with Go's default
/// back-off:
///
/// ```
/// use std::pin::Pin;
///
/// use futures_core::Stream;
/// use gotoes::{
///     BackoffError, BackoffOptions, ErrorBackoff, ReservedKeyError, StreamEvent, SystemClock,
///     check_reserved_key,
/// };
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() {
/// let failure = check_reserved_key("system", "system").unwrap_err();
/// let quotes = OneError(Some(failure.clone()));
/// let mut read = ErrorBackoff::new(quotes, SystemClock, BackoffOptions::default());
/// let first = std::future::poll_fn(|context| Pin::new(&mut read).poll_next(context)).await;
/// assert!(matches!(first, Some(Err(BackoffError::Stream(error))) if error == failure));
/// # }
///
/// /// A stream whose one item is an error.
/// struct OneError(Option<ReservedKeyError>);
///
/// impl Stream for OneError {
///     type Item = Result<StreamEvent, ReservedKeyError>;
///
///     fn poll_next(
///         mut self: Pin<&mut Self>,
///         _: &mut std::task::Context<'_>,
///     ) -> std::task::Poll<Option<Self::Item>> {
///         std::task::Poll::Ready(self.0.take().map(Err))
///     }
/// }
/// ```
pub struct ErrorBackoff<S: Stream, C: Clock> {
    /// The wrapped stream.
    events: Pin<Box<S>>,
    clock: C,
    options: BackoffOptions,
    /// Errors since the last event.
    consecutive_errors: u32,
    /// The wait before an error is passed on, and the error.
    waiting: Option<Waiting<S, C>>,
    /// Whether this stream has ended.
    ended: bool,
}

impl<S, C, E> ErrorBackoff<S, C>
where
    S: Stream<Item = Result<StreamEvent, E>>,
    C: Clock,
    E: StoreError,
{
    /// Wraps `events`, waiting on `clock` as `options` says.
    pub fn new(events: S, clock: C, options: BackoffOptions) -> Self {
        Self {
            events: Box::pin(events),
            clock,
            options,
            consecutive_errors: 0,
            waiting: None,
            ended: false,
        }
    }

    /// What to yield for an error of the wrapped stream: at once, or after
    /// a wait (`None`).
    fn on_error(&mut self, error: E) -> Option<Item<E>> {
        self.consecutive_errors = self.consecutive_errors.saturating_add(1);
        if error.kind() == StoreErrorKind::StreamClosed {
            self.ended = true;
            return Some(Err(BackoffError::Stream(error)));
        }
        let limit = self.options.max_error_retries();
        if limit.is_some_and(|limit| self.consecutive_errors > limit.get()) {
            self.ended = true;
            return Some(Err(BackoffError::RetriesExceeded));
        }
        let wait = self
            .clock
            .sleep(self.options.backoff(self.consecutive_errors));
        self.waiting = Some((Box::pin(wait), Err(error)));
        None
    }

    /// The error waited for, once its wait is over; `Pending` while it
    /// lasts; `None` when nothing is waiting.
    fn poll_wait(&mut self, context: &mut Context<'_>) -> Option<Poll<Option<Item<E>>>> {
        let (wait, _) = self.waiting.as_mut()?;
        if wait.as_mut().poll(context).is_pending() {
            return Some(Poll::Pending);
        }
        let (_, item) = self.waiting.take()?;
        self.ended = self.options.close_on_error();
        Some(Poll::Ready(Some(item.map_err(BackoffError::Stream))))
    }
}

impl<S, C, E> Stream for ErrorBackoff<S, C>
where
    S: Stream<Item = Result<StreamEvent, E>>,
    C: Clock,
    E: StoreError,
{
    type Item = Result<StreamEvent, BackoffError<E>>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        loop {
            if this.ended {
                return Poll::Ready(None);
            }
            if let Some(waited) = this.poll_wait(context) {
                return waited;
            }
            let refused = match ready!(this.events.as_mut().poll_next(context)) {
                None => {
                    this.ended = true;
                    continue;
                }
                Some(Ok(event)) => {
                    this.consecutive_errors = 0;
                    return Poll::Ready(Some(Ok(event)));
                }
                Some(Err(error)) => this.on_error(error),
            };
            if let Some(item) = refused {
                return Poll::Ready(Some(item));
            }
        }
    }
}

/// Nothing of it is pinned in place: the wrapped stream and the wait are
/// boxed, and `poll_next` moves no other field out of a pin.
impl<S: Stream, C: Clock> Unpin for ErrorBackoff<S, C> {}

impl<S: Stream, C: Clock> fmt::Debug for ErrorBackoff<S, C> {
    /// Its options, its count of consecutive errors, and whether it is
    /// waiting or has ended.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ErrorBackoff")
            .field("options", &self.options)
            .field("consecutive_errors", &self.consecutive_errors)
            .field("waiting", &self.waiting.is_some())
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}
