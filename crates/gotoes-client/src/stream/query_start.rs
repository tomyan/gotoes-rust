//! Where a query's stream starts, and its window (`gotoes::QueryStart`;
//! `MAPPING.md`, slices B6 and Q2).

use gotoes::{QueryStart, Seq, StartWindow};
use gotoes_protocol::{StartAt, StartLine};
use time::OffsetDateTime;

use super::QueryStream;
use crate::Error;
#[cfg(doc)]
use crate::UnsupportedReason;

/// Where a stream starts, and its window, as the first response's start
/// line or the first start frame gave them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    /// The sequence it starts after: `None` for 0 and for a start at no
    /// sequence.
    pub(super) after: Option<Seq>,
    /// The window of a `latest_n` query.
    pub(super) window: Option<StartWindow>,
    /// The `from_time` of a query that starts at a time.
    pub(super) time: Option<OffsetDateTime>,
    /// Whether the start was a sequence: `after` an integer, or the `id`
    /// not empty.
    pub(super) at_sequence: bool,
}

impl Started {
    /// Where the start line `start` has the query start.
    pub(super) fn of(start: StartLine) -> Self {
        Self {
            after: start.after.after(),
            window: start.data.window,
            time: start.data.from_time,
            at_sequence: start.after != StartAt::NoSequence,
        }
    }
}

impl QueryStart for QueryStream {
    type Error = Error;

    /// Where the stream starts: for a historical query, the `after` of
    /// its first response's start line (`PROTOCOL.md` section 6); for a
    /// live stream, the `id` of the start frame it received when it opened
    /// (section 7). `None` for 0, for null and for an empty `id`, which a
    /// server sends for a stream that does not start at a sequence. A
    /// resume or a reconnect does not change it. The future completes when
    /// first polled.
    ///
    /// # Errors
    ///
    /// The error of a stream that failed to open (a refusal, or a
    /// malformed start line or start frame), or of a live stream whose
    /// first frame was `gotoes.error`; [`Error::Response`] for a live
    /// stream whose first frame was not a start frame;
    /// [`Error::NotSupported`] with [`UnsupportedReason::SnapshotStart`]
    /// for a snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        self.start.clone().map(|started| started.after)
    }

    /// The window of a `latest_n` query: the window of its first
    /// response's start line, or of its first start frame; `None` for a
    /// query without `latest_n`. A resume or a reconnect does not change
    /// it. The future completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        self.start.clone().map(|started| started.window)
    }

    /// The time a `from_time` or `from_interval_ms` query starts from: the
    /// `from_time` of its first response's start line, or of its first
    /// start frame, the time the server's store compares with (founder
    /// decision 92); `None` for any other start. A resume or a reconnect
    /// does not change it. The future completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        self.start.clone().map(|started| started.time)
    }
}
