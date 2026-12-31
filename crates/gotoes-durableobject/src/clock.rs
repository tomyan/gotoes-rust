//! The store's default clock on Workers: the time from JavaScript's
//! `Date`, the monotonic time from `performance.now()`, and a sleep on
//! `setTimeout`, which works on Workers where `gotoes::SystemClock`'s
//! sleep panics (slice DO1).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use gotoes::{Clock, Instant};
use time::OffsetDateTime;
use worker::Delay;
use worker::send::SendFuture;

#[cfg(test)]
mod tests;

/// The clock of a store on Workers, and the Durable Object store's default
/// clock.
///
/// `now` reads JavaScript's `Date` and `instant` its `performance.now()`
/// (through `time` and `gotoes::Instant`, which read them on wasm32).
/// `sleep` waits on JavaScript's `setTimeout`. On Workers deployed, both
/// times advance only across I/O, not while synchronous code runs (slice
/// DO1's report, point 5).
///
/// # Examples
///
/// ```
/// use gotoes::Clock;
/// use gotoes_durableobject::WorkersClock;
///
/// let clock = WorkersClock;
/// assert!(clock.now().year() >= 2026);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkersClock;

impl Clock for WorkersClock {
    type Sleep = WorkersSleep;

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }

    /// A sleep of `duration`, rounded up to a whole millisecond.
    ///
    /// # Aborts
    ///
    /// Outside wasm32, its future, for a duration above zero, aborts the
    /// process when first polled: its first `worker::Delay` builds its
    /// JavaScript callback, and `wasm-bindgen`'s native stand-in for that
    /// panics inside an `extern "C"` function, which cannot unwind, so no
    /// caller can catch it. A sleep of zero makes no `Delay` and is ready at
    /// once.
    fn sleep(&self, duration: Duration) -> WorkersSleep {
        WorkersSleep {
            remaining: whole_millis(duration),
            step: None,
        }
    }
}

/// [`WorkersClock::sleep`]'s future: ready once its duration has passed.
///
/// It waits on JavaScript's `setTimeout`, which takes whole milliseconds as
/// a 32-bit integer, so the duration is rounded up to the next whole
/// millisecond and waited in steps of at most [`i32::MAX`] milliseconds
/// (about 24.8 days), one after another, so that no step is cut short.
#[must_use = "a sleep does nothing unless it is awaited"]
pub struct WorkersSleep {
    /// The milliseconds left to wait after the step in progress.
    remaining: u64,
    /// The step in progress: a `setTimeout`, held on the one thread a
    /// Worker runs on.
    step: Option<Pin<Box<SendFuture<Delay>>>>,
}

/// `duration` in whole milliseconds, rounded up.
fn whole_millis(duration: Duration) -> u64 {
    let millis =
        duration.as_millis() + u128::from(!duration.subsec_nanos().is_multiple_of(1_000_000));
    u64::try_from(millis).unwrap_or(u64::MAX)
}

/// The next step of a wait with `remaining` milliseconds left: the step,
/// at most [`i32::MAX`] milliseconds, and what is left after it.
fn next_step(remaining: u64) -> (u64, u64) {
    let longest = u64::from(i32::MAX.unsigned_abs());
    let step = remaining.min(longest);
    (step, remaining - step)
}

impl Future for WorkersSleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        loop {
            let waiting = self.step.as_mut().map(|step| step.as_mut().poll(context));
            if waiting.is_some_and(|step| step.is_pending()) {
                return Poll::Pending;
            }
            self.step = None;
            if self.remaining == 0 {
                return Poll::Ready(());
            }
            let (step, remaining) = next_step(self.remaining);
            self.remaining = remaining;
            let delay = Delay::from(Duration::from_millis(step));
            self.step = Some(Box::pin(SendFuture::new(delay)));
        }
    }
}

impl fmt::Debug for WorkersSleep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkersSleep")
            .field("remaining", &self.remaining)
            .field("waiting", &self.step.is_some())
            .finish()
    }
}
