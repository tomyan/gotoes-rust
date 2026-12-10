//! A store for the tests that wraps a memory store and waits before or
//! after each append, so that a test can tell which span the harness
//! times.

use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StreamEvent,
};
use gotoes_memorystore::MemoryStore;

/// A started memory store whose appends wait `before` the append is made
/// and `after` it is made, before they return.
pub(crate) struct Delayed {
    pub(crate) inner: MemoryStore,
    pub(crate) before: Duration,
    pub(crate) after: Duration,
}

impl Delayed {
    /// A new started memory store, wrapped.
    pub(crate) fn new(before: Duration, after: Duration) -> Self {
        let inner = MemoryStore::new();
        inner.start().expect("a new memory store starts");
        Self {
            inner,
            before,
            after,
        }
    }
}

impl EventStore for Delayed {
    type Error = <MemoryStore as EventStore>::Error;
    type EventStream = <MemoryStore as EventStore>::EventStream;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Self::Error>
    where
        P: Payload + Send + 'static,
    {
        tokio::time::sleep(self.before).await;
        let appended = self.inner.add_event(params).await;
        tokio::time::sleep(self.after).await;
        appended
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Self::Error> {
        tokio::time::sleep(self.before).await;
        let appended = self.inner.add_event_batch(batch).await;
        tokio::time::sleep(self.after).await;
        appended
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> Self::EventStream {
        self.inner.query_events(filters, options).await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Self::Error> {
        self.inner.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Self::Error> {
        self.inner.wait_for_sequence(seq).await
    }
}

/// The ids of the deliveries `store` holds, in order: what each event
/// appended to it was for.
pub(crate) async fn deliveries(store: &impl EventStore) -> Vec<String> {
    let mut events = pin!(
        store
            .query_events(Vec::new(), QueryOptions::default())
            .await
    );
    let mut ids = Vec::new();
    while let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await {
        let event = item.expect("a historical read");
        ids.push(event.event.metadata.aggregate_id);
    }
    ids
}

/// A started memory store whose streams yield each event twice.
pub(crate) struct Doubled(MemoryStore);

impl Doubled {
    /// A new started memory store, wrapped.
    pub(crate) fn new() -> Self {
        Self(Delayed::new(Duration::ZERO, Duration::ZERO).inner)
    }
}

type MemoryError = <MemoryStore as EventStore>::Error;

/// A memory store's stream, each event given twice.
pub(crate) struct Twice {
    inner: Pin<Box<<MemoryStore as EventStore>::EventStream>>,
    again: Option<StreamEvent>,
}

impl Stream for Twice {
    type Item = Result<StreamEvent, MemoryError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(event) = self.again.take() {
            return Poll::Ready(Some(Ok(event)));
        }
        let polled = self.inner.as_mut().poll_next(context);
        if let Poll::Ready(Some(Ok(event))) = &polled {
            self.again = Some(event.clone());
        }
        polled
    }
}

impl EventStore for Doubled {
    type Error = MemoryError;
    type EventStream = Twice;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Self::Error>
    where
        P: Payload + Send + 'static,
    {
        self.0.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Self::Error> {
        self.0.add_event_batch(batch).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> Self::EventStream {
        Twice {
            inner: Box::pin(self.0.query_events(filters, options).await),
            again: None,
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Self::Error> {
        self.0.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Self::Error> {
        self.0.wait_for_sequence(seq).await
    }
}
