//! Starting and closing the store, and the erasure of expired events that
//! runs between the two. Go: `memorystore/lifecycle.go`. The lifecycle and
//! its erasure loop (Go: `internal/store/lifecycle.go` and
//! `RunExpiredErasure`) are `gotoes-localstore`'s [`Lifecycle`].

use std::fmt;
use std::sync::MutexGuard;

use gotoes::Clock;
use gotoes_localstore::{EraseExpired, Lifecycle};
use time::OffsetDateTime;

use crate::MemoryStore;
use crate::store::Shared;

#[cfg(test)]
mod tests;

/// Why [`MemoryStore::start`] did not start the store.
///
/// # Examples
///
/// ```
/// use gotoes_memorystore::{MemoryStore, StartError};
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// let store = MemoryStore::new();
/// store.start()?;
/// assert_eq!(store.start(), Err(StartError::AlreadyStarted));
/// assert_eq!(
///     StartError::AlreadyStarted.to_string(),
///     "memorystore: store already started"
/// );
/// store.close();
/// # Ok::<(), StartError>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StartError {
    /// The store was started before.
    AlreadyStarted,
    /// The store was closed; a closed store is not started again.
    Closed,
    /// `start` was called outside a Tokio runtime, which the erasure of
    /// expired events runs on.
    NoRuntime,
}

impl fmt::Display for StartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AlreadyStarted => "memorystore: store already started",
            Self::Closed => "memorystore: store closed; a closed store cannot be started",
            Self::NoRuntime => {
                "memorystore: start needs a Tokio runtime to run the erasure of expired events on"
            }
        })
    }
}

impl std::error::Error for StartError {}

/// The refusal of `gotoes-localstore`'s lifecycle as this store's: the
/// variant of the same name.
pub(crate) const fn start_error(error: gotoes_localstore::StartError) -> StartError {
    use gotoes_localstore::StartError as Local;
    match error {
        Local::AlreadyStarted => StartError::AlreadyStarted,
        Local::Closed => StartError::Closed,
        Local::NoRuntime => StartError::NoRuntime,
    }
}

impl<C: Clock + 'static> MemoryStore<C> {
    /// Makes the store serve live queries, and starts its erasure of
    /// expired events: until [`close`](Self::close), at each whole minute
    /// after `start` on the store's clock, it removes every event whose
    /// expiry is more than five minutes past, with its idempotency key.
    /// Appends and historical reads do not need it. Go: `Store.Start`.
    ///
    /// The erasure runs on a task of the caller's Tokio runtime, and ends
    /// at its next wake once every handle and stream of the store is
    /// dropped. If that runtime shuts down first, the erasure stops. The
    /// first wait is made here, so a clock that cannot wait on the
    /// caller's runtime fails in this call: [`gotoes::SystemClock`]'s
    /// sleep panics on a runtime built without its timer, as
    /// `tokio::time::sleep` does.
    ///
    /// # Errors
    ///
    /// [`StartError::AlreadyStarted`] or [`StartError::Closed`] for a
    /// store started or closed before; [`StartError::NoRuntime`] when
    /// called outside a Tokio runtime. The store is then as it was.
    pub fn start(&self) -> Result<(), StartError> {
        let shared = self.shared();
        shared.lifecycle().start(shared).map_err(start_error)
    }
}

impl<C> MemoryStore<C> {
    /// Ends every live stream, whose next item is
    /// [`Error::StreamClosed`](crate::Error::StreamClosed), stops the
    /// erasure of expired events, and makes later live queries
    /// [`Error::StoreClosed`](crate::Error::StoreClosed). A run of the
    /// erasure in progress finishes first, and none starts after `close`
    /// has returned: the wait is for a lock the run holds only while it
    /// removes events in memory. `close` before `start` closes the store
    /// all the same, and a second `close` does nothing more. Appends and
    /// historical reads still work. Go: `Store.Close`.
    pub fn close(&self) {
        let shared = self.shared();
        let mut lifecycle = shared.lifecycle();
        lifecycle.close();
        shared.subscribers().close_all();
    }
}

impl<C: Clock + 'static> EraseExpired for Shared<C> {
    type Clock = C;

    fn clock(&self) -> &C {
        &self.clock
    }

    fn lifecycle(&self) -> MutexGuard<'_, Lifecycle> {
        Shared::lifecycle(self)
    }

    /// One run of the erasure at `now`; the count is not reported.
    fn erase_expired(&self, now: OffsetDateTime) {
        crate::erasure::erase_expired_at(&mut self.write(), now);
    }
}
