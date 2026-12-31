//! Payloads and helpers the crate's tests share: quotes from carriers for
//! a delivery, as the Go repository's examples use. The memory store's
//! unit tests run on this store, compiled from its files with `#[path]`;
//! they reach the store through the fixture interface the memory store's
//! `fixture_tests.rs` names, so this file gives the same names, and gives
//! the store the constructors the tests call.

use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use gotoes::{
    Clock, EraseScope, EraserStore, Event, EventParams, EventSeqRef, EventStore, Filter, Payload,
    QueryOptions, Seq, StreamEvent, SystemClock,
};
use serde::Serialize;

use rusqlite::Connection;

use crate::store::MarkerSource;
use crate::{Error, OpenOptions, QueryStream, SqliteStore};

/// The store the shared test files run on.
pub(crate) type Store<C = SystemClock> = SqliteStore<C>;

/// The name of the store at the start of its `StartError` texts.
pub(crate) const STORE_PREFIX: &str = "sqlite";

/// What `Debug` writes for a store.
pub(crate) const STORE_DEBUG: &str = "SqliteStore { .. }";

/// An empty store in memory on the system clock.
pub(crate) fn empty_store() -> Store {
    SqliteStore::open_in_memory().expect("an empty store in memory")
}

/// The number of live streams registered with the store.
pub(crate) fn subscriber_count<C>(store: &Store<C>) -> usize {
    store.shared().subscribers().len()
}

/// Holds the database's lock until the guard is dropped, so that an
/// append or a read waits.
pub(crate) fn hold_store_lock<C>(store: &Store<C>) -> std::sync::MutexGuard<'_, Connection> {
    store.database()
}

/// One run of the erasure of expired events at `now`: how many it erased.
pub(crate) fn erase_expired<C>(store: &Store<C>, now: time::OffsetDateTime) -> u64 {
    crate::erasure::erase_expired_at(&mut store.database(), now).expect("a run")
}

impl SqliteStore {
    /// An empty store in memory on the system clock: the memory store's
    /// `MemoryStore::new`, which the shared tests call.
    pub(crate) fn new() -> Self {
        Self::open_in_memory().expect("an empty store in memory")
    }
}

impl<C: Clock> SqliteStore<C> {
    /// An empty store in memory on `clock`: `MemoryStore::with_clock`.
    pub(crate) fn with_clock(clock: C) -> Self {
        OpenOptions::new()
            .clock(clock)
            .open_in_memory()
            .expect("an empty store in memory")
    }
}

/// Sets the store's counter, the highest sequence given, to `highest`.
pub(crate) fn set_highest<C>(store: &SqliteStore<C>, highest: i64) {
    store
        .database()
        .execute(
            "UPDATE sequence_counter SET last_seq = ?1 WHERE only = 1",
            [highest],
        )
        .expect("the counter set");
}

/// The answer to `sql`, a query of one integer.
pub(crate) fn integer<C>(store: &SqliteStore<C>, sql: &str) -> i64 {
    store
        .database()
        .query_row(sql, [], |row| row.get(0))
        .expect("an integer")
}

/// A carrier's quote.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct QuoteReceived {
    pub(crate) carrier: String,
    pub(crate) price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A carrier's revised quote: the same fields under another schema type.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct QuoteRevised {
    pub(crate) carrier: String,
    pub(crate) price: String,
}

impl Payload for QuoteRevised {
    const SCHEMA_TYPE: &'static str = "quote_revised_v1";
}

/// A step of a delivery, which may name the event it accepts by its
/// position in the batch.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct DeliveryStep {
    pub(crate) note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) accepts: Option<EventSeqRef>,
}

impl Payload for DeliveryStep {
    const SCHEMA_TYPE: &'static str = "delivery_step_v1";
}

/// A quote from `carrier` at `price`.
pub(crate) fn quote_received(carrier: &str, price: &str) -> QuoteReceived {
    QuoteReceived {
        carrier: carrier.to_owned(),
        price: price.to_owned(),
    }
}

/// A quote from `carrier` with the ID `id`, for delivery `delivery-1` in
/// the namespace `quotes`.
pub(crate) fn quote(id: &str, carrier: &str) -> EventParams<QuoteReceived> {
    EventParams::new("delivery", "delivery-1", quote_received(carrier, "12.50"))
        .with_namespace("quotes")
        .with_id(id)
}

/// A step with `note`, accepting no event.
pub(crate) fn step(note: &str) -> DeliveryStep {
    DeliveryStep {
        note: note.to_owned(),
        accepts: None,
    }
}

/// A step with `note`, accepting the event at `position` of its batch.
pub(crate) fn accepting(note: &str, position: usize) -> DeliveryStep {
    DeliveryStep {
        note: note.to_owned(),
        accepts: Some(EventSeqRef::new(position)),
    }
}

/// The sequence `value`: the kit's, which the tests of several crates use.
pub(crate) use gotoes_testkit::seq;

/// Every event a historical read from the beginning returns. Go:
/// `collectMemoryEvents`.
pub(crate) fn all_events<C: Clock + 'static>(store: &Store<C>) -> Vec<Event> {
    store
        .read_events(&[], &QueryOptions::default())
        .expect("a historical read")
}

/// The IDs of `events`, in order.
pub(crate) fn ids(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .map(|event| event.metadata.id.clone())
        .collect()
}

/// The IDs of every event the store holds, expired or not, in sequence
/// order. Go: `StoredIDs` (`export_test.go`).
pub(crate) fn stored_ids<C>(store: &Store<C>) -> Vec<String> {
    let database = store.database();
    let mut statement = database
        .prepare("SELECT id FROM events ORDER BY seq")
        .expect("a statement");
    statement
        .query_map([], |row| row.get(0))
        .expect("the rows")
        .collect::<Result<_, _>>()
        .expect("the IDs")
}

/// The number of keys the store holds: one for each row, as the table's
/// keys are unique.
pub(crate) fn stored_keys<C>(store: &Store<C>) -> usize {
    usize::try_from(integer(store, "SELECT COUNT(*) FROM events")).expect("a count")
}

/// A store whose every marker is `marker`. Go: `NewWithSeqRefMarkers`
/// with a fixed source.
pub(crate) fn store_with_marker(marker: i64) -> Store {
    store_with_markers(move || Ok(marker))
}

/// An empty store in memory on the system clock that draws its markers
/// from `markers`. Go: `NewWithSeqRefMarkers`.
pub(crate) fn store_with_markers(
    markers: impl Fn() -> Result<i64, gotoes::DrawMarkerError> + Send + Sync + 'static,
) -> Store {
    let markers: Arc<MarkerSource> = Arc::new(markers);
    OpenOptions::new()
        .open_in_memory_with(markers)
        .expect("an empty store in memory")
}

/// The aggregate `owner`, `namespace`, `aggregate_type`, `aggregate_id`.
pub(crate) fn scope(
    owner: &str,
    namespace: &str,
    aggregate_type: &str,
    aggregate_id: &str,
) -> EraseScope {
    EraseScope::new(owner, namespace, aggregate_type, aggregate_id).expect("a scope")
}

/// A future polled once, for the memory store's futures, which complete
/// the first time they are polled. A future that is pending fails the
/// test.
pub(crate) trait Now: Future + Sized {
    fn now(self) -> Self::Output {
        let mut future = pin!(self);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("the store's future waited"),
        }
    }
}

impl<F: Future> Now for F {}

/// `stream` polled once: `Pending` when it is waiting.
pub(crate) fn ready<C: Clock>(
    stream: &mut QueryStream<C>,
) -> Poll<Option<Result<StreamEvent, Error>>> {
    Pin::new(stream).poll_next(&mut Context::from_waker(Waker::noop()))
}

/// The store's operations called from a test that does not run on a
/// runtime: each future completes the first time it is polled.
pub(crate) trait Blocking {
    fn add_event_now<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error>;
    fn add_batch_now<P: Payload + Send + 'static>(
        &self,
        events: impl IntoIterator<Item = EventParams<P>>,
    ) -> Result<Vec<Seq>, Error>;
    /// A historical read's events, or the stream's refusal.
    fn read_events(&self, filters: &[Filter], options: &QueryOptions) -> Result<Vec<Event>, Error>;
    fn event_by_seq_now(&self, seq: Seq) -> Result<Event, Error>;
    fn erase_now(&self, scope: &EraseScope) -> u64;
}

impl<C: Clock + 'static> Blocking for Store<C> {
    fn add_event_now<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.add_event(params).now()
    }

    fn add_batch_now<P: Payload + Send + 'static>(
        &self,
        events: impl IntoIterator<Item = EventParams<P>>,
    ) -> Result<Vec<Seq>, Error> {
        self.add_event_batch(events.into_iter().collect()).now()
    }

    fn read_events(&self, filters: &[Filter], options: &QueryOptions) -> Result<Vec<Event>, Error> {
        let mut stream = self.query_events(filters.to_vec(), options.clone()).now();
        let mut events = Vec::new();
        loop {
            match ready(&mut stream) {
                Poll::Ready(Some(item)) => events.push(item?.event),
                Poll::Ready(None) => return Ok(events),
                Poll::Pending => panic!("a historical stream waited"),
            }
        }
    }

    fn event_by_seq_now(&self, seq: Seq) -> Result<Event, Error> {
        self.event_by_seq(seq).now()
    }

    fn erase_now(&self, scope: &EraseScope) -> u64 {
        self.erase_aggregate_events(scope)
            .now()
            .expect("an erasure")
    }
}

/// How long a test waits for a stream's item that must come. Chosen, not
/// measured: a memory stream delivers in microseconds once the event is
/// appended, and a read still waiting after a second has failed. Go's
/// `deliveryDeadline` is 5 s, for PostgreSQL as well; at 5 s a broken
/// store that never delivers keeps the many live tests waiting past the
/// mutation gate's 20 s for the run.
pub(crate) const DEADLINE: std::time::Duration = std::time::Duration::from_secs(1);

/// The next item of `stream`, which must come within [`DEADLINE`].
pub(crate) async fn next<C: Clock>(stream: &mut QueryStream<C>) -> Result<StreamEvent, Error> {
    gotoes_testkit::next_within(stream, DEADLINE)
        .await
        .expect("the stream has not ended")
}

/// The sequences of the next `count` events of `stream`.
pub(crate) async fn next_seqs<C: Clock>(stream: &mut QueryStream<C>, count: usize) -> Vec<i64> {
    let mut seqs = Vec::with_capacity(count);
    while seqs.len() < count {
        let event = next(stream).await.expect("an event");
        seqs.push(event.event.metadata.seq.get());
    }
    seqs
}

/// The IDs of the next `count` events of `stream`.
pub(crate) async fn next_ids<C: Clock>(stream: &mut QueryStream<C>, count: usize) -> Vec<String> {
    let mut read = Vec::with_capacity(count);
    while read.len() < count {
        read.push(next(stream).await.expect("an event").event.metadata.id);
    }
    read
}

/// The sequences `from` to `to`, both included.
pub(crate) fn seqs(from: i64, to: i64) -> Vec<i64> {
    (from..=to).collect()
}

/// A live read from `start` of `filters`.
pub(crate) fn live_from<C: Clock + 'static>(
    store: &Store<C>,
    filters: Vec<Filter>,
    start: gotoes::Start,
) -> QueryStream<C> {
    let options = QueryOptions::default()
        .with_start(start)
        .with_delivery(gotoes::Delivery::Live);
    store.query_events(filters, options).now()
}

/// A started store on the system clock, which the test closes when it
/// drops the store's last handle or calls `close`.
pub(crate) fn started() -> Store {
    let store = Store::new();
    store.start().expect("started");
    store
}

/// Go's `orderingParams`: an event of aggregate `aggregate_id` with the ID
/// `id`, under the owner and namespace `ordering`.
pub(crate) fn ordering(id: &str, aggregate_id: &str) -> EventParams<QuoteReceived> {
    EventParams::new("contract", aggregate_id, quote_received(id, "1"))
        .with_owner("ordering")
        .with_namespace("ordering")
        .with_id(id)
}
