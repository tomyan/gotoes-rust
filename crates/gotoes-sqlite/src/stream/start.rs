//! What a stream reports of where it started: [`QueryStart`] on
//! [`QueryStream`], as the memory store's stream reports it: the shared
//! stream's answers, which make an unresolved query again first.

use gotoes::{Clock, QueryStart, Seq, StartWindow};
use time::OffsetDateTime;

use crate::runtime::each_poll_blocking;
use crate::{Error, QueryStream};

impl<C: Clock> QueryStart for QueryStream<C> {
    type Error = Error;

    /// Where a read starts, fixed when the query was made: for `Now`, the
    /// highest sequence assigned then (a historical `Now` selects nothing);
    /// for `AfterSeq`, its sequence; for `LatestN(n)`, one below the first
    /// of the last `n` events the query selected, and the highest sequence
    /// assigned when it selected none (founder decision 94; Go's
    /// `cursorBeforeLatestN` gives the stored event before the first, or 0);
    /// for `LatestOfSchemaType`, one below its one boundary, `None` when it
    /// has none or the boundary is the first sequence, whatever the filters
    /// (founder decisions 92, 103 and 106); for any other start, `None`.
    /// The future completes when first polled.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed a live stream; [`Error::NotSupported`] for a
    /// snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        each_poll_blocking(self.inner.start_after()).await
    }

    /// The window of a `LatestN` read, fixed when the query was made: the
    /// latest `n` events it selected, then the oldest `limit` of them;
    /// on a live read, of the events stored then. `None` for any other
    /// start. The future completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        each_poll_blocking(self.inner.window()).await
    }

    /// The time a `Time` or `Interval` read starts from, fixed when the
    /// query was made: an `Interval` resolved at the store clock's time
    /// then, to the nanosecond. `None` for any other start. The future
    /// completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        each_poll_blocking(self.inner.start_time()).await
    }
}
