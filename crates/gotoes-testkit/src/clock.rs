//! A clock a test moves by hand. Go: `timeprovider.Mock`
//! (`timeprovider/provider.go`).

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use gotoes::{Clock, Instant};
use time::OffsetDateTime;
use time::macros::datetime;

#[cfg(test)]
mod tests;

/// What a [`ManualClock`], its clones and its sleeps share.
#[derive(Debug, Default)]
struct Shared {
    /// How far the clock has been moved.
    elapsed: Duration,
    /// Every duration a sleep was asked for, in order.
    requested: Vec<Duration>,
    /// The sleeps that have neither ended nor been dropped, by number.
    pending: BTreeMap<u64, Pending>,
    /// The number the next pending sleep is given.
    next_number: u64,
}

/// A sleep that has not ended: where it ends, and the task to wake then.
#[derive(Debug)]
struct Pending {
    end: Duration,
    waker: Option<Waker>,
}

/// A clock that stands still until a test moves it. Go:
/// `timeprovider.Mock`.
///
/// [`now`](Clock::now) is the start plus the time the clock has been
/// moved, and [`instant`](Clock::instant) is the [`Instant`] at which the
/// clock was made plus that time, so both move together and only when the
/// test moves them. A [`sleep`](Clock::sleep) ends when the clock is moved
/// to its end. A clone is the same clock: it shares the time and the
/// sleeps.
///
/// # Examples
///
/// A quote that expires in fifteen minutes, on a clock the test moves:
///
/// ```
/// use std::time::Duration;
///
/// use gotoes::Clock;
/// use gotoes_testkit::ManualClock;
///
/// let clock = ManualClock::default();
/// let expires = clock.now() + Duration::from_secs(15 * 60);
///
/// clock.advance(Duration::from_secs(16 * 60));
///
/// assert!(clock.now() > expires);
/// ```
#[derive(Clone)]
pub struct ManualClock {
    start: OffsetDateTime,
    start_instant: Instant,
    shared: Arc<Mutex<Shared>>,
}

impl ManualClock {
    /// The time [`ManualClock::default`] starts at: 2026-12-03 09:30 UTC.
    pub const DEFAULT_START: OffsetDateTime = datetime!(2026-12-03 09:30 UTC);

    /// A clock at `start`, which stays there until it is moved.
    #[must_use]
    pub fn new(start: OffsetDateTime) -> Self {
        Self {
            start,
            start_instant: Instant::now(),
            shared: Arc::new(Mutex::new(Shared::default())),
        }
    }

    /// The same clock with its [`instant`](Clock::instant) counted from
    /// `instant` in place of the `Instant` at which it was made: a clock
    /// whose monotonic time is behind or ahead of the system's. Only the
    /// clock returned, and the clones made of it, count from `instant`:
    /// a clone made before keeps the start it had, while it still shares
    /// the time moved and the sleeps.
    #[must_use]
    pub fn with_start_instant(mut self, instant: Instant) -> Self {
        self.start_instant = instant;
        self
    }

    /// Moves the clock on by `duration` and wakes every sleep whose end it
    /// has reached; the other sleeps stay pending. Go: `Mock.Advance`,
    /// which moves the clock back when given a negative duration; a
    /// `Duration` cannot be negative.
    pub fn advance(&self, duration: Duration) {
        let woken: Vec<Waker> = {
            let mut shared = self.lock();
            shared.elapsed = shared.elapsed.saturating_add(duration);
            let elapsed = shared.elapsed;
            let ended: Vec<u64> = shared
                .pending
                .iter()
                .filter(|(_, pending)| pending.end <= elapsed)
                .map(|(number, _)| *number)
                .collect();
            ended
                .into_iter()
                .filter_map(|number| shared.pending.remove(&number))
                .filter_map(|pending| pending.waker)
                .collect()
        };
        woken.into_iter().for_each(Waker::wake);
    }

    /// Moves the clock on to `time`; a `time` at or before the clock's
    /// time leaves it where it is, so the clock never goes back. Go:
    /// `Mock.Set`.
    pub fn advance_to(&self, time: OffsetDateTime) {
        let ahead = time - self.now();
        if let Ok(duration) = Duration::try_from(ahead) {
            self.advance(duration);
        }
    }

    /// The number of sleeps that have neither ended nor been dropped. Go:
    /// `Mock.PendingTimers`, whose timers that have fired or been stopped
    /// are not counted.
    #[must_use]
    pub fn pending_sleeps(&self) -> usize {
        self.lock().pending.len()
    }

    /// Every duration a sleep was asked for, in the order asked.
    #[must_use]
    pub fn requested_sleeps(&self) -> Vec<Duration> {
        self.lock().requested.clone()
    }

    fn elapsed(&self) -> Duration {
        self.lock().elapsed
    }

    /// The shared state. A test that panicked while holding the lock has
    /// already failed, so a poisoned lock is read as it was left.
    fn lock(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for ManualClock {
    /// A clock at [`ManualClock::DEFAULT_START`].
    fn default() -> Self {
        Self::new(Self::DEFAULT_START)
    }
}

impl fmt::Debug for ManualClock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ManualClock")
            .field("now", &self.now())
            .field("pending_sleeps", &self.pending_sleeps())
            .finish()
    }
}

impl Clock for ManualClock {
    type Sleep = ManualSleep;

    fn now(&self) -> OffsetDateTime {
        let elapsed = time::Duration::try_from(self.elapsed()).unwrap_or(time::Duration::MAX);
        self.start.saturating_add(elapsed)
    }

    fn instant(&self) -> Instant {
        self.start_instant + self.elapsed()
    }

    fn sleep(&self, duration: Duration) -> ManualSleep {
        let mut shared = self.lock();
        shared.requested.push(duration);
        let end = shared.elapsed.saturating_add(duration);
        let number = (!duration.is_zero()).then(|| {
            let number = shared.next_number;
            shared.next_number += 1;
            shared.pending.insert(number, Pending { end, waker: None });
            number
        });
        ManualSleep {
            number,
            end,
            shared: Arc::clone(&self.shared),
        }
    }
}

/// A sleep of a [`ManualClock`]: ready once the clock has been moved to
/// its end, and at once when its duration is zero. Dropping it is Go's
/// `Timer.Stop`: it is no longer pending.
#[must_use = "a sleep does nothing unless it is awaited"]
pub struct ManualSleep {
    /// The sleep's number among the pending sleeps, or `None` once it has
    /// ended (or for a sleep of zero, which never pends).
    number: Option<u64>,
    end: Duration,
    shared: Arc<Mutex<Shared>>,
}

impl fmt::Debug for ManualSleep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ManualSleep")
            .field("end", &self.end)
            .field("ended", &self.number.is_none())
            .finish_non_exhaustive()
    }
}

impl Future for ManualSleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = &mut *self;
        let mut shared = lock(&this.shared);
        if shared.elapsed >= this.end {
            if let Some(number) = this.number.take() {
                shared.pending.remove(&number);
            }
            return Poll::Ready(());
        }
        if let Some(pending) = this
            .number
            .and_then(|number| shared.pending.get_mut(&number))
        {
            pending.waker = Some(context.waker().clone());
        }
        Poll::Pending
    }
}

impl Drop for ManualSleep {
    fn drop(&mut self) {
        if let Some(number) = self.number.take() {
            lock(&self.shared).pending.remove(&number);
        }
    }
}
