//! The store traits of the `gotoes` crate, implemented over the protocol
//! (`PROTOCOL.md` section 1): `EventStore`, and `ConsistentSnapshotStore`
//! as a query and an append. `EraserStore` has no route in version 1, and
//! is not implemented.

use std::collections::VecDeque;
use std::future::Future;

use gotoes::{
    ConsistentSnapshotStore, Delivery, Event, EventBatch, EventParams, EventStore, Filter,
    HistoricalRead, Payload, QueryOptions, Seq, SnapshotError,
};

use crate::stream::next;
use crate::{Client, Error, QueryStream, RetryStrategy};

impl EventStore for Client {
    type Error = Error;
    type EventStream = QueryStream;

    /// Appends one event and returns its sequence: `POST /v1/events`
    /// (section 4).
    ///
    /// The event is prepared as every store prepares one
    /// ([`gotoes::PreparedEvent::prepare`], at position 0), so what a
    /// store refuses is refused before anything is sent. An event without
    /// an ID is given a ULID made from the client's clock. `params.origin`
    /// is not sent: the server sets the origin (sections 3 and 4).
    ///
    /// # Errors
    ///
    /// [`Error::Prepare`] for an event a store refuses; [`Error::Encode`]
    /// for an erasure time RFC 3339 cannot write; [`Error::Refused`] with
    /// kind `event_already_exists` and the stored sequence when the
    /// event's key holds the same event, except when the client made the
    /// event's ID and an earlier attempt of this call stored it, which is
    /// success; [`Error::Refused`] with kind `idempotency_conflict` when
    /// the key holds another event; and the errors every request can
    /// have.
    fn add_event<P>(
        &self,
        params: EventParams<P>,
    ) -> impl Future<Output = Result<Seq, Error>> + Send
    where
        P: Payload + Send + 'static,
    {
        self.append_event(params)
    }

    /// Appends the events of `batch` atomically, in order, and returns
    /// their sequences in the same order: `POST /v1/events/batch`
    /// (section 5).
    ///
    /// The batch is prepared as every store prepares one
    /// ([`EventBatch::prepare`]), each event's references written as its
    /// `seq_refs`, before the future is made. It is sent again only when
    /// no connection was made ([`Client`], "Retries").
    ///
    /// # Errors
    ///
    /// [`Error::Prepare`] for the first event a store refuses, before
    /// anything is sent; [`Error::Refused`] for a refusal of the batch,
    /// with the event's position where the kind has one;
    /// [`Error::Response`] when the response holds another number of
    /// sequences than the batch has events; and the errors every request
    /// can have.
    fn add_event_batch(
        &self,
        batch: EventBatch,
    ) -> impl Future<Output = Result<Vec<Seq>, Error>> + Send {
        self.append_events(batch)
    }

    /// The events matching any of `filters`, as `options` asks: a
    /// historical query, `POST /v1/events/query` (section 6), or a live
    /// stream, `GET /v1/events/stream` (section 7).
    ///
    /// The future completes once the server has the query: for a
    /// historical query when the response's status, headers and start line
    /// are read, for a live stream when its first frame (the start frame) is read,
    /// so that a stream from [`Start::Now`](gotoes::Start::Now) delivers
    /// every event appended after the future completes. A query the
    /// protocol cannot carry, and a refusal of the query, are the stream's
    /// one item. A live stream reconnects after its connection closes, as
    /// section 7 says ([`QueryStream`]).
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
        self.query_events_with(filters, options, RetryStrategy::default())
            .await
    }

    /// The visible event with sequence `seq`: `GET /v1/events/{seq}`
    /// (section 9).
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] with kind `event_not_found` when no visible
    /// event has that sequence; [`Error::Response`] when the event's
    /// sequence is not `seq`, is above 2^53 − 1, or the body is not an
    /// event object; and the errors every request can have.
    fn event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, Error>> + Send {
        self.read_event(seq)
    }

    /// Waits until `seq` is visible to queries, or until the server's
    /// wait passes: `GET /v1/events/wait/{seq}` (section 9), asking for
    /// [`Settings::wait_timeout`](crate::Settings::wait_timeout), which
    /// the server caps.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] with kind `wait_timeout` when the wait passed
    /// first, and the errors every request can have.
    fn wait_for_sequence(&self, seq: Seq) -> impl Future<Output = Result<(), Error>> + Send {
        self.wait_for(seq)
    }
}

impl ConsistentSnapshotStore for Client {
    /// Reads every event matching any of `filters` with a historical
    /// query from the primary, calls `build` once with them, and appends
    /// the event it returns as [`add_event`](EventStore::add_event)
    /// does (`PROTOCOL.md` section 1).
    ///
    /// The snapshot is read whole before `build` is called, as Go's
    /// PostgreSQL store reads it; the server's append handles a gap marker
    /// that takes the event's sequence, so `build` is not called again.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Store`] with the error that ended the snapshot's
    /// read, in which case `build` is not called, or with the append's
    /// error; [`SnapshotError::Build`] with the builder's error.
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<Error, E>>
    where
        B: FnMut(QueryStream) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let from_primary = HistoricalRead::default().with_from_primary(true);
        let options = QueryOptions::default().with_delivery(Delivery::Historical(from_primary));
        let retry = RetryStrategy::default();
        let mut snapshot = QueryStream::open(self, &filters, &options, retry).await;
        let mut events = VecDeque::new();
        while let Some(item) = next(&mut snapshot).await {
            events.push_back(item.map_err(SnapshotError::Store)?);
        }
        let params = build(QueryStream::read(events))
            .await
            .map_err(SnapshotError::Build)?;
        self.append_event(params)
            .await
            .map_err(SnapshotError::Store)
    }
}
