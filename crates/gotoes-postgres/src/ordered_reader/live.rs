//! The ordered reader as a live stream uses it: to resolve the stream's
//! start once, at its first poll, and to read the table below the
//! buffer's floor a page at a time. Go: `startLive`, `startAt` and
//! `nextBatchBelow` (`ordered_reader.go`) and `startLive`
//! (`live_start.go`) at commit d9c89c7, for a ready reader.

use gotoes::{Clock, Event, Seq, Start};
use time::OffsetDateTime;

use super::OrderedReader;
use crate::{ConnectionSource, Error};

impl<S, C> OrderedReader<S, C> {
    /// Every matching event at or below it has been delivered; `None`
    /// before the first sequence.
    pub(crate) fn position(&self) -> Option<Seq> {
        Seq::try_from(self.position).ok()
    }

    /// Moves the position to `seq`: the stream delivered the event there
    /// from its buffer. A delivered event that `read` is counted against
    /// the limit; one that did not read is an error, which is not counted.
    pub(crate) fn deliver_at(&mut self, seq: Seq, read: bool) {
        self.position = seq.get();
        if read {
            self.count(1);
        }
    }

    /// What the stream selects.
    pub(crate) const fn selection(&self) -> &super::Selection {
        &self.selection
    }
}

impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
    /// The time the stream judges expiry at: the store clock's now.
    pub(crate) fn now(&self) -> OffsetDateTime {
        self.store.timestamp().wall
    }

    /// Resolves the stream's start once: `Now` at `bound`; `LatestN` before
    /// the n-th latest matching event at or below `bound`, or at `bound`
    /// when none matches (founder decision 94);
    /// `LatestOfSchemaType` from the latest event of the type at or below
    /// `bound` that any filter accepts with its schema types left out,
    /// reporting its `boundary_start` (founder decisions 92 and 103); any
    /// other start where it says.
    /// `bound` is the reader's watermark when the stream opened, `None`
    /// when it covered no sequence, which has no event at or below it: a
    /// `LatestN` stream then starts before the first sequence, and a
    /// `LatestOfSchemaType` stream has no boundary, as Go's has none with
    /// a bound of 0. Go: `bufferedLiveStream.startLive`.
    pub(crate) async fn start_live(&mut self, bound: Option<Seq>) -> Result<(), Error> {
        if self.started {
            return Ok(());
        }
        let position = match (&self.selection.start, bound) {
            (Start::Now, _) => bound.map_or(0, Seq::get),
            (Start::LatestN(_), _) => self.latest_n_live(bound).await?,
            (Start::LatestOfSchemaType(_), Some(bound)) => self.start_below(bound).await?,
            _ => self.resolve_start().await?,
        };
        self.position = position;
        // A `LatestOfSchemaType` stream reports its `boundary_start`
        // (founder decisions 92 and 103) and reads from Go's position: its
        // selection refuses every event below the boundary.
        self.started_after = match self.selection.start {
            Start::LatestOfSchemaType(_) => self.boundary_start(),
            _ => position,
        };
        self.started = true;
        Ok(())
    }

    /// The start of a live `LatestN` stream at or below `bound`:
    /// `latest_n_below`, but at `bound` when its window is empty, as `Now`
    /// starts (founder decision 94), so that it reads on from the start it
    /// reports and delivers no event at or below it, even one that had
    /// expired when it opened and is visible to the live read: because the
    /// clock went back, or because the store's clock, which judges expiry
    /// in the live read, is behind the database's, which judges the window
    /// (`reviews/R1/cold.md`, third and fourth rounds). A departure from
    /// Go, which starts an empty window at 0.
    async fn latest_n_live(&mut self, bound: Option<Seq>) -> Result<i64, Error> {
        let start = self.latest_n_below(bound).await?;
        Ok(match (bound, self.window) {
            (Some(bound), Some(gotoes::StartWindow::Empty)) => bound.get(),
            _ => start,
        })
    }

    /// The next page of matching events in (position, `upper`], read from
    /// the table; empty when the position has reached `upper`. Go:
    /// `nextBatchBelow`.
    pub(crate) async fn page_below(&mut self, upper: Seq) -> Result<Vec<Event>, Error> {
        self.next_batch_below(upper.get()).await
    }
}
