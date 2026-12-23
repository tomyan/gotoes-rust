//! Where a query's stream started: what `gotoes::QueryStart` reports
//! (founder decisions 77, 90 and 92). Go keeps the start to itself.

use gotoes::{Seq, StartWindow};
use time::OffsetDateTime;

/// Where a stream started, once its start is resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    /// The sequence the stream starts after.
    pub(crate) after: Option<Seq>,
    /// The window of a `LatestN` query.
    pub(crate) window: Option<StartWindow>,
    /// The time of a `Time` start, an `Interval` start resolved, rounded
    /// to the microsecond as the read compares it.
    pub(crate) time: Option<OffsetDateTime>,
}

impl Started {
    /// A start after `after`, with no window and no time: a `Now` read's.
    pub(crate) const fn after(after: Option<Seq>) -> Self {
        Self {
            after,
            window: None,
            time: None,
        }
    }
}
