//! Serving a router on a loopback port (tenth factoring review, finding
//! 130; twelfth, finding 146). The protocol suite includes this file with
//! `#[path]`, and so does `serve.rs`; it names no client, because the
//! protocol suite is kept apart from `gotoes-client`.

use std::io;
use std::net::SocketAddr;

use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// Serves `router` on a loopback port, and returns the port's address.
pub(crate) async fn serve_on_loopback(router: axum::Router) -> SocketAddr {
    let (listener, address) = bind_loopback().await;
    serve_on(router, listener);
    address
}

/// A listener on a loopback port, and its address.
pub(crate) async fn bind_loopback() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    (listener, address)
}

/// Serves `router` on `listener`, for a caller that bound it first, and
/// returns the task that accepts its connections.
pub(crate) fn serve_on(router: axum::Router, listener: TcpListener) -> JoinHandle<io::Result<()>> {
    tokio::spawn(async move { axum::serve(listener, router).await })
}
