//! Serving a router on a loopback port for a client, which the three
//! integration test crates share (ninth factoring review, finding
//! 120(a)). Each includes this file with `#[path]`.

use gotoes_client::Client;

/// Serves `router` on a loopback port, and returns a client of it.
pub(crate) async fn serve_router(router: axum::Router) -> Client {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    let base = format!("http://{address}").parse().expect("a URI");
    Client::new(base).expect("a base URL")
}
