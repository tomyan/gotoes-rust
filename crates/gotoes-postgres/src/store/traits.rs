//! The store traits of `gotoes`, implemented on the PostgreSQL store. Go:
//! the assertions `var _ gotoes.EventStore = (*Store)(nil)` and
//! `ConsistentSnapshotStore` (`store.go`), the historical half of
//! `QueryEvents` and `createHistoricalStream` (`store.go`), and
//! `AppendEventFromSnapshot` (`snapshot_append.go`) at commit d9c89c7,
//! and the live half of `QueryEvents` and `createLiveStream` (slice E5): a
//! live query is refused before `start`, as Go refuses one on a store
//! that has not been started, and after `close`.

use gotoes::{
    Clock, ConsistentSnapshotStore, Delivery, EraseScope, EraserStore, EventBatch, EventParams,
    EventStore, Filter, Payload, QueryOptions, Seq, SnapshotError, Start,
};

use super::Store;
use super::lifecycle::Serving;
use crate::error::primary::Purpose;
use crate::live_stream::LiveStream;
use crate::ordered_reader::{Boundary, OrderedReader, Selection};
use crate::store_stream::Refusal;
use crate::{ConnectionSource, Error, StoreStream};

impl<S, C> EventStore for Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    type Error = Error;
    type EventStream = StoreStream<S, C>;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Error>
    where
        P: Payload + Send + 'static,
    {
        Self::add_event(self, params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        Self::add_event_batch(self, batch).await
    }

    /// As [`PostgresStore`](crate::PostgresStore)'s.
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
        match options.delivery {
            Delivery::Historical(read) => {
                let purpose = if read.from_primary {
                    Purpose::PrimaryRead
                } else {
                    Purpose::Query
                };
                if let Err(refused) = self.refuse_while_down(purpose) {
                    return StoreStream::refused(Refusal::PrimaryUnavailable(refused));
                }
                self.historical(filters, options).await
            }
            Delivery::Live => self.live(filters, options).await,
            _ => StoreStream::refused(Refusal::NotSupported("this delivery")),
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<gotoes::Event, Error> {
        self.refuse_while_down(Purpose::PrimaryRead)?;
        self.read_event_by_seq(seq).await
    }

    /// As [`PostgresStore`](crate::PostgresStore)'s.
    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.refuse_while_down(Purpose::Wait(seq))?;
        self.wait_until_visible(seq).await.map_err(Error::Read)
    }
}

impl<S, C> EraserStore for Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// As [`PostgresStore`](crate::PostgresStore)'s: refused while the
    /// primary is down, before anything is sent, as Go's
    /// `refuseWriteIfReadOnly`; otherwise the erasure of
    /// [`Store::erase_aggregate_events`].
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
        self.refuse_while_down(Purpose::Write("EraseAggregateEvents"))?;
        Ok(Self::erase_aggregate_events(self, scope).await?)
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// A historical query's stream: its start resolved, and its
    /// boundary read unless it has `at_least`. Go: the historical half of
    /// `QueryEvents` and `createHistoricalStream`.
    async fn historical(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
        let at_least = options.at_least_target();
        let options = options.resolve_time_start(self.parts.clock.now());
        let start = match crate::round_time::round_time_start(options.start) {
            Start::Now => {
                // The start section 7's frame gives a `Now` stream: the
                // highest sequence assigned, though the read yields nothing.
                return match self.highest_assigned().await {
                    Ok(highest) => StoreStream::of_now(highest),
                    Err(error) => StoreStream::refused(Refusal::Read(error)),
                };
            }
            start @ (Start::Beginning
            | Start::AfterSeq(_)
            | Start::Time(_)
            | Start::LatestOfSchemaType(_)
            | Start::LatestN(_)) => start,
            _ => return StoreStream::refused(Refusal::NotSupported("this start")),
        };
        let mut selection = Selection {
            filters,
            start,
            to_seq: options.to_seq,
            at_least,
            boundary: None,
            limit: options.limit,
        };
        if let (Start::LatestOfSchemaType(schema_type), None) = (&selection.start, at_least) {
            let resolved = self
                .latest_schema_boundary(&selection.filters, schema_type, selection.to_seq)
                .await;
            match resolved {
                Ok(boundary) => selection.boundary = Some(Boundary(boundary)),
                Err(error) => return StoreStream::refused(Refusal::Read(error)),
            }
        }
        StoreStream::reading(OrderedReader::new(self.handle(), selection))
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// A live query's stream, its time start resolved and rounded, its
    /// bound fixed when the future completes when its start needs one. Go:
    /// the live half of `QueryEvents`, `liveRefusal` and
    /// `createLiveStream`.
    async fn live(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
        let (reader, closed) = match self.serving() {
            Serving::NotStarted => return StoreStream::refused(Refusal::NotStarted),
            Serving::Closed => return StoreStream::refused(Refusal::Closed),
            Serving::Reader(reader, closed) => (reader, closed),
        };
        if let Some(failure) = reader.failed() {
            return StoreStream::refused(Refusal::Read(failure));
        }
        let options = options.resolve_time_start(self.parts.clock.now());
        let start = crate::round_time::round_time_start(options.start);
        let (Start::Beginning
        | Start::AfterSeq(_)
        | Start::Time(_)
        | Start::Now
        | Start::LatestOfSchemaType(_)
        | Start::LatestN(_)) = start
        else {
            return StoreStream::refused(Refusal::NotSupported("this start"));
        };
        let selection = Selection {
            filters,
            start,
            to_seq: options.to_seq,
            at_least: None,
            boundary: None,
            limit: options.limit,
        };
        let bound = match self.open_bound(&reader, &selection.start).await {
            Ok(bound) => bound,
            Err(error) => return StoreStream::refused(Refusal::Read(error)),
        };
        let table = OrderedReader::new(self.handle(), selection);
        StoreStream::live(LiveStream::new(reader, table, closed, bound))
    }
}

impl<S, C> ConsistentSnapshotStore for Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// As [`PostgresStore`](crate::PostgresStore)'s.
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        build: B,
    ) -> Result<Seq, SnapshotError<Error, E>>
    where
        B: FnMut(StoreStream<S, C>) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        self.refuse_while_down(Purpose::Write("AppendEventFromSnapshot"))
            .map_err(|refused| SnapshotError::Store(refused.into()))?;
        self.snapshot_append(filters, build).await
    }
}
