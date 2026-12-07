//! The client's factory for the contract suites: a client of a new server
//! over a new memory store. Go: `testutil.MemoryClientServerFactory`.

use std::sync::{Arc, Mutex};

use gotoes_client::Client;
use gotoes_memorystore::{MemoryStore, StartError};
use gotoes_server::Server;
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};
use http::Uri;

/// Makes each case's store: a client of a server, on a loopback port,
/// over a new memory store on the case's clock. Keeps each served store
/// beside the client's base URL, so that the lifecycle methods can start
/// and close it: a client has neither a start nor a close.
#[derive(Default)]
pub(crate) struct Remote {
    served: Mutex<Vec<(Uri, Arc<MemoryStore<ManualClock>>)>>,
}

impl Remote {
    /// Serves the routes over `store` and returns a client of them.
    pub(crate) async fn serve(&self, store: MemoryStore<ManualClock>) -> Client {
        let store = Arc::new(store);
        let router = Server::new(Arc::clone(&store)).into_router();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port");
        let address = listener.local_addr().expect("an address");
        tokio::spawn(async move { axum::serve(listener, router).await });
        let base: Uri = format!("http://{address}").parse().expect("a URI");
        let client = Client::new(base.clone()).expect("a base URL");
        self.served
            .lock()
            .expect("not poisoned")
            .push((base, store));
        client
    }

    /// The memory store `client` reaches.
    fn served(&self, client: &Client) -> Arc<MemoryStore<ManualClock>> {
        let served = self.served.lock().expect("not poisoned");
        let (_, store) = served
            .iter()
            .find(|(base, _)| base == client.base_url())
            .expect("a client this factory made");
        Arc::clone(store)
    }
}

impl StoreFactory for Remote {
    type Store = Client;

    // The server opens a live stream from now on the memory store, which
    // starts after its newest event (Go: memorystore/start_position_test.go
    // passes FromNowAfterNewest).
    const NOW_START: NowStart = NowStart::AfterNewest;

    async fn store(&self, clock: ManualClock) -> Client {
        let store = MemoryStore::with_clock(clock);
        let started = store.start();
        assert!(started.is_ok(), "a new store starts: {started:?}");
        self.serve(store).await
    }
}

impl LifecycleFactory for Remote {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Client {
        self.serve(MemoryStore::with_clock(clock)).await
    }

    async fn start(&self, store: &Client) -> Result<(), StartError> {
        self.served(store).start()
    }

    async fn close(&self, store: &Client) {
        self.served(store).close();
    }
}
