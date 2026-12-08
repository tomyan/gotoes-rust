//! What the tests of several modules of this crate build.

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
