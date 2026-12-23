//! Uses the crate as an application and a store crate do: only through
//! its public items, here the store traits, the batch, the stream's items,
//! the erase scope, the clock and the error back-off. Every field and
//! every error variant is named, so that none can stop being public, or
//! change shape, unnoticed.

use std::collections::VecDeque;
use std::fmt;
use std::num::NonZeroU32;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    BackoffError, BackoffOptions, BatchContext, Clock, ConsistentSnapshotStore, DrawMarkerError,
    EraseScope, EraseScopeError, EraserStore, ErrorBackoff, Event, EventBatch, EventMetadata,
    EventParams, EventStore, Filter, HealthReporter, Payload, QueryOptions, QueryStart, Seq,
    SnapshotError, StoreError, StoreErrorKind, StreamEvent, StreamPosition, StreamState,
    SystemClock,
};
use serde::Serialize;
use serde_json::value::RawValue;

#[derive(Serialize)]
struct QuoteReceived {
    carrier: String,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(price: &str) -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        carrier: "acme".to_owned(),
        price: price.to_owned(),
    };
    EventParams::new("delivery", "delivery-1", payload).with_namespace("quotes")
}

/// The error of a store in another crate.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CarrierStoreError(StoreErrorKind);

impl fmt::Display for CarrierStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "carrier store: {}", self.0)
    }
}

impl std::error::Error for CarrierStoreError {}

impl StoreError for CarrierStoreError {
    fn kind(&self) -> StoreErrorKind {
        self.0
    }
}

/// Any failure inside the store, as its error.
fn other<T>(_: T) -> CarrierStoreError {
    CarrierStoreError(StoreErrorKind::Other)
}

struct Items(VecDeque<Result<StreamEvent, CarrierStoreError>>);

impl Stream for Items {
    type Item = Result<StreamEvent, CarrierStoreError>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.pop_front())
    }
}

/// A store in another crate with no live queries: its stream reports no
/// start.
impl QueryStart for Items {
    type Error = CarrierStoreError;

    async fn start_after(&mut self) -> Result<Option<Seq>, CarrierStoreError> {
        Err(CarrierStoreError(StoreErrorKind::NotSupported))
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, CarrierStoreError> {
        Err(CarrierStoreError(StoreErrorKind::NotSupported))
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, CarrierStoreError> {
        Err(CarrierStoreError(StoreErrorKind::NotSupported))
    }
}

/// The start a live query of `store` reports, through the bound
/// `EventStore` puts on its stream.
async fn query_start<S: EventStore>(store: &S) -> Result<Option<Seq>, S::Error> {
    let live = QueryOptions::default().with_delivery(gotoes::Delivery::Live);
    let mut stream = store.query_events(Vec::new(), live).await;
    let refused = stream.start_time().await.err();
    assert_eq!(
        refused.map(|error| error.kind()),
        Some(StoreErrorKind::NotSupported)
    );
    stream.start_after().await
}

/// A store in another crate, with a clock it is given.
struct CarrierStore<C> {
    clock: C,
    events: Mutex<Vec<Event>>,
}

impl<C: Clock> EventStore for CarrierStore<C> {
    type Error = CarrierStoreError;
    type EventStream = Items;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, CarrierStoreError>
    where
        P: Payload + Send + 'static,
    {
        let seqs = self.add_event_batch(EventBatch::from(params)).await?;
        seqs.first()
            .copied()
            .ok_or(CarrierStoreError(StoreErrorKind::Other))
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, CarrierStoreError> {
        let now = self.clock.now();
        let mut context = BatchContext::new("team:demo", now, gotoes::random_seq_ref_marker);
        let prepared = batch
            .prepare(&mut context)
            .collect::<Result<Vec<_>, _>>()
            .map_err(other)?;
        let mut events = self.events.lock().map_err(other)?;
        let mut seqs = Vec::new();
        for event in prepared {
            let count = i64::try_from(events.len()).map_err(other)?;
            let seq = Seq::try_from(count + 1).map_err(other)?;
            let metadata = EventMetadata::new(seq, event.key, now, event.schema_type)
                .with_origin(event.origin);
            let data = RawValue::from_string(event.data).map_err(other)?;
            events.push(Event { metadata, data });
            seqs.push(seq);
        }
        Ok(seqs)
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> Items {
        let events = self
            .events
            .lock()
            .map(|events| events.clone())
            .unwrap_or_default();
        Items(
            events
                .into_iter()
                .map(|event| {
                    let position = StreamPosition {
                        seq: Some(event.metadata.seq),
                        timestamp: Some(event.metadata.created),
                    };
                    let mut state = StreamState::default();
                    state.online = false;
                    state.queued = 0;
                    state.position = position;
                    Ok(StreamEvent { event, state })
                })
                .collect(),
        )
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, CarrierStoreError> {
        let events = self.events.lock().map_err(other)?;
        let found = events
            .iter()
            .find(|event| event.metadata.seq == seq)
            .cloned();
        found.ok_or(CarrierStoreError(StoreErrorKind::EventNotFound))
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), CarrierStoreError> {
        self.event_by_seq(seq).await.map(|_| ())
    }
}

impl<C: Clock> ConsistentSnapshotStore for CarrierStore<C> {
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<CarrierStoreError, E>>
    where
        B: FnMut(Items) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let snapshot = self.query_events(filters, QueryOptions::default()).await;
        let params = build(snapshot).await.map_err(SnapshotError::Build)?;
        self.add_event(params).await.map_err(SnapshotError::Store)
    }
}

impl<C: Clock> EraserStore for CarrierStore<C> {
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, CarrierStoreError> {
        let mut events = self.events.lock().map_err(other)?;
        let before = events.len();
        events.retain(|event| event.metadata.aggregate_id != scope.aggregate_id());
        u64::try_from(before - events.len()).map_err(other)
    }
}

impl<C: Clock> HealthReporter for CarrierStore<C> {
    fn health(&self) -> gotoes::Health {
        gotoes::Health::new(gotoes::HealthState::Ok, Vec::new(), self.clock.now())
    }
}

fn store() -> Arc<CarrierStore<SystemClock>> {
    Arc::new(CarrierStore {
        clock: SystemClock,
        events: Mutex::new(Vec::new()),
    })
}

/// How long a read of a stream here may take: the stand-in's streams are
/// ready when polled, and the back-off's first retry is due in 1 ms.
/// Chosen, not measured, as the 2 s this file waited for the back-off's
/// first item.
const WITHIN: Duration = Duration::from_secs(2);

/// The next item of `stream`, within [`WITHIN`].
async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    gotoes_testkit::next_within(stream, WITHIN).await
}

#[tokio::test]
async fn given_a_store_in_another_crate_then_it_appends_reads_and_queries_through_the_traits() {
    let store = store();
    let first = tokio::spawn({
        let store = Arc::clone(&store);
        async move { store.add_event(quote("12.50")).await }
    });
    let first = first.await.unwrap().unwrap();
    let batch: EventBatch = [quote("9.99"), quote("11.00")].into_iter().collect();
    assert_eq!(store.add_event_batch(batch).await.unwrap().len(), 2);
    store.wait_for_sequence(first).await.unwrap();

    let mut stream = store
        .query_events(vec![Filter::default()], QueryOptions::default())
        .await;
    let StreamEvent { event, state } = next(&mut stream).await.unwrap().unwrap();

    assert_eq!(event.metadata.seq, first);
    let StreamState {
        online,
        queued,
        position,
        ..
    } = state;
    assert!(!online);
    assert_eq!(queued, 0);
    let StreamPosition { seq, timestamp } = position;
    assert_eq!(seq, Some(first));
    assert_eq!(timestamp, Some(event.metadata.created));
    let reporter: Arc<dyn HealthReporter> = store.clone();
    let state = std::thread::spawn(move || reporter.health().state)
        .join()
        .unwrap();
    assert_eq!(state, gotoes::HealthState::Ok);
    let refused = query_start(&*store).await.unwrap_err();
    assert_eq!(refused.kind(), StoreErrorKind::NotSupported);
}

#[tokio::test]
async fn given_a_store_in_another_crate_then_it_appends_from_a_snapshot_and_erases_an_aggregate() {
    let store = store();
    store.add_event(quote("12.50")).await.unwrap();

    let built = store
        .append_event_from_snapshot(vec![Filter::default()], |mut snapshot| async move {
            let first = next(&mut snapshot).await;
            Ok::<_, CarrierStoreError>(quote(if first.is_some() { "read" } else { "empty" }))
        })
        .await;
    let refused = store
        .append_event_from_snapshot(vec![Filter::default()], |_| async {
            Err::<EventParams<QuoteReceived>, _>(CarrierStoreError(StoreErrorKind::NotSupported))
        })
        .await;
    let scope = EraseScope::new("team:demo", "quotes", "delivery", "delivery-1").unwrap();
    let erased = store.erase_aggregate_events(&scope).await;

    assert_eq!(built, Ok(Seq::try_from(2).unwrap()));
    match refused {
        Err(SnapshotError::Build(error)) => assert_eq!(error.kind(), StoreErrorKind::NotSupported),
        Err(SnapshotError::Store(error)) => panic!("the store refused: {error}"),
        Ok(seq) => panic!("appended at {seq}"),
    }
    assert_eq!(erased, Ok(2));
}

#[test]
fn given_an_erase_scope_then_each_refusal_is_named() {
    let named = |refusal: EraseScopeError| match refusal {
        EraseScopeError::Owner => "owner",
        EraseScopeError::Namespace => "namespace",
        EraseScopeError::AggregateType => "aggregate type",
        EraseScopeError::AggregateId => "aggregate ID",
        _ => "a refusal this test does not name",
    };

    assert_eq!(
        named(EraseScope::new("", "q", "d", "1").unwrap_err()),
        "owner"
    );
    assert_eq!(
        named(EraseScope::new("o", "q", "d", "").unwrap_err()),
        "aggregate ID"
    );
}

#[tokio::test]
async fn given_a_failing_stream_then_the_back_off_passes_on_its_errors_and_gives_up() {
    let failing = Items(
        (0..3)
            .map(|_| Err(CarrierStoreError(StoreErrorKind::Other)))
            .collect(),
    );
    let options = BackoffOptions::default()
        .with_initial_backoff(Duration::from_millis(1))
        .unwrap()
        .with_max_error_retries(NonZeroU32::new(1).unwrap());
    let mut stream = ErrorBackoff::new(failing, SystemClock, options);

    let first = next(&mut stream).await;
    let second = next(&mut stream).await;

    match first {
        Some(Err(BackoffError::Stream(error))) => assert_eq!(error.0, StoreErrorKind::Other),
        Some(Err(BackoffError::RetriesExceeded)) => panic!("gave up at once"),
        Some(Err(_)) => panic!("an error this test does not name"),
        Some(Ok(_)) | None => panic!("not an error"),
    }
    assert!(matches!(second, Some(Err(BackoffError::RetriesExceeded))));
    assert!(next(&mut stream).await.is_none());
}

#[test]
fn given_a_draw_failure_then_it_is_still_the_crates() {
    let _: fn() -> Result<i64, DrawMarkerError> = gotoes::random_seq_ref_marker;
}
