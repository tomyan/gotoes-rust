//! Serving a router on a loopback port (tenth factoring review, finding
//! 130). The protocol suite includes this file with `#[path]`, and so
//! does `serve.rs`; it names no client, because the protocol suite is
//! kept apart from `gotoes-client`.

use std::net::SocketAddr;

/// Serves `router` on a loopback port, and returns the port's address.
pub(crate) async fn serve_on_loopback(router: axum::Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    address
}
