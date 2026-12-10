//! What the tests of several modules of this crate build.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gotoes::{Clock, Seq};
use time::OffsetDateTime;

/// The sequence `value`, which a test gives as 1 or more.
pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// A test clock: the system's wall time, monotonic time and waits, except
/// for a wall time or a monotonic time it is made with, which it reads
/// every time.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct HeldClock {
    /// The wall time it reads, if held.
    wall: Option<OffsetDateTime>,
    /// The monotonic time it reads, if held.
    instant: Option<Instant>,
}

impl HeldClock {
    /// A clock whose wall time is always `wall`.
    pub(crate) const fn wall_at(wall: OffsetDateTime) -> Self {
        Self {
            wall: Some(wall),
            instant: None,
        }
    }

    /// A clock whose monotonic time is always `instant`.
    pub(crate) const fn instant_at(instant: Instant) -> Self {
        Self {
            wall: None,
            instant: Some(instant),
        }
    }
}

impl Clock for HeldClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        self.wall.unwrap_or_else(OffsetDateTime::now_utc)
    }

    fn instant(&self) -> Instant {
        self.instant.unwrap_or_else(Instant::now)
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

/// A test clock whose wall reading, monotonic reading, or both, move on by
/// a step each time they are read, each counting its own readings; the
/// other is the system's. Its waits are real, and each is recorded.
#[derive(Debug, Clone)]
pub(crate) struct SteppingClock {
    /// The first wall reading and the step, if the wall time steps.
    wall: Option<(OffsetDateTime, Duration)>,
    /// The first monotonic reading and the step, if the monotonic time
    /// steps.
    instant: Option<(Instant, Duration)>,
    wall_readings: Arc<AtomicU32>,
    instant_readings: Arc<AtomicU32>,
    sleeps: Arc<Mutex<Vec<Duration>>>,
}

impl SteppingClock {
    /// A clock whose monotonic reading starts now and moves on by `step`
    /// at each reading.
    pub(crate) fn instant_step(step: Duration) -> Self {
        Self {
            wall: None,
            instant: Some((Instant::now(), step)),
            wall_readings: Arc::default(),
            instant_readings: Arc::default(),
            sleeps: Arc::default(),
        }
    }

    /// A clock whose wall reading starts at `start` and moves on by `step`
    /// at each reading.
    pub(crate) fn wall_step(start: OffsetDateTime, step: Duration) -> Self {
        Self {
            wall: Some((start, step)),
            instant: None,
            wall_readings: Arc::default(),
            instant_readings: Arc::default(),
            sleeps: Arc::default(),
        }
    }

    /// Every wait asked for, in order.
    pub(crate) fn sleeps(&self) -> Vec<Duration> {
        self.sleeps.lock().expect("lock").clone()
    }

    /// How many times the monotonic time has been read.
    pub(crate) fn instant_readings(&self) -> u32 {
        self.instant_readings.load(Ordering::SeqCst)
    }
}

impl Clock for SteppingClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        match self.wall {
            Some((start, step)) => start + step * self.wall_readings.fetch_add(1, Ordering::SeqCst),
            None => OffsetDateTime::now_utc(),
        }
    }

    fn instant(&self) -> Instant {
        match self.instant {
            Some((start, step)) => {
                start + step * self.instant_readings.fetch_add(1, Ordering::SeqCst)
            }
            None => Instant::now(),
        }
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        self.sleeps.lock().expect("lock").push(duration);
        tokio::time::sleep(duration)
    }
}
