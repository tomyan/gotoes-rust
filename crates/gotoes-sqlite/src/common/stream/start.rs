//! What a stream reports of where it started: [`QueryStart`] on
//! the shared stream, as the memory store's stream reports it, after making
//! an unresolved query again.

use gotoes::{Clock, QueryStart, Seq, StartWindow};
use time::OffsetDateTime;

use super::SharedStream;
use crate::Error;
use crate::common::database::Database;

impl<D: Database + Send, C: Clock> QueryStart for SharedStream<D, C> {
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
        let opened = self.retried()?;
        opened.start_after().await.map_err(Error::from_local)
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
        let opened = self.retried()?;
        opened.window().await.map_err(Error::from_local)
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
        let opened = self.retried()?;
        opened.start_time().await.map_err(Error::from_local)
    }
}
