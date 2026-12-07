//! The store traits of `gotoes`, implemented on the PostgreSQL store. Go:
//! the assertions `var _ gotoes.EventStore = (*Store)(nil)` and
//! `ConsistentSnapshotStore` (`store.go`), the historical half of
//! `QueryEvents` and `createHistoricalStream` (`store.go`), and
//! `AppendEventFromSnapshot` (`snapshot_append.go`) at commit d9c89c7.
//! The live half of `QueryEvents` is slice E5's: until the store has
//! `start`, a live query is refused as Go refuses one on a store that has
//! not been started.

use gotoes::{
    Clock, ConsistentSnapshotStore, Delivery, EventBatch, EventParams, EventStore, Filter, Payload,
    QueryOptions, Seq, SnapshotError, Start,
};

use super::Store;
use super::lifecycle::Serving;
use crate::live_stream::LiveStream;
use crate::ordered_reader::{OrderedReader, Selection};
use crate::query_stream::Refusal;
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

    /// A historical query reads as its stream is polled. A start at the
    /// latest event of a schema type reads each branch's boundary first,
    /// unless the read has `at_least`, which reads them at its first poll,
    /// after its check. A live query reads the shared reader's buffer, and
    /// the table below it; before `start` it is refused with
    /// [`Error::StoreNotStarted`], after `close` with
    /// [`Error::StoreClosed`], and once the reader has failed with its
    /// failure.
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
        match options.delivery {
            Delivery::Historical(_) => self.historical(filters, options).await,
            Delivery::Live => self.live(filters, options),
            _ => StoreStream::refused(Refusal::NotSupported("this delivery")),
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<gotoes::Event, Error> {
        self.read_event_by_seq(seq).await
    }

    /// Waits until `seq` has a row, looking at each 10 ms mark from the
    /// start (founder decision 61), for at most 5 s (Go's
    /// `waitForSequenceDeadline`, chosen, not measured), measured on the
    /// store's clock and checked after each look; after that, an
    /// [`Error::Read`] of kind `WaitTimeout`. Dropping the future stops
    /// the wait.
    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.wait_until_visible(seq).await.map_err(Error::Read)
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// A historical query's stream: its start resolved, and its
    /// boundaries read unless it has `at_least`. Go: the historical half of
    /// `QueryEvents` and `createHistoricalStream`.
    async fn historical(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
        let at_least = options.at_least_target();
        let options = options.resolve_time_start(self.parts.clock.now());
        let start = match crate::round_time::round_time_start(options.start) {
            Start::Now => return StoreStream::of_events(Vec::new()),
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
            boundaries: None,
        };
        if let (Start::LatestOfSchemaType(schema_type), None) = (&selection.start, at_least) {
            let resolved = self
                .latest_schema_boundaries(&selection.filters, schema_type, selection.to_seq)
                .await;
            match resolved {
                Ok(boundaries) => selection.boundaries = Some(boundaries),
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
    /// bound fixed now when its start needs one. Go: the live half of
    /// `QueryEvents`, `liveRefusal` and `createLiveStream`.
    fn live(&self, filters: Vec<Filter>, options: QueryOptions) -> StoreStream<S, C> {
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
            boundaries: None,
        };
        let table = OrderedReader::new(self.handle(), selection);
        StoreStream::live(LiveStream::new(reader, table, closed))
    }
}

impl<S, C> ConsistentSnapshotStore for Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Reads the events `filters` match as a historical query from the
    /// primary, up to the contiguous watermark, hands them to `build`, and
    /// appends the built event as [`add_event`](EventStore::add_event)
    /// does. If a gap marker takes the built event's sequence, the
    /// snapshot is read and `build` called again, at most 5 times. No lock
    /// is taken: an append may commit while `build` runs. Go:
    /// `AppendEventFromSnapshot`.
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
        self.snapshot_append(filters, build).await
    }
}
