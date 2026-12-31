//! Whether a store serves live queries, and its erasure of expired events,
//! which runs between `start` and `close`. Go: `internal/store/lifecycle.go`
//! (`Lifecycle`, `lifecycleState`), the loop of
//! `memorystore/erase_expired.go` (`expiredErasure`), and
//! `RunExpiredErasure` with `ExpiredErasureInterval`
//! (`internal/store/erase_expired.go`).

use std::fmt;
use std::sync::{Arc, MutexGuard, Weak};

use gotoes::expired_erasure::INTERVAL;
use gotoes::{Clock, Instant};
use time::OffsetDateTime;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use crate::{Error, StartError};

#[cfg(test)]
mod tests;

/// What the erasure loop asks of the state a store's handles share: its
/// clock, its lifecycle lock, and one run of its erasure of expired events.
/// The store implements it on that state; the loop holds it weakly.
pub trait EraseExpired: Send + Sync + 'static {
    /// The store's clock.
    type Clock: Clock + 'static;

    /// The clock the loop schedules its runs by and reads `now` from.
    fn clock(&self) -> &Self::Clock;

    /// The store's lifecycle, locked: the loop holds it for each run, so
    /// that `close` waits for a run in progress.
    fn lifecycle(&self) -> MutexGuard<'_, Lifecycle>;

    /// One run of the store's erasure of the events erasable at `now`
    /// ([`gotoes::EventMetadata::is_erasable`]).
    fn erase_expired(&self, now: OffsetDateTime);
}

/// Whether a store serves live queries, and its erasure loop. Go:
/// `store.Lifecycle` and `expiredErasure`.
///
/// The store holds it under its own lock: a live query holds that lock
/// from [`ensure_live`](Self::ensure_live) to its registration, so that
/// `close` cannot pass between them, and the loop holds it for a run.
///
/// # Examples
///
/// ```
/// use gotoes_localstore::{Error, Lifecycle};
///
/// let mut lifecycle = Lifecycle::default();
/// assert_eq!(lifecycle.ensure_live::<std::convert::Infallible>(), Err(Error::StoreNotStarted));
/// lifecycle.close();
/// assert_eq!(lifecycle.ensure_live::<std::convert::Infallible>(), Err(Error::StoreClosed));
/// ```
#[derive(Default)]
pub struct Lifecycle {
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

impl Lifecycle {
    /// A lifecycle that is started, serving live queries, with no erasure
    /// loop: for a store whose erasure of expired events runs another way,
    /// as the Durable Object store's runs on the object's alarm. Its
    /// [`start`](Self::start) is refused as [`StartError::AlreadyStarted`],
    /// and [`close`](Self::close) closes it as any other.
    #[must_use]
    pub const fn live_only() -> Self {
        Self {
            phase: Phase::Started,
            erasure: None,
        }
    }

    /// `Ok(())` while started, so that a live query may be served;
    /// [`Error::StoreNotStarted`] before `start` and [`Error::StoreClosed`]
    /// after `close`. Go: `Lifecycle.LiveRefusal`.
    ///
    /// # Errors
    ///
    /// As above, whenever the lifecycle is not started.
    pub fn ensure_live<E>(&self) -> Result<(), Error<E>> {
        match self.phase {
            Phase::New => Err(Error::StoreNotStarted),
            Phase::Started => Ok(()),
            Phase::Closed => Err(Error::StoreClosed),
        }
    }

    /// Starts the erasure of `store`'s expired events: until
    /// [`close`](Self::close), a run at each whole interval
    /// ([`gotoes::expired_erasure::INTERVAL`]) after this call on the
    /// store's clock. The loop runs on a task of the caller's Tokio
    /// runtime, and ends at its next wake once `store` is dropped. The
    /// first wait is made here, so a clock that cannot wait on the
    /// caller's runtime fails in this call: [`gotoes::SystemClock`]'s
    /// sleep panics on a runtime built without its timer. Go:
    /// `Lifecycle.Start` and `RunExpiredErasure`.
    ///
    /// # Errors
    ///
    /// [`StartError::AlreadyStarted`] or [`StartError::Closed`] for a
    /// lifecycle started or closed before; [`StartError::NoRuntime`] when
    /// called outside a Tokio runtime. The lifecycle is then as it was.
    pub fn start<S: EraseExpired>(&mut self, store: &Arc<S>) -> Result<(), StartError> {
        match self.phase {
            Phase::New => {}
            Phase::Started => return Err(StartError::AlreadyStarted),
            Phase::Closed => return Err(StartError::Closed),
        }
        let runtime = Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let clock = store.clock();
        let first_due = clock.instant() + INTERVAL;
        let first_wait = clock.sleep(INTERVAL);
        let erasure = erase_expired_every_interval(Arc::downgrade(store), first_due, first_wait);
        self.erasure = Some(runtime.spawn(erasure));
        self.phase = Phase::Started;
        Ok(())
    }

    /// Closes the lifecycle, whatever its phase, and aborts the loop's
    /// task. A run in progress holds the store's lifecycle lock, which the
    /// caller holds here, so it has finished. A second `close` does nothing
    /// more. Go: `Lifecycle.Close`.
    pub fn close(&mut self) {
        self.phase = Phase::Closed;
        if let Some(erasure) = self.erasure.take() {
            erasure.abort();
        }
    }
}

impl fmt::Debug for Lifecycle {
    /// Writes the phase: new, started or closed.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Lifecycle")
            .field("phase", &self.phase)
            .finish_non_exhaustive()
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
async fn erase_expired_every_interval<S: EraseExpired>(
    store: Weak<S>,
    mut due: Instant,
    mut wait: <S::Clock as Clock>::Sleep,
) {
    loop {
        wait.await;
        let Some(store) = store.upgrade() else {
            return;
        };
        if !run_if_started(store.as_ref()) {
            return;
        }
        let clock = store.clock();
        due = next_due(due, clock.instant());
        wait = clock.sleep(due.saturating_duration_since(clock.instant()));
    }
}

/// When the run after the one due at `due` is due, at `now`: the next
/// whole interval after `due`, or, when that has passed, the last whole
/// interval at or before `now`, which is then run at once.
fn next_due(due: Instant, now: Instant) -> Instant {
    let passed = now.saturating_duration_since(due).as_nanos() / INTERVAL.as_nanos();
    let passed = u32::try_from(passed.max(1)).unwrap_or(u32::MAX);
    due + INTERVAL.saturating_mul(passed)
}

/// One run of the erasure, if the store is still started; whether it was.
fn run_if_started<S: EraseExpired>(store: &S) -> bool {
    let lifecycle = store.lifecycle();
    if lifecycle.phase != Phase::Started {
        return false;
    }
    store.erase_expired(store.clock().now());
    true
}
