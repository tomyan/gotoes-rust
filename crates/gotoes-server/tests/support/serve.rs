//! Serving a router on a loopback port for a client, which the three
//! integration test crates of `gotoes-server`, its shutdown suite,
//! `gotoes-client`'s contract suites and `gotoes-postgres`'s served suites
//! share (ninth factoring review, finding 120(a); tenth, finding 130;
//! twelfth, finding 146). Each includes this file with `#[path]`.

use std::net::SocketAddr;

use gotoes_client::Client;

#[path = "loopback.rs"]
pub(crate) mod loopback;

use loopback::serve_on_loopback;

/// Serves `router` on a loopback port, and returns a client of it.
pub(crate) async fn serve_router(router: axum::Router) -> Client {
    client_of(serve_on_loopback(router).await)
}

/// A client of the routes served at `address`.
pub(crate) fn client_of(address: SocketAddr) -> Client {
    let base = format!("http://{address}").parse().expect("a URI");
    Client::new(base).expect("a base URL")
}
