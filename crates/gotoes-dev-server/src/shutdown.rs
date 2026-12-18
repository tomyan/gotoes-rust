//! Serving until a signal, then the shutdown's first steps in order
//! (`MAPPING.md` "Shutdown (slice H4)"; `TIDY.md` "2026-12-14, slice H4"):
//! stop accepting connections and end the live streams and waits, then
//! wait for the requests in progress up to a deadline. A second signal
//! exits the process at once, from the thread that listens for signals.
//! Go has no server binary at `d9c89c7`; this is the port's own.

use std::future::{Future, IntoFuture, pending};
use std::io;
use std::pin::{Pin, pin};
use std::time::Duration;

use gotoes::{EventStore, HealthReporter};
use gotoes_server::{Server, WriteTimeoutListener};
use tokio::net::TcpListener;
use tokio::runtime::Builder;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{mpsc, oneshot};

#[cfg(test)]
mod tests;

/// How serving ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    /// A signal came, and every connection closed within the deadline.
    InTime,
    /// A signal came, and connections were still open at the deadline.
    AtDeadline,
    /// Serving stopped before any signal, for this reason.
    Failed(String),
}

/// Serves `server`'s routes on `listener` until the first item of
/// `signals`; then stops accepting connections and ends the live streams
/// and waits ([`Server::end_streams_and_waits`]), and waits up to
/// `deadline` for every connection to close.
pub(crate) async fn serve_until_signal<S>(
    listener: WriteTimeoutListener<TcpListener>,
    server: Server<S>,
    mut signals: mpsc::UnboundedReceiver<()>,
    deadline: Duration,
) -> Ended
where
    S: EventStore + HealthReporter + 'static,
{
    let (signalled, on_signal) = oneshot::channel::<()>();
    let ender = server.clone();
    // `axum` stops accepting once this completes; the streams and waits
    // end in the same step (`TIDY.md` "2026-12-14, slice H4" item 3 (j)).
    let graceful = async move {
        match on_signal.await {
            Ok(()) => ender.end_streams_and_waits(),
            Err(_) => pending().await,
        }
    };
    let serving = axum::serve(listener, server.into_router())
        .with_graceful_shutdown(graceful)
        .into_future();
    let mut serving = pin!(serving);
    if let Some(failure) = first_signal(serving.as_mut(), &mut signals).await {
        return failure;
    }
    // The receiver lives in `graceful`, which `axum` holds until it
    // completes.
    let _ = signalled.send(());
    closed_within(serving, deadline).await
}

/// Waits for the first signal; `Some` of [`Ended::Failed`] when `serving`
/// stops first.
async fn first_signal<F>(
    serving: Pin<&mut F>,
    signals: &mut mpsc::UnboundedReceiver<()>,
) -> Option<Ended>
where
    F: Future<Output = io::Result<()>>,
{
    tokio::select! {
        result = serving => Some(Ended::Failed(match result {
            Ok(()) => "the server stopped before a signal".to_owned(),
            Err(error) => error.to_string(),
        })),
        () = next(signals) => None,
    }
}

/// Waits up to `deadline` for `serving` to end. A second signal exits the
/// process from the signal thread ([`os_signals`]).
async fn closed_within<F>(serving: Pin<&mut F>, deadline: Duration) -> Ended
where
    F: Future<Output = io::Result<()>>,
{
    match tokio::time::timeout(deadline, serving).await {
        Ok(_) => Ended::InTime,
        Err(_) => Ended::AtDeadline,
    }
}

/// The next signal; never, once no more can come.
async fn next(signals: &mut mpsc::UnboundedReceiver<()>) {
    if signals.recv().await.is_none() {
        pending::<()>().await;
    }
}

/// The first SIGINT or SIGTERM the process receives, from now on, as the
/// receiver's one item; a second exits the process at once with status 1,
/// whatever step the shutdown is at. The signals are listened for on a
/// thread of their own, with a Tokio runtime of its own, so that the
/// serving runtime's shutdown does not stop them.
///
/// # Errors
///
/// When the thread or its runtime cannot be made, or either signal cannot
/// be listened for.
pub(crate) fn os_signals() -> io::Result<mpsc::UnboundedReceiver<()>> {
    let (forward, forwarded) = mpsc::unbounded_channel();
    let (ready, listening) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("signals".to_owned())
        .spawn(move || {
            let runtime = match Builder::new_current_thread().enable_io().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            runtime.block_on(listen_for_signals(ready, forward));
        })?;
    listening
        .recv()
        .map_err(|_| io::Error::other("the signal thread ended before it listened"))??;
    Ok(forwarded)
}

/// Listens for SIGINT and SIGTERM, says on `ready` whether it can, sends
/// the first on `forward` and exits the process at the second.
async fn listen_for_signals(
    ready: std::sync::mpsc::Sender<io::Result<()>>,
    forward: mpsc::UnboundedSender<()>,
) {
    let listened = signal(SignalKind::interrupt())
        .and_then(|interrupt| Ok((interrupt, signal(SignalKind::terminate())?)));
    let (mut interrupt, mut terminate) = match listened {
        Ok(signals) => signals,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    for count in 0.. {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
        if count > 0 {
            crate::report("gotoes-dev-server: a second signal: exiting at once");
            std::process::exit(1);
        }
        let _ = forward.send(());
    }
}
