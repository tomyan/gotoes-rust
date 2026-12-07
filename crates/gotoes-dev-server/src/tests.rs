//! The development server's listener.

use std::sync::Arc;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{Server, StreamSettings};
use tokio::net::TcpListener;

use super::listen;

#[tokio::test]
async fn given_the_server_then_its_listener_times_out_writes_after_the_default_write_timeout() {
    let server = Server::new(Arc::new(MemoryStore::new()));
    let bound = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let listener = listen(&server, bound);
    let timeout = format!("{:?}", StreamSettings::DEFAULT_WRITE_TIMEOUT);
    assert!(
        format!("{listener:?}").contains(&format!("timeout: {timeout}")),
        "{listener:?}"
    );
}
