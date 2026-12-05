//! Starting and closing the store, and the erasure of expired events that
//! runs between the two. Go: `memorystore/lifecycle.go`, the loop of
//! `memorystore/erase_expired.go` (`expiredErasure`), and
//! `internal/store/lifecycle.go` (`Lifecycle`) and `RunExpiredErasure`
//! with `ExpiredErasureInterval` (`internal/store/erase_expired.go`).

use std::fmt;
use std::sync::Weak;
use std::time::{Duration, Instant};

use gotoes::Clock;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use crate::store::Shared;
use crate::{Error, MemoryStore};

#[cfg(test)]
mod tests;

/// How long the erasure loop waits before each run, the first included.
/// Go: `store.ExpiredErasureInterval`, which its comment says was chosen.
const EXPIRED_ERASURE_INTERVAL: Duration = Duration::from_mins(1);

/// Whether the store serves live queries, and its erasure loop. Go:
/// `store.Lifecycle` and `expiredErasure`.
#[derive(Default)]
pub(crate) struct Lifecycle {
    phase: Phase,
    erasure: Option<JoinHandle<()>>,
}

/// Go: `lifecycleState`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    New,
    Started,
    Closed,
}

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

impl Lifecycle {
    /// The refusal of a live query, or `Ok` while the store is started.
    /// Go: `Lifecycle.LiveRefusal`.
    pub(crate) fn live_refusal(&self) -> Result<(), Error> {
        match self.phase {
            Phase::New => Err(Error::StoreNotStarted),
            Phase::Started => Ok(()),
            Phase::Closed => Err(Error::StoreClosed),
        }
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
        let mut lifecycle = self.shared().lifecycle();
        match lifecycle.phase {
            Phase::New => {}
            Phase::Started => return Err(StartError::AlreadyStarted),
            Phase::Closed => return Err(StartError::Closed),
        }
        let runtime = Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let clock = &self.shared().clock;
        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
        let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
        let shared = std::sync::Arc::downgrade(self.shared());
        let erasure = erase_expired_every_interval(shared, first_due, first_wait);
        lifecycle.erasure = Some(runtime.spawn(erasure));
        lifecycle.phase = Phase::Started;
        Ok(())
    }
}

impl<C> MemoryStore<C> {
    /// Ends every live stream, whose next item is
    /// [`Error::StreamClosed`], stops the erasure of expired events, and
    /// makes later live queries [`Error::StoreClosed`]. A run of the
    /// erasure in progress finishes first, and none starts after `close`
    /// has returned: the wait is for a lock the run holds only while it
    /// removes events in memory. `close` before `start` closes the store
    /// all the same, and a second `close` does nothing more. Appends and
    /// historical reads still work. Go: `Store.Close`.
    pub fn close(&self) {
        let shared = self.shared();
        let mut lifecycle = shared.lifecycle();
        lifecycle.phase = Phase::Closed;
        if let Some(erasure) = lifecycle.erasure.take() {
            erasure.abort();
        }
        shared.subscribers().close_all();
    }
}

/// The erasure loop: a run at each whole interval after `start` on the
/// store's clock, while the store is started, as Go's `time.NewTicker`
/// runs at a fixed rate. A run that comes late does not move the later
/// ones; after a run that lasts past one or more whole intervals, one run
/// follows at once, as a Go ticker keeps one tick for a late receiver and
/// drops the rest. Each run holds the lifecycle lock, so that `close`
/// waits for a run in progress and no run starts once the store is
/// closed. The loop ends when the store is closed, or at its next wake
/// once the store is dropped. Go: `RunExpiredErasure`.
/// `wait` is the wait for the run due at `due`, made by `start`.
async fn erase_expired_every_interval<C: Clock>(
    shared: Weak<Shared<C>>,
    mut due: Instant,
    mut wait: C::Sleep,
) {
    loop {
        wait.await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        if !run_if_started(&shared) {
            return;
        }
        due = next_due(due, shared.clock.instant());
        wait = shared
            .clock
            .sleep(due.saturating_duration_since(shared.clock.instant()));
    }
}

/// When the run after the one due at `due` is due, at `now`: the next
/// whole interval after `due`, or, when that has passed, the last whole
/// interval at or before `now`, which is then run at once.
fn next_due(due: Instant, now: Instant) -> Instant {
    let passed =
        now.saturating_duration_since(due).as_nanos() / EXPIRED_ERASURE_INTERVAL.as_nanos();
    let passed = u32::try_from(passed.max(1)).unwrap_or(u32::MAX);
    due + EXPIRED_ERASURE_INTERVAL.saturating_mul(passed)
}

/// One run of the erasure, if the store is still started; whether it was.
fn run_if_started<C: Clock>(shared: &Shared<C>) -> bool {
    let lifecycle = shared.lifecycle();
    if lifecycle.phase != Phase::Started {
        return false;
    }
    crate::erasure::erase_expired_at(&mut shared.write(), shared.clock.now());
    true
}
