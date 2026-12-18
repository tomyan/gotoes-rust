//! The window of a `LatestN` query: the events its stream will deliver
//! from the set the store selected when the query started (founder
//! decision 90; `PROTOCOL.md` sections 6 and 7). Go has none (its
//! `GO-FINDINGS.md` 31).

use std::num::NonZeroU32;

use time::OffsetDateTime;

use crate::Seq;

#[cfg(test)]
mod tests;

/// The window of a [`Start::LatestN`](crate::Start::LatestN) query: how
/// many events its stream will deliver from the set the store selected
/// when the query started, and the first and the last of them. It counts
/// what the stream delivers: after the filters, the upper bound and the
/// limit.
///
/// # Examples
///
/// The window of the three latest quotes, sequences 12 to 14:
///
/// ```
/// use std::num::NonZeroU32;
///
/// use gotoes::{Seq, StartWindow, WindowEnd};
/// use time::macros::datetime;
///
/// let first = WindowEnd {
///     seq: Seq::try_from(12)?,
///     created: datetime!(2026-12-18 09:00 UTC),
/// };
/// let last = WindowEnd {
///     seq: Seq::try_from(14)?,
///     created: datetime!(2026-12-18 09:05 UTC),
/// };
/// let window = StartWindow::Events {
///     count: NonZeroU32::new(3).ok_or("a count of 0")?,
///     first,
///     last,
/// };
/// assert_eq!(window.count(), 3);
/// assert_eq!(window.last(), Some(last));
/// assert_eq!(StartWindow::Empty.first(), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartWindow {
    /// The query selected no event.
    Empty,
    /// The query selected `count` events, from `first` to `last`.
    Events {
        /// How many events the stream will deliver from the set.
        count: NonZeroU32,
        /// The first of them.
        first: WindowEnd,
        /// The last of them, `first` when `count` is 1.
        last: WindowEnd,
    },
}

impl StartWindow {
    /// How many events the window holds: 0 for [`Empty`](Self::Empty).
    #[must_use]
    pub const fn count(&self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::Events { count, .. } => count.get(),
        }
    }

    /// The first event of the window; `None` when it is empty.
    #[must_use]
    pub const fn first(&self) -> Option<WindowEnd> {
        match self {
            Self::Empty => None,
            Self::Events { first, .. } => Some(*first),
        }
    }

    /// The last event of the window; `None` when it is empty.
    #[must_use]
    pub const fn last(&self) -> Option<WindowEnd> {
        match self {
            Self::Empty => None,
            Self::Events { last, .. } => Some(*last),
        }
    }
}

/// The first or the last event of a [`StartWindow`]: its sequence and its
/// creation time, as its `metadata.seq` and `metadata.created` hold them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowEnd {
    /// The event's sequence.
    pub seq: Seq,
    /// When the event was created.
    pub created: OffsetDateTime,
}
