//! A store for the tests that wraps a memory store and waits before or
//! after each append, so that a test can tell which span the harness
//! times.

use std::time::Duration;

use gotoes::{Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq};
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
    use std::future::poll_fn;
    use std::pin::pin;

    use futures_core::Stream;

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
