//! What the tests share: a memory store, a wrapper of one whose wait or
//! health a test gives, and a server over either on a loopback port.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Health, HealthReporter, Payload,
    QueryOptions, Seq,
};
use gotoes_client::Client;
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use gotoes_server::Server;
use serde::Serialize;

/// How long a test waits for one call before it fails. The store is in
/// memory and the server on loopback, so this is far above the time taken
/// and below the 5 s at which nextest reports a test as slow.
pub(crate) const CALL_DEADLINE: Duration = Duration::from_secs(3);

/// A carrier's quote for a delivery.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Quote {
    pub(crate) carrier: &'static str,
    pub(crate) price: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// `call`, failing the test when it takes longer than [`CALL_DEADLINE`].
pub(crate) async fn within<T>(call: impl Future<Output = T>) -> T {
    tokio::time::timeout(CALL_DEADLINE, call)
        .await
        .expect("the call within its deadline")
}

/// The quote of `carrier` at `price` for delivery-1, with `id`.
pub(crate) fn quote(id: &str, carrier: &'static str, price: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier, price }).with_id(id)
}

/// A memory store whose wait never ends when `waits_forever` is set, and
/// whose health is `health` when given.
pub(crate) struct Wrapped {
    pub(crate) store: MemoryStore,
    pub(crate) waits_forever: bool,
    pub(crate) health: Option<Health>,
}

impl Wrapped {
    pub(crate) fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            waits_forever: false,
            health: None,
        }
    }
}

impl EventStore for Wrapped {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.store.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.store.add_event_batch(batch).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
        self.store.query_events(filters, options).await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.store.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        if self.waits_forever {
            std::future::pending::<()>().await;
        }
        self.store.wait_for_sequence(seq).await
    }
}

impl HealthReporter for Wrapped {
    fn health(&self) -> Health {
        self.health.clone().unwrap_or_else(|| self.store.health())
    }
}

/// Serves the routes over `store` on a loopback port, and returns a
/// client of them.
pub(crate) async fn serve<S: EventStore + HealthReporter + 'static>(store: &Arc<S>) -> Client {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    let router = Server::new(Arc::clone(store)).into_router();
    tokio::spawn(async move { axum::serve(listener, router).await });
    let base = format!("http://{address}").parse().expect("a URI");
    Client::new(base).expect("a base URL")
}
