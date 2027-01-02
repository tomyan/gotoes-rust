//! The factory of the served suites: a client of a new server, on a
//! loopback port, over a new `SQLite` store on a new database file, the
//! backend decision 105 serves. Go: `testutil.MemoryClientServerFactory`
//! and `PostgresClientServerFactory` (`internal/testutil/harness.go`),
//! a client of an `eventserver` over a store.

use std::sync::{Arc, Mutex};

use gotoes_client::Client;
use gotoes_server::Server;
use gotoes_sqlite::{OpenOptions, SqliteStore, StartError};
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};

use crate::serve::serve_router;
use crate::temp_path::TempPath;

/// A store on a database file, and the file, deleted when the factory is.
type Kept = (String, Arc<SqliteStore<ManualClock>>, TempPath);

/// Makes each case's store, and keeps each served store beside its
/// client's base URL and its file, so that the lifecycle methods can start
/// and close it: a client has neither a start nor a close.
#[derive(Default)]
pub(crate) struct Served {
    served: Mutex<Vec<Kept>>,
}

impl Served {
    /// A new store on a new file, on `clock`, not started, served; the
    /// client of its routes.
    async fn serve(&self, clock: ManualClock) -> Client {
        let path = TempPath::new("served");
        let store = OpenOptions::new()
            .clock(clock)
            .open(&path.0)
            .expect("a new database file opens");
        let store = Arc::new(store);
        let client = serve_router(Server::new(Arc::clone(&store)).into_router()).await;
        self.served.lock().expect("not poisoned").push((
            client.base_url().to_string(),
            store,
            path,
        ));
        client
    }

    /// The store `client` reaches.
    fn served(&self, client: &Client) -> Arc<SqliteStore<ManualClock>> {
        let served = self.served.lock().expect("not poisoned");
        let base = client.base_url().to_string();
        let (_, store, _) = served
            .iter()
            .find(|(served, _, _)| *served == base)
            .expect("a client this factory made");
        Arc::clone(store)
    }
}

impl StoreFactory for Served {
    type Store = Client;

    // The server opens a live stream from now on this store, which starts
    // after its newest event, as the memory store's does (Go:
    // memorystore/start_position_test.go passes FromNowAfterNewest).
    const NOW_START: NowStart = NowStart::AfterNewest;

    async fn store(&self, clock: ManualClock) -> Client {
        let client = self.serve(clock).await;
        let started = self.served(&client).start();
        assert!(started.is_ok(), "a new store starts: {started:?}");
        client
    }
}

impl LifecycleFactory for Served {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Client {
        self.serve(clock).await
    }

    async fn start(&self, store: &Client) -> Result<(), StartError> {
        self.served(store).start()
    }

    async fn close(&self, store: &Client) {
        self.served(store).close();
    }
}
