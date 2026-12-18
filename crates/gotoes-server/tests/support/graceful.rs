//! Serving a server's routes until a test stops them, as an application
//! serves them with `axum::serve(...).with_graceful_shutdown(...)`: the
//! shutdown suite and `gotoes-postgres`'s served shutdown tests include
//! this file with `#[path]` (twelfth factoring review, finding 146).

use std::future::IntoFuture;
use std::io;

use gotoes::{EventStore, HealthReporter};
use gotoes_server::Server;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// Serves `server`'s routes on `listener` with a graceful shutdown, which
/// the returned sender starts: it stops accepting and ends the streams and
/// waits, as an application's signal does. The task returns once every
/// request in progress has finished.
pub(crate) fn serve_until_stopped<S: EventStore + HealthReporter + 'static>(
    server: &Server<S>,
    listener: TcpListener,
) -> (oneshot::Sender<()>, JoinHandle<io::Result<()>>) {
    let (stop, stopped) = oneshot::channel::<()>();
    let ender = server.clone();
    let graceful = async move {
        let _ = stopped.await;
        ender.end_streams_and_waits();
    };
    let serving = axum::serve(listener, server.clone().into_router())
        .with_graceful_shutdown(graceful)
        .into_future();
    (stop, tokio::spawn(serving))
}
