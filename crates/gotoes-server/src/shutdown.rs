//! A server's shutdown, which the stream and wait routes watch:
//! [`Server::end_streams_and_waits`](crate::Server::end_streams_and_waits)
//! ends every live stream and every wait. Go has no shutdown at
//! `d9c89c7`; this is the port's own (`PLAN.md` phase H, `TIDY.md`
//! "2026-12-14, slice H4").

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;

use tokio::sync::watch;

/// Whether a server's streams and waits are ended, shared by the server
/// and its clones.
#[derive(Debug)]
pub(crate) struct Shutdown {
    ended: watch::Sender<bool>,
}

/// A future that completes once the streams and waits are ended.
pub(crate) type ShutdownSignal = Pin<Box<dyn Future<Output = ()> + Send>>;

impl Shutdown {
    /// A server whose streams and waits are served.
    pub(crate) fn new() -> Self {
        Self {
            ended: watch::Sender::new(false),
        }
    }

    /// Ends the streams and waits, now and at each later request.
    pub(crate) fn end(&self) {
        self.ended.send_replace(true);
    }

    /// A future that completes once the streams and waits are ended: at
    /// once when they are already.
    pub(crate) fn ended(&self) -> ShutdownSignal {
        let mut receiver = self.ended.subscribe();
        Box::pin(async move {
            // The sender lives as long as the server's shared state, which
            // every route holds while it waits; were it dropped, nothing
            // could end the streams any more.
            if receiver.wait_for(|ended| *ended).await.is_err() {
                std::future::pending::<()>().await;
            }
        })
    }
}

/// The output of `future`, or `None` when `ended` completes first. `future`
/// is polled first, so an output ready at the same time is kept.
pub(crate) async fn unless_ended<F: Future>(
    future: F,
    mut ended: ShutdownSignal,
) -> Option<F::Output> {
    let mut future = pin!(future);
    poll_fn(|context| {
        if let Poll::Ready(output) = future.as_mut().poll(context) {
            return Poll::Ready(Some(output));
        }
        ended.as_mut().poll(context).map(|()| None)
    })
    .await
}

/// The error a stream's body fails with when the shutdown ends it, so that
/// `hyper` closes the connection with no final frame, whatever its
/// keep-alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EndedByShutdown;

impl fmt::Display for EndedByShutdown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the server ended the stream as it shuts down")
    }
}

impl std::error::Error for EndedByShutdown {}
