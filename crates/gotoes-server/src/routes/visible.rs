//! The events of a read that its caller may see: the store's stream passed
//! through the read scope's filter/map, when the scope has one. Go:
//! `authorise/filter_map.go`'s `filterMapStream`.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{Event, Seq, StoreError, StoreErrorDetail, StoreErrorKind, StreamEvent, StreamState};

#[cfg(test)]
mod tests;

/// A future that can be held across polls of the stream that awaits it.
pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// An error of an application's callback, kept as its source.
pub(crate) type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A filter/map's answer for one event.
type Answer = BoxFuture<Result<Option<Event>, BoxError>>;

/// A read scope's filter/map, with the caller it was resolved for.
pub(crate) trait FilterMap: Send + Sync {
    /// The event to deliver in place of `event`, with the metadata it was
    /// read with; or `None` to leave it out.
    fn apply(&self, event: Event) -> Answer;
}

/// The failure of a filter/map: Go's `event filter/map failed: %w`.
#[derive(Debug)]
pub(crate) struct FilterMapFailure(pub(crate) BoxError);

impl fmt::Display for FilterMapFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "event filter/map failed: {}", self.0)
    }
}

impl std::error::Error for FilterMapFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&*self.0)
    }
}

/// An error of a read as the server serves it: the store's, or the
/// filter/map's, whose kind is `Other` and so is answered `internal`.
#[derive(Debug)]
pub(crate) enum Served<E> {
    /// The store's error, answered as slice B1 answers it.
    Store(E),
    /// The filter/map's error.
    FilterMap(FilterMapFailure),
}

impl<E: StoreError + 'static> Served<E> {
    fn store(&self) -> Option<&E> {
        match self {
            Self::Store(error) => Some(error),
            Self::FilterMap(_) => None,
        }
    }
}

impl<E: fmt::Display> fmt::Display for Served<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => fmt::Display::fmt(error, formatter),
            Self::FilterMap(failure) => fmt::Display::fmt(failure, formatter),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Served<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(error) => error.source(),
            Self::FilterMap(failure) => failure.source(),
        }
    }
}

/// The store's error's kind and details, passed through; a filter/map's
/// failure has kind `Other` and no details.
impl<E: StoreError + 'static> StoreError for Served<E> {
    fn kind(&self) -> StoreErrorKind {
        self.store().map_or(StoreErrorKind::Other, StoreError::kind)
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        self.store()?.detail()
    }

    fn held_store_error(&self) -> Option<&dyn StoreError> {
        self.store()?.held_store_error()
    }

    fn existing_seq(&self) -> Option<Seq> {
        self.store()?.existing_seq()
    }

    fn conflict_reason(&self) -> Option<gotoes::IdempotencyConflictReason> {
        self.store()?.conflict_reason()
    }

    fn batch_position(&self) -> Option<usize> {
        self.store()?.batch_position()
    }
}

/// The store's stream `St`, each event passed through the filter/map when
/// there is one: an event it leaves out is skipped and the next read; its
/// first error is yielded and ends the stream, whose store stream is then
/// dropped. The store's errors and its end pass through.
pub(crate) struct Visible<St> {
    events: Option<Pin<Box<St>>>,
    filter_map: Option<Arc<dyn FilterMap>>,
    /// The filter/map's answer for an event read, with the event's state.
    pending: Option<(StreamState, Answer)>,
}

impl<St> Visible<St> {
    /// `events`, passed through `filter_map` when it is `Some`.
    pub(crate) fn new(events: St, filter_map: Option<Arc<dyn FilterMap>>) -> Self {
        Self {
            events: Some(Box::pin(events)),
            filter_map,
            pending: None,
        }
    }
}

impl<St> Unpin for Visible<St> {}

impl<St, E> Stream for Visible<St>
where
    St: Stream<Item = Result<StreamEvent, E>>,
{
    type Item = Result<StreamEvent, Served<E>>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = Pin::into_inner(self);
        loop {
            if let Some(answer) = this.poll_pending(context) {
                return answer;
            }
            let Some(events) = this.events.as_mut() else {
                return Poll::Ready(None);
            };
            let item = match events.as_mut().poll_next(context) {
                Poll::Ready(Some(Ok(item))) => item,
                Poll::Ready(Some(Err(error))) => {
                    return Poll::Ready(Some(Err(Served::Store(error))));
                }
                Poll::Ready(None) => return Poll::Ready(None),
                Poll::Pending => return Poll::Pending,
            };
            match &this.filter_map {
                Some(filter_map) => {
                    this.pending = Some((item.state, filter_map.apply(item.event)));
                }
                None => return Poll::Ready(Some(Ok(item))),
            }
        }
    }
}

impl<St> Visible<St> {
    /// The answer for the event whose filter/map is pending, if it decides
    /// one: `None` when nothing is pending or the event is left out.
    #[expect(
        clippy::type_complexity,
        reason = "the type is the stream's own `poll_next` result, wrapped in an `Option` for nothing decided"
    )]
    fn poll_pending<E>(
        &mut self,
        context: &mut Context<'_>,
    ) -> Option<Poll<Option<Result<StreamEvent, Served<E>>>>> {
        let (state, answer) = self.pending.as_mut()?;
        let decided = match answer.as_mut().poll(context) {
            Poll::Ready(decided) => decided,
            Poll::Pending => return Some(Poll::Pending),
        };
        let state = state.clone();
        self.pending = None;
        match decided {
            Ok(Some(event)) => Some(Poll::Ready(Some(Ok(StreamEvent { event, state })))),
            Ok(None) => None,
            Err(error) => {
                self.events = None;
                Some(Poll::Ready(Some(Err(Served::FilterMap(FilterMapFailure(
                    error,
                ))))))
            }
        }
    }
}
