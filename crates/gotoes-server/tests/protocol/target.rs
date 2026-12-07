//! The server a check runs against, and names unique to the run.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gotoes_memorystore::MemoryStore;
use gotoes_server::{NonZeroDuration, Server, StreamSettings};

/// The environment variable that points the suite at another server.
const BASE_URL_VARIABLE: &str = "GOTOES_PROTOCOL_BASE_URL";

/// The Rust run's heartbeat interval: short, so that the heartbeat check
/// waits a fraction of a second.
const HEARTBEAT: Duration = Duration::from_millis(100);

/// The base URL to check: `GOTOES_PROTOCOL_BASE_URL` when set, otherwise
/// a new server of this crate over a started memory store, on a loopback
/// port.
pub(crate) async fn base_url() -> String {
    if let Ok(base_url) = std::env::var(BASE_URL_VARIABLE) {
        return base_url;
    }
    let store = MemoryStore::new();
    store.start().expect("a new store starts");
    let heartbeat = NonZeroDuration::new(HEARTBEAT).expect("not zero");
    let router = Server::new(Arc::new(store))
        .with_stream_settings(StreamSettings::default().with_heartbeat(heartbeat))
        .into_router();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{address}")
}

/// A name no other run or check uses: `prefix`, the time, the process and
/// a count.
pub(crate) fn unique(prefix: &str) -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970")
        .as_nanos();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{nanos:x}-{:x}-{count}", std::process::id())
}
