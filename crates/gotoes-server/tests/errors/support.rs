//! What the tests share: a store that answers its next query with a given
//! error, a server on a loopback port, and reading a query's first item
//! under a deadline.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StoreError,
    StoreErrorKind, StreamEvent,
};
use gotoes_client::{Client, Settings};

use gotoes_memorystore::{MemoryStore, QueryStream};
use gotoes_server::Server;
use serde::Serialize;
use serve::serve_router;

#[path = "../support/serve.rs"]
mod serve;

/// How long a test waits for a query's first item before it fails. The
/// store is in memory and the server on loopback, so this is far above
/// the time taken and below the 5 s at which nextest reports a test as
/// slow.
pub(crate) const ITEM_DEADLINE: Duration = Duration::from_secs(3);

#[derive(Serialize)]
pub(crate) struct Quote {
    pub(crate) carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

pub(crate) use gotoes_testkit::seq;

/// A store error a test gives the stand-in: one the memory store returns,
/// or one of Go's types it does not. It holds the error and passes it
/// through, as a wrapper of a store does.
#[derive(Debug, Clone)]
pub(crate) enum Given {
    Memory(gotoes_memorystore::Error),
    Other(Arc<dyn StoreError + Send + Sync>),
}

impl Given {
    fn held(&self) -> &dyn StoreError {
        match self {
            Self::Memory(error) => error,
            Self::Other(error) => &**error,
        }
    }
}

impl std::fmt::Display for Given {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.held(), formatter)
    }
}

impl std::error::Error for Given {}

impl StoreError for Given {
    fn kind(&self) -> StoreErrorKind {
        self.held().kind()
    }

    fn held_store_error(&self) -> Option<&dyn StoreError> {
        Some(self.held())
    }
}

/// A memory store whose next query is answered with a given error.
#[derive(Default)]
pub(crate) struct StandIn {
    store: MemoryStore,
    next_refusal: Mutex<Option<Given>>,
}

impl StandIn {
    pub(crate) fn refusing(error: Given) -> Self {
        Self {
            store: MemoryStore::new(),
            next_refusal: Mutex::new(Some(error)),
        }
    }
}

/// The memory store's stream, or the given error alone.
pub(crate) enum Items {
    Memory(QueryStream),
    Refused(Option<Given>),
}

/// The memory store's start, or the given error.
impl gotoes::QueryStart for Items {
    type Error = Given;

    async fn start_after(&mut self) -> Result<Option<gotoes::Seq>, Given> {
        match self {
            Self::Memory(stream) => gotoes::QueryStart::start_after(stream)
                .await
                .map_err(Given::Memory),
            Self::Refused(error) => error.clone().map_or(Ok(None), Err),
        }
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, Given> {
        match self {
            Self::Memory(stream) => gotoes::QueryStart::window(stream)
                .await
                .map_err(Given::Memory),
            Self::Refused(error) => error.clone().map_or(Ok(None), Err),
        }
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, Given> {
        match self {
            Self::Memory(stream) => gotoes::QueryStart::start_time(stream)
                .await
                .map_err(Given::Memory),
            Self::Refused(error) => error.clone().map_or(Ok(None), Err),
        }
    }
}

impl Stream for Items {
    type Item = Result<StreamEvent, Given>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.get_mut() {
            Self::Memory(stream) => Pin::new(stream)
                .poll_next(context)
                .map(|item| item.map(|item| item.map_err(Given::Memory))),
            Self::Refused(error) => Poll::Ready(error.take().map(Err)),
        }
    }
}

impl EventStore for StandIn {
    type Error = Given;
    type EventStream = Items;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Given> {
        self.store.add_event(params).await.map_err(Given::Memory)
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Given> {
        self.store
            .add_event_batch(batch)
            .await
            .map_err(Given::Memory)
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> Items {
        let refusal = self.next_refusal.lock().expect("not poisoned").take();
        match refusal {
            Some(error) => Items::Refused(Some(error)),
            None => Items::Memory(self.store.query_events(filters, options).await),
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Given> {
        self.store.event_by_seq(seq).await.map_err(Given::Memory)
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Given> {
        self.store
            .wait_for_sequence(seq)
            .await
            .map_err(Given::Memory)
    }
}

impl gotoes::HealthReporter for StandIn {
    /// The memory store's health.
    fn health(&self) -> gotoes::Health {
        gotoes::HealthReporter::health(&self.store)
    }
}

/// Serves the routes over `store` on a loopback port, and returns a
/// client of them.
pub(crate) async fn serve<S: EventStore + gotoes::HealthReporter + 'static>(store: S) -> Client {
    let router = Server::new(Arc::new(store)).into_router();
    serve_router(router).await
}

/// The first item of a query of every event with `options`, within the
/// deadline: the error it must be. The client makes no attempt after the
/// first, so that a 5xx is the error itself, not sent again (founder
/// decision 87).
pub(crate) async fn query_error(client: &Client, options: QueryOptions) -> gotoes_client::Error {
    let once = Settings::default().with_retry_deadline(std::time::Duration::ZERO);
    let client = client.clone().with_settings(once);
    let mut stream = client.query_events(vec![Filter::default()], options).await;
    gotoes_testkit::next_within(&mut stream, ITEM_DEADLINE)
        .await
        .expect("an item")
        .expect_err("an error")
}

/// Asserts that `error` is a refusal whose message is `sent`'s text, and
/// whose kind and detail are `sent`'s.
pub(crate) fn assert_came_back(error: &gotoes_client::Error, sent: &dyn StoreError) {
    let gotoes_client::Error::Refused(refusal) = error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.body().message, sent.to_string());
    assert_eq!(error.kind(), sent.kind(), "{sent}");
    assert!(sent.detail().is_some(), "{sent}");
    assert_eq!(error.detail(), sent.detail(), "{sent}");
}
