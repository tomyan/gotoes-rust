//! Serving until a signal, then the shutdown's first steps in order
//! (`MAPPING.md` "Shutdown (slice H4)"; `TIDY.md` "2026-12-14, slice H4"):
//! stop accepting connections and end the live streams and waits, then
//! wait for the requests in progress up to a deadline. A second signal
//! ends the wait at once. Go has no server binary at `d9c89c7`; this is
//! the port's own.

use std::future::{Future, IntoFuture, pending};
use std::io;
use std::pin::{Pin, pin};
use std::time::Duration;

use gotoes::{EventStore, HealthReporter};
use gotoes_server::{Server, WriteTimeoutListener};
use tokio::net::TcpListener;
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
    /// A second signal came before the connections closed.
    Interrupted,
    /// Serving stopped before any signal, for this reason.
    Failed(String),
}

/// Serves `server`'s routes on `listener` until the first item of
/// `signals`; then stops accepting connections and ends the live streams
/// and waits ([`Server::end_streams_and_waits`]), and waits up to
/// `deadline` for every connection to close, or for a second signal.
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
    closed_within(serving, &mut signals, deadline).await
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

/// Waits up to `deadline` for `serving` to end, or for a second signal.
async fn closed_within<F>(
    serving: Pin<&mut F>,
    signals: &mut mpsc::UnboundedReceiver<()>,
    deadline: Duration,
) -> Ended
where
    F: Future<Output = io::Result<()>>,
{
    tokio::select! {
        closed = tokio::time::timeout(deadline, serving) => match closed {
            Ok(_) => Ended::InTime,
            Err(_) => Ended::AtDeadline,
        },
        () = next(signals) => Ended::Interrupted,
    }
}

/// The next signal; never, once no more can come.
async fn next(signals: &mut mpsc::UnboundedReceiver<()>) {
    if signals.recv().await.is_none() {
        pending::<()>().await;
    }
}

/// An item for each SIGINT and SIGTERM the process receives, from now on.
/// It must be called on a Tokio runtime, whose task forwards the signals.
///
/// # Errors
///
/// When either signal cannot be listened for.
pub(crate) fn os_signals() -> io::Result<mpsc::UnboundedReceiver<()>> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let (forward, forwarded) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let caught = tokio::select! {
                caught = interrupt.recv() => caught,
                caught = terminate.recv() => caught,
            };
            if caught.is_none() || forward.send(()).is_err() {
                return;
            }
        }
    });
    Ok(forwarded)
}
