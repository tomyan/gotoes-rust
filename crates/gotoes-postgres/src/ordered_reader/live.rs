//! The ordered reader as a live stream uses it: to resolve the stream's
//! start once, at its first poll, and to read the table below the
//! buffer's floor a page at a time. Go: `startLive`, `startAt` and
//! `nextBatchBelow` (`ordered_reader.go`) and `startLive`
//! (`live_start.go`) at commit d9c89c7, for a ready reader.

use gotoes::{Clock, Event, Seq, Start};
use time::OffsetDateTime;

use super::OrderedReader;
use crate::{ConnectionSource, Error};

/// `to_seq` lowered to `bound`, as Go lowers `ToSequence` to the open's
/// bound.
fn lowered(to_seq: Option<Seq>, bound: Seq) -> Seq {
    to_seq.map_or(bound, |to_seq| to_seq.min(bound))
}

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
    /// `bound`, per branch, one query each; any other start where it says.
    /// `bound` is the reader's watermark when the stream opened, `None`
    /// when it covered no sequence, which has no event at or below it: a
    /// `LatestN` stream then starts before the first sequence, and a
    /// `LatestOfSchemaType` stream's branches have no boundary, as Go's do
    /// with a bound of 0. Go: `bufferedLiveStream.startLive`.
    pub(crate) async fn start_live(&mut self, bound: Option<Seq>) -> Result<(), Error> {
        if self.started {
            return Ok(());
        }
        let position = match (&self.selection.start, bound) {
            (Start::Now, _) => bound.map_or(0, Seq::get),
            (Start::LatestN(_), None) => {
                self.window = Some(gotoes::StartWindow::Empty);
                0
            }
            (Start::LatestN(_), Some(bound)) => {
                let start = self.start_below(bound).await?;
                // An empty window starts at the bound, as `Now` does
                // (founder decision 94): nothing at or below it matches.
                if self.window == Some(gotoes::StartWindow::Empty) {
                    bound.get()
                } else {
                    start
                }
            }
            (Start::LatestOfSchemaType(_), Some(bound)) => self.start_below(bound).await?,
            _ => self.resolve_start().await?,
        };
        self.position = position;
        self.started_after = position;
        self.started = true;
        Ok(())
    }

    /// The start of a `LatestN` or `LatestOfSchemaType` stream with
    /// `to_seq` lowered to `bound`, which stays the stream's own `to_seq`
    /// for every read after.
    pub(super) async fn start_below(&mut self, bound: Seq) -> Result<i64, Error> {
        let to_seq = self.selection.to_seq;
        self.selection.to_seq = Some(lowered(to_seq, bound));
        let resolved = self.resolve_live_start().await;
        self.selection.to_seq = to_seq;
        resolved
    }

    /// The boundaries, then the start, of the selection as it stands.
    async fn resolve_live_start(&mut self) -> Result<i64, Error> {
        self.resolve_boundaries().await?;
        self.resolve_start().await
    }

    /// The next page of matching events in (position, `upper`], read from
    /// the table; empty when the position has reached `upper`. Go:
    /// `nextBatchBelow`.
    pub(crate) async fn page_below(&mut self, upper: Seq) -> Result<Vec<Event>, Error> {
        self.next_batch_below(upper.get()).await
    }
}
