//! A moment as the store records it: Go's `time.Time` from `time.Now()`.

use std::time::Instant;

use gotoes::Clock;
use time::OffsetDateTime;

/// A moment read from both clocks: the wall clock, which a person reads,
/// and the monotonic clock, which measures how long a problem has lasted.
/// Go's `time.Time` from `time.Now()`, which carries both readings
/// (founder decision 29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Timestamp {
    /// The wall-clock reading.
    pub(crate) wall: OffsetDateTime,
    /// The monotonic reading.
    pub(crate) monotonic: Instant,
}

impl Timestamp {
    /// Now by `clock`, read on both of its clocks.
    pub(crate) fn read<C: Clock>(clock: &C) -> Self {
        Self {
            wall: clock.now(),
            monotonic: clock.instant(),
        }
    }
}
