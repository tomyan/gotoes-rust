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
/// replaces the one before without waiting for a call of it.
pub(crate) struct Handler<T>(Mutex<Option<Callback<T>>>);

impl<T> Default for Handler<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> fmt::Debug for Handler<T> {
    /// Whether a callback is set; a closure has nothing more to show.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = self
            .0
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
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(callback);
    }

    /// Calls the handler with `value` on a thread of the blocking pool and
    /// returns once the call has; with no handler, drops `value`. A handler
    /// that panics is taken as a call that returned: the pool's task
    /// catches the panic (founder decision 72). Dropping the future does
    /// not stop a call that has begun, or one already handed to the pool.
    pub(crate) async fn call(&self, value: T) {
        let callback = self
            .0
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
