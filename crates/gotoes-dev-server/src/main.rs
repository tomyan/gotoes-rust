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

mod address;
#[cfg(test)]
mod tests;

use std::process::ExitCode;
use std::sync::Arc;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{Server, WriteTimeoutListener};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    let address = match address::listen_address(std::env::args_os().skip(1)) {
        Ok(address) => address,
        Err(refusal) => {
            report(&format!("gotoes-dev-server: {refusal}"));
            return ExitCode::from(2);
        }
    };
    let store = MemoryStore::new();
    // Started, so that expired events are erased with their keys, as a
    // started Go memory store erases them.
    if let Err(error) = store.start() {
        report(&format!("gotoes-dev-server: {error}"));
        return ExitCode::FAILURE;
    }
    let server = Server::new(Arc::new(store));
    let listener = match TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) => {
            report(&format!(
                "gotoes-dev-server: cannot listen on {address}: {error}"
            ));
            return ExitCode::FAILURE;
        }
    };
    // The address bound, which names the port the system chose for port 0.
    let bound = listener.local_addr().unwrap_or(address);
    report(&format!("gotoes-dev-server: listening on http://{bound}"));
    let listener = listen(&server, listener);
    match axum::serve(listener, server.into_router()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&format!("gotoes-dev-server: {error}"));
            ExitCode::FAILURE
        }
    }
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
