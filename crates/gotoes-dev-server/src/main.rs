//! The GoToES development server: the routes of `gotoes-server` over a
//! memory store, with no authorisation, on a loopback address only.
//!
//! ```text
//! gotoes-dev-server [ADDRESS]
//! ```
//!
//! `ADDRESS` is a socket address on loopback, `127.0.0.1:8080` when it is
//! not given. Any other address is refused before anything listens, with
//! exit status 2. The store is started, so that it erases expired events.
//! A write that waits longer than the default write timeout ends its
//! connection.
//!
//! On SIGINT or SIGTERM it stops accepting connections and ends the live
//! streams and waits; waits up to 15 s for the requests in progress, then
//! drops those still open; closes the store once no route holds it; and
//! exits with status 0. A second signal exits at once with status 1.

mod address;
mod shutdown;
#[cfg(test)]
mod tests;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{Server, StreamSettings, WriteTimeoutListener};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use shutdown::{Ended, os_signals, serve_until_signal};

/// How long the requests in progress at a signal may take to finish: the
/// default write timeout (Go's `sse.DefaultWriteTimeout`), after which a
/// request still in progress is waiting on its store, or on a client that
/// has not read for that long, whose connection the write timeout would
/// end. With [`RUNTIME_DEADLINE`] it stays below the 30 s after which
/// Kubernetes, by default, kills a container it has asked to stop
/// (`terminationGracePeriodSeconds`).
const REQUESTS_DEADLINE: Duration = StreamSettings::DEFAULT_WRITE_TIMEOUT.get();

/// How long the serving runtime's shutdown may wait for blocking work, of
/// which the routes start none: 5 s, so that the shutdown stays within
/// Kubernetes' default 30 s with [`REQUESTS_DEADLINE`].
const RUNTIME_DEADLINE: Duration = Duration::from_secs(5);

fn main() -> ExitCode {
    let address = match address::listen_address(std::env::args_os().skip(1)) {
        Ok(address) => address,
        Err(refusal) => {
            report(&format!("gotoes-dev-server: {refusal}"));
            return ExitCode::from(2);
        }
    };
    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => return failed(&format!("cannot start the runtime: {error}")),
    };
    let store = Arc::new(MemoryStore::new());
    // Started, so that expired events are erased with their keys, as a
    // started Go memory store erases them.
    if let Err(error) = runtime.block_on(async { store.start() }) {
        return failed(&error.to_string());
    }
    let ended = runtime.block_on(serve(&store, address));
    // Every connection still open, and its route, is dropped here
    // (`MAPPING.md` "Shutdown (slice H4)", step 3).
    runtime.shutdown_timeout(RUNTIME_DEADLINE);
    let held = held_by_a_route(&store);
    store.close();
    match shutdown_result(ended, held) {
        Ok(()) => {
            report("gotoes-dev-server: shut down");
            ExitCode::SUCCESS
        }
        Err(message) => failed(&message),
    }
}

/// Whether anything but the binary holds `store`: a route, after the
/// serving runtime's shutdown.
fn held_by_a_route<T>(store: &Arc<T>) -> bool {
    Arc::strong_count(store) > 1
}

/// The shutdown's result, from how serving `ended` and whether a route
/// still `held` the store when it was closed: the message of a failure.
fn shutdown_result(ended: Result<(), String>, held: bool) -> Result<(), String> {
    match ended {
        Ok(()) if held => Err("a route still held the store when it was closed".to_owned()),
        other => other,
    }
}

/// Serves the routes over `store` on `address` until a signal, and waits
/// for the requests in progress; a second signal exits at once with
/// status 1. The error is the reason serving failed.
async fn serve(store: &Arc<MemoryStore>, address: std::net::SocketAddr) -> Result<(), String> {
    let server = Server::new(Arc::clone(store));
    let listener = TcpListener::bind(address)
        .await
        .map_err(|error| format!("cannot listen on {address}: {error}"))?;
    let signals = os_signals().map_err(|error| format!("cannot listen for signals: {error}"))?;
    // The address bound, which names the port the system chose for port 0.
    let bound = listener.local_addr().unwrap_or(address);
    report(&format!("gotoes-dev-server: listening on http://{bound}"));
    let listener = listen(&server, listener);
    match serve_until_signal(listener, server, signals, REQUESTS_DEADLINE).await {
        Ended::InTime => Ok(()),
        Ended::AtDeadline => {
            report(
                "gotoes-dev-server: requests still in progress at the shutdown deadline are ended",
            );
            Ok(())
        }
        Ended::Interrupted => {
            report("gotoes-dev-server: a second signal: exiting at once");
            std::process::exit(1);
        }
        Ended::Failed(message) => Err(message),
    }
}

/// Reports `message` and gives exit status 1.
fn failed(message: &str) -> ExitCode {
    report(&format!("gotoes-dev-server: {message}"));
    ExitCode::FAILURE
}

/// `listener`, whose connections' writes time out after the stream
/// settings' write timeout, the default (Go's `sse.DefaultWriteTimeout`),
/// so that a client that stops reading is disconnected.
fn listen(
    server: &Server<MemoryStore>,
    listener: TcpListener,
) -> WriteTimeoutListener<TcpListener> {
    server.write_timeout_listener(listener)
}

/// Writes a line to standard error, where a program's messages to the
/// person running it go.
#[expect(
    clippy::print_stderr,
    reason = "a binary's messages to the person running it are its standard error"
)]
fn report(line: &str) {
    eprintln!("{line}");
}
