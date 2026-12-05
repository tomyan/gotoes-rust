//! A fold of events into a projection's state. Go: `Fold` and
//! `reduceAfter` of `fold.go`.

mod error;

use std::fmt;
use std::future::poll_fn;
use std::pin::pin;

use futures_core::Stream;
use gotoes::{Event, Seq, StreamEvent};

use crate::Reducer;

pub use error::{FoldError, ReduceError};

/// A fold in progress: a reducer, the last state it reduced, and the
/// sequence of the last event it reduced.
///
/// An event at or below that sequence is skipped, so repeated delivery
/// does not apply an event twice, and events are applied in strictly
/// ascending order of sequence. After an error the fold keeps the last
/// state and sequence reduced. Go: `Fold`, which returns them beside its
/// error.
///
/// # Examples
///
/// The number of quotes carriers sent, folded from a historical query:
///
/// ```
/// use gotoes::{Event, EventParams, EventStore, Payload, QueryOptions};
/// use gotoes_memorystore::MemoryStore;
/// use gotoes_projection::{Fold, Reducer};
///
/// #[derive(serde::Serialize)]
/// struct QuoteReceived {
///     carrier: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// struct QuoteCount;
///
/// impl Reducer for QuoteCount {
///     type State = u32;
///     type Error = std::convert::Infallible;
///
///     fn initial(&self) -> u32 {
///         0
///     }
///
///     fn reduce(&self, count: &u32, _event: &Event) -> Result<u32, Self::Error> {
///         Ok(count + 1)
///     }
/// }
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// let store = MemoryStore::new();
/// for carrier in ["acme", "swift"] {
///     let quote = QuoteReceived { carrier: carrier.to_owned() };
///     store.add_event(EventParams::new("delivery", "delivery-1", quote)).await?;
/// }
///
/// let mut fold = Fold::new(QuoteCount);
/// fold.apply_stream(store.query_events(Vec::new(), QueryOptions::default()).await).await?;
/// assert_eq!(*fold.state(), 2);
/// assert_eq!(fold.position().map(|seq| seq.get()), Some(2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Fold<R: Reducer> {
    reducer: R,
    state: R::State,
    position: Option<Seq>,
}

impl<R: Reducer> Fold<R> {
    /// A fold that has reduced nothing: its state is the reducer's initial
    /// state, and it has no position.
    #[must_use]
    pub fn new(reducer: R) -> Self {
        let state = reducer.initial();
        Self {
            reducer,
            state,
            position: None,
        }
    }

    /// Takes `state` as the state after the event at `position`, as if
    /// the fold had reduced up to it.
    pub(crate) fn resume(&mut self, state: R::State, position: Option<Seq>) {
        self.state = state;
        self.position = position;
    }

    /// The last state reduced.
    #[must_use]
    pub const fn state(&self) -> &R::State {
        &self.state
    }

    /// The sequence of the last event reduced; `None` before any.
    #[must_use]
    pub const fn position(&self) -> Option<Seq> {
        self.position
    }

    /// The last state reduced, taken from the fold.
    #[must_use]
    pub fn into_state(self) -> R::State {
        self.state
    }

    /// Reduces `event` when its sequence is above the position, and then
    /// takes its sequence as the position; an event at or below the
    /// position is skipped. Go: `reduceAfter`.
    ///
    /// # Errors
    ///
    /// [`ReduceError`] with the reducer's error. The state and position
    /// are left as they were.
    pub fn apply(&mut self, event: &Event) -> Result<(), ReduceError<R::Error>> {
        let seq = event.metadata.seq;
        if self.position.is_some_and(|position| seq <= position) {
            return Ok(());
        }
        self.state = self
            .reducer
            .reduce(&self.state, event)
            .map_err(|source| ReduceError { seq, source })?;
        self.position = Some(seq);
        Ok(())
    }

    /// Applies each event of `events`, as [`apply`](Self::apply) does,
    /// until the stream ends. The stream is dropped when this returns. Go:
    /// `Fold`, which reads until the stream reports `Done`. A live stream
    /// keeps this waiting for its next event; dropping the future stops
    /// the wait.
    ///
    /// # Errors
    ///
    /// The first error: [`FoldError::Stream`] with the stream's, or
    /// [`FoldError::Reduce`] with the reducer's. The fold keeps the state
    /// and position of the last event reduced before it.
    pub async fn apply_stream<St, E>(&mut self, events: St) -> Result<(), FoldError<E, R::Error>>
    where
        St: Stream<Item = Result<StreamEvent, E>>,
    {
        let mut events = pin!(events);
        while let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await {
            let streamed = item.map_err(FoldError::Stream)?;
            self.apply(&streamed.event)?;
        }
        Ok(())
    }
}

impl<R> Clone for Fold<R>
where
    R: Reducer + Clone,
    R::State: Clone,
{
    fn clone(&self) -> Self {
        Self {
            reducer: self.reducer.clone(),
            state: self.state.clone(),
            position: self.position,
        }
    }
}

impl<R> fmt::Debug for Fold<R>
where
    R: Reducer + fmt::Debug,
    R::State: fmt::Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Fold")
            .field("reducer", &self.reducer)
            .field("state", &self.state)
            .field("position", &self.position)
            .finish()
    }
}
