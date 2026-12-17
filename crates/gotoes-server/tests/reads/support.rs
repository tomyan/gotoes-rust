//! What the tests share: a memory store, a wrapper of one whose wait or
//! health a test gives (the kit's forwarding store), and a server over
//! either on a loopback port.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{EventParams, EventStore, HealthReporter, Payload};
use gotoes_client::Client;

use gotoes_memorystore::MemoryStore;
use gotoes_server::Server;
use gotoes_testkit::ForwardingStore;
use serde::Serialize;
use serve::serve_router;

#[path = "../support/serve.rs"]
mod serve;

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

pub(crate) use gotoes_testkit::seq;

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

/// A memory store whose wait or health a test may replace: the kit's
/// forwarding store.
pub(crate) type Wrapped = ForwardingStore<MemoryStore>;

/// Serves the routes over `store` on a loopback port, and returns a
/// client of them.
pub(crate) async fn serve<S: EventStore + HealthReporter + 'static>(store: &Arc<S>) -> Client {
    let router = Server::new(Arc::clone(store)).into_router();
    serve_router(router).await
}
