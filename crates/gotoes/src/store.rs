//! The store traits every store implements and every consumer of a store
//! is written against. Go: `EventStore`, `ConsistentSnapshotStore`,
//! `SnapshotEventBuilder` and `EraserStore` of `gotoes.go`.
//!
//! Each method that waits is declared to return
//! `impl Future<Output = ...> + Send`, so that the future of every
//! implementation can be spawned on another task. An implementation
//! writes the method as `async fn`, and the compiler refuses one whose
//! future is not `Send`. Go's `ctx` has no parameter: dropping the future
//! cancels the call, and a caller that wants a deadline wraps the future
//! in `tokio::time::timeout`.
//!
//! The traits are not dyn-compatible: their methods return `impl Future`,
//! and some are generic over the payload type. Code that takes a store is
//! generic over it.

pub mod expired_erasure;
pub mod query_rules;
mod snapshot_error;

#[cfg(test)]
mod tests;

use std::future::Future;

use futures_core::Stream;

use crate::{
    EraseScope, Event, EventBatch, EventParams, Filter, Payload, QueryOptions, QueryStart, Seq,
    StoreError, StreamEvent,
};
pub use snapshot_error::SnapshotError;

/// A store of events: append, query, read one event, and wait for a
/// sequence. Go: `gotoes.EventStore`, whose implementations "must be
/// thread-safe": here `Send + Sync`, which the futures also need, since
/// each borrows the store.
///
/// # Examples
///
/// Code written against any store: append a carrier's quote and wait
/// until queries see it.
///
/// ```
/// use gotoes::{EventParams, EventStore, Payload, Seq};
/// use serde::Serialize;
///
/// #[derive(Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// async fn record_quote<S: EventStore>(store: &S, price: &str) -> Result<Seq, S::Error> {
///     let quote = QuoteReceived { carrier: "acme".to_owned(), price: price.to_owned() };
///     let seq = store
///         .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///         .await?;
///     store.wait_for_sequence(seq).await?;
///     Ok(seq)
/// }
/// ```
pub trait EventStore: Send + Sync {
    /// The store's error.
    type Error: StoreError + Send + Sync + 'static;

    /// The stream [`query_events`](Self::query_events) gives: an event
    /// with its state, or an error, for each item, and `None` once the
    /// stream has ended (Go's `StreamState.Done`). As in Go, an error does
    /// not end the stream. Dropping it releases what it holds (Go's
    /// `Close`). It does not borrow the store. Every query's stream
    /// reports where it starts and its window ([`QueryStart`]).
    type EventStream: Stream<Item = Result<StreamEvent, Self::Error>>
        + QueryStart<Error = Self::Error>
        + Send
        + 'static;

    /// Appends one event and returns its sequence. Go: `AddEvent`.
    fn add_event<P>(
        &self,
        params: EventParams<P>,
    ) -> impl Future<Output = Result<Seq, Self::Error>> + Send
    where
        P: Payload + Send + 'static;

    /// Appends the events of `batch` atomically, in order, and returns
    /// their sequences in the same order. Go: `AddEventBatch`.
    fn add_event_batch(
        &self,
        batch: EventBatch,
    ) -> impl Future<Output = Result<Vec<Seq>, Self::Error>> + Send;

    /// The events matching any of `filters`, as `options` asks. What Go
    /// fixes when `QueryEvents` is called is fixed when this future
    /// completes. The result is always a stream: a refusal of the query is
    /// its first item. Go: `QueryEvents`.
    fn query_events(
        &self,
        filters: Vec<Filter>,
        options: QueryOptions,
    ) -> impl Future<Output = Self::EventStream> + Send;

    /// The visible event with sequence `seq`. Go: `GetEventBySeq`.
    fn event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, Self::Error>> + Send;

    /// Waits until `seq` is visible to queries. How long it waits is the
    /// store's, and each store states its deadline. Go:
    /// `WaitForSequence`.
    fn wait_for_sequence(&self, seq: Seq) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

/// A store that appends an event built from a snapshot of the events
/// matching some filters. Go: `ConsistentSnapshotStore`.
///
/// The snapshot holds every matching event up to the store's contiguous
/// watermark. Other appends are not held off while the builder runs: an
/// event appended then can take a sequence below the built event's, so
/// the built event must state what it covers.
pub trait ConsistentSnapshotStore: EventStore {
    /// Reads the snapshot of the events matching any of `filters`, calls
    /// `build` with it, and appends the event `build` returns. Go:
    /// `AppendEventFromSnapshot` with a `SnapshotEventBuilder`.
    ///
    /// A store may call `build` more than once, each time with a new
    /// snapshot: Go's PostgreSQL store does when a gap marker takes the
    /// built event's sequence. `build` reads the stream it is given before
    /// its future completes, keeps nothing of it, and does not call the
    /// store that called it.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Build`] with the builder's error, unchanged, or
    /// [`SnapshotError::Store`] with the store's.
    fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        build: B,
    ) -> impl Future<Output = Result<Seq, SnapshotError<Self::Error, E>>> + Send
    where
        B: FnMut(Self::EventStream) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send;
}

/// A store that erases the events of an aggregate. Go: `EraserStore`,
/// kept apart from [`EventStore`] so that a type offering only that, such
/// as an authorising client, never offers erasure.
pub trait EraserStore: EventStore {
    /// Deletes every event of the aggregate `scope` names, facts and
    /// derived events alike, with no schema filter, and returns how many
    /// it deleted. The idempotency keys of the deleted events go with
    /// them, so an erased event's ID can be appended again. Erasure
    /// removes stored data only: deliveries already made to live streams
    /// are not recalled, and nothing is sent for the erasure itself. Go:
    /// `EraseAggregateEvents`.
    fn erase_aggregate_events(
        &self,
        scope: &EraseScope,
    ) -> impl Future<Output = Result<u64, Self::Error>> + Send;
}
