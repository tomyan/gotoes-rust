//! Serving a router on a loopback port for a client, which the three
//! integration test crates of `gotoes-server` and `gotoes-client`'s
//! contract suites share (ninth factoring review, finding 120(a); tenth,
//! finding 130). Each includes this file with `#[path]`.

use gotoes_client::Client;

#[path = "loopback.rs"]
mod loopback;

use loopback::serve_on_loopback;

/// Serves `router` on a loopback port, and returns a client of it.
pub(crate) async fn serve_router(router: axum::Router) -> Client {
    let address = serve_on_loopback(router).await;
    let base = format!("http://{address}").parse().expect("a URI");
    Client::new(base).expect("a base URL")
}
