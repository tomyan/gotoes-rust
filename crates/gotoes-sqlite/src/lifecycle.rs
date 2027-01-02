//! Starting and closing the store, and the erasure of expired events that
//! runs between the two, as the memory store's. Go:
//! `memorystore/lifecycle.go`. The lifecycle and its erasure loop (Go:
//! `internal/store/lifecycle.go` and `RunExpiredErasure`) are
//! `gotoes-localstore`'s [`Lifecycle`].

use std::fmt;
use std::sync::{Arc, MutexGuard, PoisonError};

use gotoes::Clock;
use gotoes_localstore::{EraseExpired, Lifecycle};
use time::OffsetDateTime;

use crate::SqliteStore;
use crate::common::store::Shared;
use crate::connection::StoreConnection;
use crate::health;
use crate::runtime::blocking;

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/lifecycle/tests.rs"]
mod tests;

/// Why [`SqliteStore::start`] did not start the store.
///
/// # Examples
///
/// ```
/// use gotoes_sqlite::{SqliteStore, StartError};
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// let store = SqliteStore::open_in_memory()?;
/// store.start()?;
/// assert_eq!(store.start(), Err(StartError::AlreadyStarted));
/// assert_eq!(
///     StartError::AlreadyStarted.to_string(),
///     "sqlite: store already started"
/// );
/// store.close();
/// # Ok::<(), Box<dyn std::error::Error>>(())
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
            Self::AlreadyStarted => "sqlite: store already started",
            Self::Closed => "sqlite: store closed; a closed store cannot be started",
            Self::NoRuntime => {
                "sqlite: start needs a Tokio runtime to run the erasure of expired events on"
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

impl<C: Clock + 'static> SqliteStore<C> {
    /// Makes the store serve live queries, and starts its erasure of
    /// expired events: until [`close`](Self::close), at each whole minute
    /// after `start` on the store's clock, it deletes every event whose
    /// expiry is more than five minutes past, in one transaction. A run
    /// that fails is rolled back and tried again at the next minute, and
    /// is reported through [`health`](gotoes::HealthReporter::health) as
    /// its doc says. Appends and historical reads do not need it. Go:
    /// `Store.Start`.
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
        blocking(|| shared.lifecycle().start(shared)).map_err(start_error)
    }
}

impl<C> SqliteStore<C> {
    /// Ends every live stream, whose next item is
    /// [`Error::StreamClosed`](crate::Error::StreamClosed), stops the
    /// erasure of expired events, and makes later live queries
    /// [`Error::StoreClosed`](crate::Error::StoreClosed). A run of the
    /// erasure in progress finishes first, and none starts after `close`
    /// has returned: the wait is for the store's lock, which the run holds
    /// while `SQLite` runs its one transaction. Then the health of failed
    /// runs is cleared, so that `health` is `Ok` once `close` has returned;
    /// the state changes at the clock's time then, if it was `Degraded`.
    /// `close` before `start` closes the store all the same, and a second
    /// `close` does nothing more. It does not close the database: appends
    /// and historical reads still work, and the database closes when the
    /// last handle and stream are dropped. Go: `Store.Close`.
    pub fn close(&self) {
        blocking(|| {
            let shared = self.shared();
            let mut lifecycle = shared.lifecycle();
            lifecycle.close();
            self.erasure().closed((self.now)(&shared.clock));
            shared.subscribers().close_all();
        });
    }
}

impl<C: Clock + 'static> EraseExpired for Shared<StoreConnection, C> {
    type Clock = C;

    fn clock(&self) -> &C {
        &self.clock
    }

    fn lifecycle(&self) -> MutexGuard<'_, Lifecycle> {
        Shared::lifecycle(self)
    }

    /// One run of the erasure at `now`, recorded in the store's erasure
    /// health: a run that succeeded at the clock's time after it; a failed
    /// run, rolled back and tried again at the next interval, with the age
    /// of the oldest event due measured at the clock's time after the
    /// failure, then recorded at the clock's time after the measure. Go:
    /// `eraseExpiredAndReport`.
    fn erase_expired(&self, now: OffsetDateTime) {
        blocking(|| self.erase_expired_here(now));
    }
}

impl<C: Clock> Shared<StoreConnection, C> {
    /// One run of the erasure of expired events at `now`, and its record
    /// in the store's health, on the caller's thread.
    fn erase_expired_here(&self, now: OffsetDateTime) {
        let mut database = self.database();
        let run = crate::erasure::erase_expired_at(&mut database.connection, now);
        let overdue = run
            .is_err()
            .then(|| health::overdue(&database.connection, self.clock.now()).ok());
        let erasure = Arc::clone(&database.erasure);
        drop(database);
        let mut health = erasure.lock().unwrap_or_else(PoisonError::into_inner);
        match overdue {
            None => health.succeeded(self.clock.now()),
            Some(overdue) => health.failed(overdue, self.clock.now(), self.clock.instant()),
        }
    }
}
