//! The GoToES development server: the routes of `gotoes-server` over a
//! memory store, or a `SQLite` store on a file, with no authorisation, on a
//! loopback address unless told to trust every caller.
//!
//! ```text
//! [GOTOES_DEV_SERVER_TRUST=every-caller] [GOTOES_DEV_SERVER_SQLITE_FILE=PATH] gotoes-dev-server [ADDRESS]
//! ```
//!
//! `ADDRESS` is a socket address, `127.0.0.1:8080` when it is not given.
//! An address that is not loopback is refused before anything listens,
//! with exit status 2, unless `GOTOES_DEV_SERVER_TRUST` is `every-caller`:
//! then it is listened on, and a warning that no caller is checked is
//! written to standard error. Any other value of the variable is refused
//! with exit status 2.
//!
//! The store is a new memory store unless `GOTOES_DEV_SERVER_SQLITE_FILE`
//! is set: then it is a `SQLite` store on the file at that path, made when it
//! does not exist, whose events outlive the process. An empty value is
//! refused with exit status 2, and a file the store cannot open ends the
//! binary with exit status 1 before anything listens. One process per
//! file: several processes serving one file are not supported, and nothing
//! detects a second. The store is started, so that it erases expired events.
//! A write that waits longer than the default write timeout ends its
//! connection.
//!
//! On SIGINT or SIGTERM it stops accepting connections and ends the live
//! streams and waits; waits up to 15 s for the requests in progress, then
//! drops those still open; closes the store once no route holds it; and
//! exits with status 0. A second signal exits at once with status 1.

mod address;
mod shutdown;
mod store;
#[cfg(test)]
mod tests;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{Server, StreamSettings, WriteTimeoutListener};
use gotoes_sqlite::SqliteStore;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use shutdown::{Ended, os_signals, serve_until_signal};
use store::{Backend, Served};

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

/// The shutdown's two deadlines, each named for the step it bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Deadlines {
    /// How long the requests in progress at a signal may take to finish.
    requests: Duration,
    /// How long the serving runtime's shutdown may wait for blocking work.
    runtime: Duration,
}

/// The binary's deadlines: [`REQUESTS_DEADLINE`] and [`RUNTIME_DEADLINE`].
const DEADLINES: Deadlines = Deadlines {
    requests: REQUESTS_DEADLINE,
    runtime: RUNTIME_DEADLINE,
};

fn main() -> ExitCode {
    let trust = std::env::var_os(address::TRUST_VARIABLE);
    let address = match address::listen_address(std::env::args_os().skip(1), trust) {
        Ok(address) => address,
        Err(refusal) => return refused(&refusal),
    };
    let backend = match store::backend(std::env::var_os(store::SQLITE_FILE_VARIABLE)) {
        Ok(backend) => backend,
        Err(refusal) => return refused(&refusal),
    };
    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => return failed(&format!("cannot start the runtime: {error}")),
    };
    match backend {
        Backend::Memory => run(runtime, &Arc::new(MemoryStore::new()), address),
        Backend::SqliteFile(path) => match SqliteStore::open(&path) {
            Ok(store) => run(runtime, &Arc::new(store), address),
            Err(error) => failed(&format!("{}: {error}", path.display())),
        },
    }
}

/// Reports `refusal` of the arguments or the environment, and gives exit
/// status 2.
fn refused(refusal: &dyn std::fmt::Display) -> ExitCode {
    report(&format!("gotoes-dev-server: {refusal}"));
    ExitCode::from(2)
}

/// Starts `store`, serves it on `address` until a signal and closes it
/// ([`serve_then_close`]): exit status 0 when the shutdown succeeds, and 1
/// when the store cannot start or serving fails.
fn run<S: Served>(runtime: Runtime, store: &Arc<S>, address: std::net::SocketAddr) -> ExitCode {
    // Started, so that expired events are erased with their keys, as a
    // started Go memory store erases them.
    if let Err(error) = runtime.block_on(async { store.start_serving() }) {
        return failed(&error);
    }
    match serve_then_close(runtime, store, address, DEADLINES) {
        Ok(()) => {
            report("gotoes-dev-server: shut down");
            ExitCode::SUCCESS
        }
        Err(message) => failed(&message),
    }
}

/// Serves the routes over `store` on `address` until a signal, waiting up
/// to `deadlines.requests` for the requests in progress ([`serve`]); then
/// shuts `runtime` down, waiting up to `deadlines.runtime`, and closes
/// `store` ([`close_after`]).
fn serve_then_close<S: Served>(
    runtime: Runtime,
    store: &Arc<S>,
    address: std::net::SocketAddr,
    deadlines: Deadlines,
) -> Result<(), String> {
    let ended = runtime.block_on(serve(store, address, deadlines.requests));
    close_after(runtime, store, ended, deadlines.runtime)
}

/// Shuts `runtime` down, waiting up to `deadline` for its blocking work,
/// which drops every connection still open and its route (`MAPPING.md`
/// "Shutdown (slice H4)", step 3); then checks once whether a route still
/// holds `store`, closes it whatever the check found (step 4), and gives
/// the shutdown's result from how serving `ended`.
fn close_after<S: Served>(
    runtime: Runtime,
    store: &Arc<S>,
    ended: Result<(), String>,
    deadline: Duration,
) -> Result<(), String> {
    runtime.shutdown_timeout(deadline);
    let held = held_by_a_route(store);
    store.close_serving();
    shutdown_result(ended, held)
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
/// up to `deadline` for the requests in progress; a second signal exits at
/// once with status 1 ([`os_signals`]). The error is the reason serving
/// failed.
async fn serve<S: Served>(
    store: &Arc<S>,
    address: std::net::SocketAddr,
    deadline: Duration,
) -> Result<(), String> {
    let server = Server::new(Arc::clone(store));
    let listener = TcpListener::bind(address)
        .await
        .map_err(|error| format!("cannot listen on {address}: {error}"))?;
    let signals = os_signals().map_err(|error| format!("cannot listen for signals: {error}"))?;
    // The address bound, which names the port the system chose for port 0.
    let bound = listener.local_addr().unwrap_or(address);
    if let Some(warning) = address::trust_warning(bound) {
        report(&format!("gotoes-dev-server: {warning}"));
    }
    report(&format!("gotoes-dev-server: listening on http://{bound}"));
    let listener = listen(&server, listener);
    serving_result(serve_until_signal(listener, server, signals, deadline).await)
}

/// The result of serving that `ended` so: a failure's message, or `Ok`
/// after a signal, whether or not the deadline passed (`TIDY.md`
/// "2026-12-14, slice H4" item 3 (i)), which is reported.
fn serving_result(ended: Ended) -> Result<(), String> {
    match ended {
        Ended::InTime => Ok(()),
        Ended::AtDeadline => {
            report(
                "gotoes-dev-server: requests still in progress at the shutdown deadline are ended",
            );
            Ok(())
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
fn listen<S: Served>(
    server: &Server<S>,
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
