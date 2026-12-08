//! A callback the store calls one value at a time on the Tokio runtime's
//! blocking pool: the reader failure handler and the health change
//! handler. Go calls `OnReaderError` and `OnHealthChange` on goroutines of
//! their own (`deliverReports`, `deliverChanges`) at commit d9c89c7.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// A callback, shared so that a call keeps the one it began with when
/// another is set meanwhile.
type Callback<T> = Arc<Mutex<Box<dyn FnMut(T) + Send>>>;

/// Where the store keeps one handler: none until one is set. Setting one
/// replaces the one before without waiting for a call of it. Calls are
/// made one at a time, in the order they are asked for, whichever of the
/// store's tasks asks: the reader and the erasure loop share the reader
/// failure handler, as Go's two senders share one channel read by one
/// goroutine (`deliverReports`).
pub(crate) struct Handler<T> {
    callback: Mutex<Option<Callback<T>>>,
    /// Held from before a call is handed to the blocking pool until it
    /// returns. Tokio's mutex is fair, so waiting callers take it in the
    /// order they asked, and a caller dropped while it waits hands nothing
    /// over.
    turn: tokio::sync::Mutex<()>,
}

impl<T> Default for Handler<T> {
    fn default() -> Self {
        Self {
            callback: Mutex::new(None),
            turn: tokio::sync::Mutex::new(()),
        }
    }
}

impl<T> fmt::Debug for Handler<T> {
    /// Whether a callback is set; a closure has nothing more to show.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = self
            .callback
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        formatter.write_str(if set { "set" } else { "none" })
    }
}

impl<T: Send + 'static> Handler<T> {
    /// Sets `handler`, in place of the one before.
    pub(crate) fn set(&self, handler: impl FnMut(T) + Send + 'static) {
        let callback: Callback<T> = Arc::new(Mutex::new(Box::new(handler)));
        *self.callback.lock().unwrap_or_else(PoisonError::into_inner) = Some(callback);
    }

    /// Calls the handler with `value` on a thread of the blocking pool and
    /// returns once the call has; with no handler, drops `value`. The call
    /// waits for the calls asked for before it to return. A handler that
    /// panics is taken as a call that returned: the pool's task catches
    /// the panic (founder decision 72). Dropping the future does not stop
    /// a call that has begun, or one already handed to the pool; one
    /// dropped while it waits for its turn makes no call.
    pub(crate) async fn call(&self, value: T) {
        let _turn = self.turn.lock().await;
        let callback = self
            .callback
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(callback) = callback else {
            return;
        };
        let call = tokio::task::spawn_blocking(move || {
            let mut handler = callback.lock().unwrap_or_else(PoisonError::into_inner);
            handler(value);
        });
        // A panic in the handler ends the call: there is nobody to report it
        // to, and the store goes on.
        let _ended = call.await;
    }
}

#[cfg(test)]
mod tests;
