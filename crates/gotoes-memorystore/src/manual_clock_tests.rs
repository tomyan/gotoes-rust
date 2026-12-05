//! A clock the tests move by hand, so that the store's time and its
//! erasure loop's waits are the test's to set, with no knob in library
//! code. It plays the part of Go's `timeprovider.Mock` for the tests of
//! this crate; it is a copy of `gotoes`'s own test clock
//! (`gotoes/src/manual_clock_tests.rs`), and `gotoes-testkit` will hold
//! the shared one.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use time::OffsetDateTime;
use time::macros::datetime;

use gotoes::Clock;

/// What a [`ManualClock`] and its sleeps share.
#[derive(Debug)]
struct Shared {
    /// How far the clock has been moved.
    elapsed: Duration,
    /// Every duration a sleep was asked for, in order.
    requested: Vec<Duration>,
    /// The sleeps waiting to be woken.
    wakers: Vec<Waker>,
}

/// A clock that stands still until [`advance`](Self::advance) moves it.
#[derive(Debug, Clone)]
pub(crate) struct ManualClock {
    start_wall: OffsetDateTime,
    start_instant: Instant,
    shared: Arc<Mutex<Shared>>,
}

impl ManualClock {
    /// A clock at 2026-12-03 09:30 UTC.
    pub(crate) fn new() -> Self {
        Self {
            start_wall: datetime!(2026-12-03 09:30 UTC),
            start_instant: Instant::now(),
            shared: Arc::new(Mutex::new(Shared {
                elapsed: Duration::ZERO,
                requested: Vec::new(),
                wakers: Vec::new(),
            })),
        }
    }

    /// A clock at 2026-12-03 09:30 UTC whose instant is `lag` before the
    /// system's: a clock that has fallen behind real time.
    pub(crate) fn behind(lag: Duration) -> Self {
        let clock = Self::new();
        Self {
            start_instant: clock
                .start_instant
                .checked_sub(lag)
                .expect("an instant before the system's"),
            ..clock
        }
    }

    /// Moves the clock on by `duration` and wakes every sleep.
    pub(crate) fn advance(&self, duration: Duration) {
        let wakers = {
            let mut shared = self.shared.lock().unwrap();
            shared.elapsed += duration;
            std::mem::take(&mut shared.wakers)
        };
        wakers.into_iter().for_each(Waker::wake);
    }

    /// Every duration a sleep was asked for, in order.
    pub(crate) fn requested(&self) -> Vec<Duration> {
        self.shared.lock().unwrap().requested.clone()
    }

    fn elapsed(&self) -> Duration {
        self.shared.lock().unwrap().elapsed
    }
}

impl Clock for ManualClock {
    type Sleep = ManualSleep;

    fn now(&self) -> OffsetDateTime {
        self.start_wall + self.elapsed()
    }

    fn instant(&self) -> Instant {
        self.start_instant + self.elapsed()
    }

    fn sleep(&self, duration: Duration) -> ManualSleep {
        let mut shared = self.shared.lock().unwrap();
        shared.requested.push(duration);
        ManualSleep {
            until: shared.elapsed + duration,
            shared: Arc::clone(&self.shared),
        }
    }
}

/// A sleep of a [`ManualClock`]: ready once the clock has been moved to
/// its end.
#[derive(Debug)]
pub(crate) struct ManualSleep {
    until: Duration,
    shared: Arc<Mutex<Shared>>,
}

impl Future for ManualSleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut shared = self.shared.lock().unwrap();
        if shared.elapsed >= self.until {
            return Poll::Ready(());
        }
        shared.wakers.push(context.waker().clone());
        Poll::Pending
    }
}
