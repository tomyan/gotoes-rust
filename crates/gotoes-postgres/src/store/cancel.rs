//! The cancel request sent when an append's future is dropped (founder
//! decision 7, 2026-12-03). Go's lib/pq does the same when a call's
//! context ends while a statement runs (`watchCancel`, v1.10.9,
//! `conn_go18.go`): it sends a cancel request on a connection of its own,
//! marks the call's connection bad and closes it.

use std::sync::Arc;
use std::time::Duration;

use tokio_postgres::CancelToken;

use crate::ConnectionSource;
use crate::connector::Connector;

/// The deadline of the whole cancel request. lib/pq's
/// `watchCancelDialContextTimeout` (v1.10.9, `conn_go18.go:14`) is 10 s and
/// bounds only the request's dial (`conn_go18.go:123,152`); its TLS step,
/// send and read have no deadline (`:162-181`). Bounding the rest is this
/// port's choice, with Go's number.
const CANCEL_DEADLINE: Duration = Duration::from_secs(10);

/// The connection of an append that may be running a statement.
///
/// Dropped while armed, it takes the connection, which by then it holds
/// alone, and spawns a task that sends the server a cancel request for the
/// connection's backend, waiting at most [`CANCEL_DEADLINE`], and then
/// discards the connection through its source, so that it is never given
/// out again, whether or not the request reached the server, and whether
/// the task ends, panics or is dropped with its runtime.
/// Closing it also deallocates any statement a dropped prepare left on it.
/// Outside a Tokio runtime there is no task to spawn: no request is sent,
/// and the connection is discarded at once.
///
/// The append borrows the connection through its own [`Arc`], which it
/// must declare after the guard, so that a drop releases it before the
/// guard's drop runs.
pub(super) struct CancelOnDrop<C: Send + Sync + 'static> {
    /// The connection; taken by the drop.
    connection: Option<Arc<C>>,
    /// The driver's token for the connection's backend.
    token: CancelToken,
    /// The store's settings and TLS choice, with which the request is sent.
    connector: Connector,
    /// How the connection is discarded: the source's `discard`.
    discard: fn(C),
    /// Whether a drop cancels.
    armed: bool,
}

impl<C: Send + Sync + 'static> CancelOnDrop<C> {
    /// Holds `connection` of the source `S`, armed; a cancel request goes
    /// with `connector`'s settings and TLS choice.
    pub(super) fn of<S: ConnectionSource<Connection = C>>(
        connection: Arc<C>,
        connector: &Connector,
    ) -> Self {
        let token = S::client(&connection).cancel_token();
        Self {
            connection: Some(connection),
            token,
            connector: connector.clone(),
            discard: S::discard,
            armed: true,
        }
    }

    /// Lets the connection go back to its source, with no cancel request,
    /// when the guard drops: the append has returned, so no statement of
    /// it runs.
    pub(super) fn disarm(&mut self) {
        self.armed = false;
    }
}

impl<C: Send + Sync + 'static> Drop for CancelOnDrop<C> {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        if !self.armed {
            return;
        }
        // The append's own `Arc` is declared after the guard and is gone,
        // so this one is the last. Were it not, the connection would go
        // back to its source when the last one drops.
        let Ok(connection) = Arc::try_unwrap(connection) else {
            return;
        };
        let discard = self.discard;
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            discard(connection);
            return;
        };
        let request = self.connector.cancel(self.token.clone());
        let held = Discarding {
            connection: Some(connection),
            discard,
        };
        runtime.spawn(async move {
            // The caller has gone, so a failed or late request has no one
            // to be reported to. `held` discards the connection when the
            // task ends, and also when the task is dropped before it ends
            // (a runtime shutting down) or panics.
            let _ = tokio::time::timeout(CANCEL_DEADLINE, request).await;
            drop(held);
        });
    }
}

/// A connection that is discarded through its source when this is
/// dropped, however that happens.
struct Discarding<C> {
    /// The connection; taken by the drop.
    connection: Option<C>,
    /// The source's `discard`.
    discard: fn(C),
}

impl<C> Drop for Discarding<C> {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.take() {
            (self.discard)(connection);
        }
    }
}
