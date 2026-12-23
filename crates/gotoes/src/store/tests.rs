//! Tests of what the store traits fix: their methods, the `Send` futures
//! that can be spawned on another task, the stream a query gives, the
//! snapshot builder a store may call more than once, and the erase scope.
//! No store is in this crate; a small store over a vector stands in for
//! one, as Go's `periodic/lease_test.go` and `authorise/client_test.go`
//! assert their types against the interfaces at compile time.

use std::collections::VecDeque;
use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use futures_core::Stream;
use serde::Serialize;
use serde_json::value::RawValue;
use time::OffsetDateTime;
use time::macros::datetime;

use super::{ConsistentSnapshotStore, EraserStore, EventStore, SnapshotError};
use crate::{
    BatchContext, EraseScope, Event, EventBatch, EventMetadata, EventParams, Filter,
    MIN_SEQ_REF_MARKER, Payload, QueryOptions, QueryStart, Seq, StoreError, StoreErrorKind,
    StreamEvent, StreamPosition, StreamState,
};

const NOW: OffsetDateTime = datetime!(2026-12-05 10:15 UTC);

#[derive(Debug, Clone, PartialEq, Serialize)]
struct QuoteReceived {
    carrier: String,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(carrier: &str, price: &str) -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        carrier: carrier.to_owned(),
        price: price.to_owned(),
    };
    EventParams::new("delivery", "delivery-1", payload).with_namespace("quotes")
}

/// The error of [`QuoteStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct QuoteStoreError {
    kind: StoreErrorKind,
    existing: Option<Seq>,
}

impl QuoteStoreError {
    fn other() -> Self {
        Self {
            kind: StoreErrorKind::Other,
            existing: None,
        }
    }
}

impl fmt::Display for QuoteStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "quote store: {}", self.kind)
    }
}

impl std::error::Error for QuoteStoreError {}

impl StoreError for QuoteStoreError {
    fn kind(&self) -> StoreErrorKind {
        self.kind
    }

    fn existing_seq(&self) -> Option<Seq> {
        self.existing
    }
}

/// A stream over items read when the query was made.
struct Items(VecDeque<Result<StreamEvent, QuoteStoreError>>);

impl Stream for Items {
    type Item = Result<StreamEvent, QuoteStoreError>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.pop_front())
    }
}

/// The stream of a store with no live queries: no start to report.
impl QueryStart for Items {
    type Error = QuoteStoreError;

    async fn start_after(&mut self) -> Result<Option<Seq>, QuoteStoreError> {
        Err(QuoteStoreError {
            kind: StoreErrorKind::NotSupported,
            existing: None,
        })
    }

    async fn window(&mut self) -> Result<Option<crate::StartWindow>, QuoteStoreError> {
        Err(QuoteStoreError {
            kind: StoreErrorKind::NotSupported,
            existing: None,
        })
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, QuoteStoreError> {
        Err(QuoteStoreError {
            kind: StoreErrorKind::NotSupported,
            existing: None,
        })
    }
}

/// A store over a vector: enough of one to show the traits' bounds hold.
#[derive(Default)]
struct QuoteStore {
    events: Mutex<Vec<Event>>,
    /// How many snapshot builds before one whose event is appended: a
    /// stand-in for Go's PostgreSQL store losing the built event's
    /// sequence to a gap marker.
    lost_sequences: Mutex<usize>,
}

impl QuoteStore {
    fn snapshot(&self) -> Items {
        let events = self.events.lock().unwrap().clone();
        Items(
            events
                .into_iter()
                .map(|event| Ok(delivered(event)))
                .collect(),
        )
    }
}

fn delivered(event: Event) -> StreamEvent {
    let position = StreamPosition::default().with_seq(event.metadata.seq);
    StreamEvent {
        event,
        state: StreamState::default().with_position(position),
    }
}

// Go: TestEventStore_GivenThePublicInterface_WhenInspected_ThenExposesOnlyAppendReadAndWaitMethods
// (strict_event_sourcing_test.go). This implementation writes exactly the
// five methods; it would not compile if the trait required another, or
// lacked one of these.
impl EventStore for QuoteStore {
    type Error = QuoteStoreError;
    type EventStream = Items;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, QuoteStoreError>
    where
        P: Payload + Send + 'static,
    {
        let seqs = self.add_event_batch(EventBatch::from(params)).await?;
        seqs.first().copied().ok_or_else(QuoteStoreError::other)
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, QuoteStoreError> {
        let mut draws = 0;
        let mut context = BatchContext::new("team:demo", NOW, || {
            draws += 1;
            Ok::<_, crate::DrawMarkerError>(MIN_SEQ_REF_MARKER + draws)
        });
        let prepared = batch
            .prepare(&mut context)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| QuoteStoreError::other())?;
        let mut events = self.events.lock().unwrap();
        let mut seqs = Vec::new();
        for event in prepared {
            let seq = Seq::try_from(i64::try_from(events.len()).unwrap() + 1).unwrap();
            let metadata = EventMetadata::new(seq, event.key, NOW, event.schema_type)
                .with_origin(event.origin);
            let data = RawValue::from_string(event.data).unwrap();
            events.push(Event { metadata, data });
            seqs.push(seq);
        }
        Ok(seqs)
    }

    async fn query_events(&self, filters: Vec<Filter>, _: QueryOptions) -> Items {
        let mut items = self.snapshot();
        items.0.retain(|item| {
            item.as_ref()
                .is_ok_and(|e| filters.iter().any(|f| f.matches(&e.event.metadata)))
        });
        items
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, QuoteStoreError> {
        let events = self.events.lock().unwrap();
        let found = events.iter().find(|event| event.metadata.seq == seq);
        found.cloned().ok_or(QuoteStoreError {
            kind: StoreErrorKind::EventNotFound,
            existing: None,
        })
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), QuoteStoreError> {
        self.event_by_seq(seq).await.map(|_| ())
    }
}

impl ConsistentSnapshotStore for QuoteStore {
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        _: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<QuoteStoreError, E>>
    where
        B: FnMut(Items) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        loop {
            let params = build(self.snapshot()).await.map_err(SnapshotError::Build)?;
            let lost = {
                let mut lost = self.lost_sequences.lock().unwrap();
                let was = *lost;
                *lost = lost.saturating_sub(1);
                was > 0
            };
            if !lost {
                return self.add_event(params).await.map_err(SnapshotError::Store);
            }
        }
    }
}

impl EraserStore for QuoteStore {
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, QuoteStoreError> {
        let mut events = self.events.lock().unwrap();
        let before = events.len();
        events.retain(|event| {
            let metadata = &event.metadata;
            (
                metadata.owner.as_str(),
                metadata.namespace.as_str(),
                metadata.aggregate_type.as_str(),
                metadata.aggregate_id.as_str(),
            ) != (
                scope.owner(),
                scope.namespace(),
                scope.aggregate_type(),
                scope.aggregate_id(),
            )
        });
        Ok(u64::try_from(before - events.len()).unwrap())
    }
}

/// How long a read of the stand-in's stream may take. Chosen, not
/// measured: its items are ready when polled.
const WITHIN: std::time::Duration = std::time::Duration::from_secs(1);

/// Reads a stream to its end, each item within [`WITHIN`].
async fn read_all<S: Stream + Unpin>(mut stream: S) -> Vec<S::Item> {
    let mut items = Vec::new();
    while let Some(item) = gotoes_testkit::next_within(&mut stream, WITHIN).await {
        items.push(item);
    }
    items
}

/// Code written against any store, as an application's is.
async fn record_and_read<S: EventStore>(store: &S) -> Result<Vec<StreamEvent>, S::Error>
where
    S::EventStream: Unpin,
{
    let first = store.add_event(quote("acme", "12.50")).await?;
    store.wait_for_sequence(first).await?;
    let stream = store
        .query_events(vec![Filter::default()], QueryOptions::default())
        .await;
    read_all(stream).await.into_iter().collect()
}

#[tokio::test]
async fn given_code_generic_over_a_store_when_it_appends_and_queries_then_it_reads_through_the_traits()
 {
    let store = QuoteStore::default();

    let read = record_and_read(&store).await.unwrap();

    assert_eq!(read.len(), 1);
    assert_eq!(read[0].event.metadata.seq, Seq::try_from(1).unwrap());
    assert_eq!(read[0].state.position.seq, Some(Seq::try_from(1).unwrap()));
    assert_eq!(
        read[0].event.data.get(),
        r#"{"carrier":"acme","price":"12.50"}"#
    );
}

#[tokio::test]
async fn given_a_store_behind_an_arc_then_each_appends_and_reads_future_can_be_spawned_on_another_task()
 {
    let store = Arc::new(QuoteStore::default());

    let appended = tokio::spawn({
        let store = Arc::clone(&store);
        async move { store.add_event(quote("acme", "12.50")).await }
    });
    let seq = appended.await.unwrap().unwrap();
    let batch: EventBatch = [quote("swift", "9.99"), quote("parcelco", "11.00")]
        .into_iter()
        .collect();
    let tasks = (
        tokio::spawn({
            let store = Arc::clone(&store);
            async move { store.add_event_batch(batch).await }
        }),
        tokio::spawn({
            let store = Arc::clone(&store);
            async move { store.event_by_seq(seq).await }
        }),
        tokio::spawn({
            let store = Arc::clone(&store);
            async move { store.wait_for_sequence(seq).await }
        }),
    );
    assert_eq!(tasks.0.await.unwrap().unwrap().len(), 2);
    assert_eq!(tasks.1.await.unwrap().unwrap().metadata.seq, seq);
    tasks.2.await.unwrap().unwrap();
}

#[tokio::test]
async fn given_a_store_behind_an_arc_then_a_query_and_an_erasure_can_be_spawned_on_another_task() {
    let store = Arc::new(QuoteStore::default());
    let scope = EraseScope::new("team:demo", "quotes", "delivery", "delivery-1").unwrap();
    let batch: EventBatch = [quote("acme", "12.50"), quote("swift", "9.99")]
        .into_iter()
        .collect();
    store.add_event_batch(batch).await.unwrap();

    let stream = tokio::spawn({
        let store = Arc::clone(&store);
        async move {
            store
                .query_events(vec![Filter::default()], QueryOptions::default())
                .await
        }
    });
    let read = tokio::spawn(read_all(stream.await.unwrap())).await.unwrap();
    assert_eq!(read.len(), 2);

    let erased = tokio::spawn({
        let store = Arc::clone(&store);
        async move { store.erase_aggregate_events(&scope).await }
    });
    assert_eq!(erased.await.unwrap(), Ok(2));
}

#[tokio::test]
async fn given_a_batch_of_payload_types_when_appended_then_the_store_returns_a_sequence_for_each_in_order()
 {
    let store = QuoteStore::default();
    let mut batch = EventBatch::new();
    batch.push(quote("acme", "12.50"));
    batch.push(EventParams::new(
        "delivery",
        "delivery-1",
        crate::fixture_tests::TransitionCompleted {
            TransitionID: "chosen".to_owned(),
            DomainEventSeq: crate::EventSeqRef::new(0),
        },
    ));

    let seqs = store.add_event_batch(batch).await.unwrap();

    assert_eq!(seqs, [Seq::try_from(1).unwrap(), Seq::try_from(2).unwrap()]);
    let second = store.event_by_seq(seqs[1]).await.unwrap();
    assert_eq!(second.metadata.schema_type, "transition_completed_v1");
}

#[tokio::test]
async fn given_a_builder_when_a_snapshot_is_appended_then_it_reads_the_snapshot_and_its_event_is_appended()
 {
    let store = QuoteStore::default();
    store.add_event(quote("acme", "12.50")).await.unwrap();
    store.add_event(quote("swift", "9.99")).await.unwrap();

    let appended = store
        .append_event_from_snapshot(vec![Filter::default()], |snapshot| async move {
            let read = read_all(snapshot).await;
            Ok::<_, QuoteStoreError>(quote("cheapest-of", &read.len().to_string()))
        })
        .await;

    let seq = appended.unwrap();
    assert_eq!(seq, Seq::try_from(3).unwrap());
    let built = store.event_by_seq(seq).await.unwrap();
    assert_eq!(built.data.get(), r#"{"carrier":"cheapest-of","price":"2"}"#);
}

#[tokio::test]
async fn given_a_store_that_builds_again_when_a_snapshot_is_appended_then_the_builder_is_called_each_time()
 {
    let store = QuoteStore::default();
    *store.lost_sequences.lock().unwrap() = 2;
    let mut calls = 0;

    let appended = store
        .append_event_from_snapshot(vec![Filter::default()], |_| {
            calls += 1;
            let call = calls;
            async move { Ok::<_, QuoteStoreError>(quote("acme", &call.to_string())) }
        })
        .await;

    assert_eq!(appended, Ok(Seq::try_from(1).unwrap()));
    assert_eq!(calls, 3);
}

/// An application's refusal to build.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NoQuotes;

impl fmt::Display for NoQuotes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("no quotes to summarise")
    }
}

impl std::error::Error for NoQuotes {}

#[tokio::test]
async fn given_a_builder_that_fails_when_a_snapshot_is_appended_then_its_error_is_returned_unchanged()
 {
    let store = QuoteStore::default();

    let refused = store
        .append_event_from_snapshot(vec![Filter::default()], |_| async {
            Err::<EventParams<QuoteReceived>, _>(NoQuotes)
        })
        .await;

    assert_eq!(refused, Err(SnapshotError::Build(NoQuotes)));
    assert!(store.events.lock().unwrap().is_empty());
}

#[test]
fn given_each_snapshot_error_then_its_text_source_kind_and_existing_sequence_are_those_it_holds() {
    let duplicate = QuoteStoreError {
        kind: StoreErrorKind::EventAlreadyExists,
        existing: Some(Seq::try_from(8).unwrap()),
    };
    let store: SnapshotError<QuoteStoreError, NoQuotes> = SnapshotError::Store(duplicate);
    let build: SnapshotError<QuoteStoreError, NoQuotes> = SnapshotError::Build(NoQuotes);

    assert_eq!(store.to_string(), "quote store: event_already_exists");
    assert_eq!(store.kind(), StoreErrorKind::EventAlreadyExists);
    assert_eq!(store.existing_seq(), Some(Seq::try_from(8).unwrap()));
    assert_eq!(build.to_string(), "no quotes to summarise");
    assert_eq!(build.kind(), StoreErrorKind::Other);
    assert_eq!(build.existing_seq(), None);
    assert!(std::error::Error::source(&build).is_none());
}

#[tokio::test]
async fn given_a_scope_when_its_aggregate_is_erased_then_only_its_events_go_and_their_count_is_returned()
 {
    let store = QuoteStore::default();
    store.add_event(quote("acme", "12.50")).await.unwrap();
    store
        .add_event(quote("swift", "9.99").with_namespace("other"))
        .await
        .unwrap();
    store.add_event(quote("parcelco", "11.00")).await.unwrap();
    let scope = EraseScope::new("team:demo", "quotes", "delivery", "delivery-1").unwrap();

    let erased = store.erase_aggregate_events(&scope).await;

    assert_eq!(erased, Ok(2));
    let left = store.event_by_seq(Seq::try_from(2).unwrap()).await.unwrap();
    assert_eq!(left.metadata.namespace, "other");
}

#[test]
fn given_a_snapshot_error_holding_an_error_with_a_source_then_its_source_is_that_errors() {
    let not_a_seq = "seven".parse::<Seq>().unwrap_err();
    let store: SnapshotError<crate::ParseSeqError, NoQuotes> =
        SnapshotError::Store(not_a_seq.clone());
    let build: SnapshotError<QuoteStoreError, crate::ParseSeqError> =
        SnapshotError::Build(not_a_seq);

    for error in [&store as &dyn std::error::Error, &build] {
        let source = error.source().map(ToString::to_string);
        assert_eq!(source.as_deref(), Some("invalid digit found in string"));
    }
}
