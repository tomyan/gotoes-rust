//! Where a read starts: a historical read's whole start, and the start
//! below a bound that a historical `LatestN` read and a live stream share.
//! Go: `orderedReader.start`, `startWatermark`, `prepareAtLeast`,
//! `resolveDeferredBoundaries`, `resolveStart`, `startAt`
//! (`ordered_reader.go`) and `refuseUncommitted` (`at_least_sequence.go`)
//! at commit d9c89c7, on the store's one endpoint, its primary.

use gotoes::{Clock, Seq, Start, StartWindow};

use super::OrderedReader;
use crate::error::read::ReadFailure;
use crate::query_sql::ReadQuery;
use crate::{ConnectionSource, Error, ReadError};

impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
    /// Resolves the start once: the at-least check, the boundaries a read
    /// with `at_least` left to now, the start position, and the
    /// contiguity check's start, at the persisted watermark when the
    /// position is below it. Go: `start` on a store whose endpoint is its
    /// primary. A `LatestN` read first advances the watermark over every
    /// sequence visible, as its batches would, and selects its latest N at
    /// or below it, so that its window holds every event it delivers; Go
    /// selects the latest N from the table as it stands (founder decision
    /// 90; `TIDY.md` "2026-12-18, slice Q2" item 3).
    pub(crate) async fn start(&mut self) -> Result<(), Error> {
        if self.started {
            return Ok(());
        }
        self.refuse_uncommitted().await?;
        self.resolve_boundaries().await?;
        self.load_watermark().await?;
        let start = self.position_of_start().await?;
        self.end_at_window();
        self.position = start;
        self.started_after = self.reported(start).await?;
        self.anchored = start <= self.watermark;
        self.watermark = start.max(self.watermark);
        self.started = true;
        Ok(())
    }

    /// The position the read starts after: `latest_n_start` for a
    /// `LatestN` read, `resolve_start` for any other.
    async fn position_of_start(&mut self) -> Result<i64, Error> {
        if matches!(self.selection.start, Start::LatestN(_)) {
            self.latest_n_start().await
        } else {
            self.resolve_start().await
        }
    }

    /// Sets the watermark to the persisted one, or 0 when none is.
    async fn load_watermark(&mut self) -> Result<(), Error> {
        let store = &self.store;
        let persisted = store
            .persisted_watermark_value(&|| store.timestamp())
            .await
            .map_err(|error| Error::Read(ReadError::new(ReadFailure::WatermarkLoad(error))))?;
        self.watermark = persisted.map_or(0, gotoes::Seq::get);
        Ok(())
    }

    /// The start of a `LatestN` read: the watermark advanced from the
    /// persisted one until nothing more is visible or it has reached the
    /// read's `to_seq`, as the batches stop there (Go's `nextBatch`), then
    /// the latest N at or below it. Advanced from the persisted watermark,
    /// the watermark holds for the whole table.
    async fn latest_n_start(&mut self) -> Result<i64, Error> {
        self.anchored = true;
        let to_seq = self.selection.to_seq.map(Seq::get);
        while to_seq.is_none_or(|to_seq| self.watermark < to_seq)
            && self.advance().await? == super::AfterAdvance::Again
        {}
        self.latest_n_below(Seq::try_from(self.watermark).ok())
            .await
    }

    /// The start of a `LatestN` read at or below `bound`: [`start_below`];
    /// below no sequence (`None`), it selects nothing, so its window is
    /// empty and it starts at 0.
    ///
    /// [`start_below`]: Self::start_below
    pub(super) async fn latest_n_below(&mut self, bound: Option<Seq>) -> Result<i64, Error> {
        let Some(bound) = bound else {
            self.window = Some(StartWindow::Empty);
            return Ok(0);
        };
        self.start_below(bound).await
    }

    /// The start of a `LatestN` or `LatestOfSchemaType` read with
    /// `to_seq` lowered to `bound`, which stays the read's own `to_seq`
    /// for every read after.
    pub(super) async fn start_below(&mut self, bound: Seq) -> Result<i64, Error> {
        let to_seq = self.selection.to_seq;
        self.selection.to_seq = Some(lowered(to_seq, bound));
        let resolved = self.resolve_boundaries_and_start().await;
        self.selection.to_seq = to_seq;
        resolved
    }

    /// The boundaries, then the start, of the selection as it stands.
    async fn resolve_boundaries_and_start(&mut self) -> Result<i64, Error> {
        self.resolve_boundaries().await?;
        self.resolve_start().await
    }

    /// The start a read whose position starts after `start` reports:
    /// `start`, but for an empty `LatestN` window the highest sequence the
    /// table has assigned, as a historical `Now` read reports it (founder
    /// decision 94), and for `LatestOfSchemaType` its `boundary_start`
    /// (founder decision 92). The read's position stays at `start`, where
    /// Go's starts: an empty window ends the read at once, and a
    /// `LatestOfSchemaType` read selects no event below its boundary.
    async fn reported(&self, start: i64) -> Result<i64, Error> {
        if matches!(self.selection.start, Start::LatestOfSchemaType(_)) {
            return Ok(self.boundary_start());
        }
        if self.window != Some(StartWindow::Empty) {
            return Ok(start);
        }
        let highest = self.store.highest_assigned().await?;
        Ok(highest.map_or(0, Seq::get))
    }

    /// Refuses a read with `at_least` above every sequence the table has
    /// assigned. Go: `awaitAtLeast` on the primary, `refuseUncommitted`.
    async fn refuse_uncommitted(&mut self) -> Result<(), Error> {
        let Some(wanted) = self.selection.at_least else {
            return Ok(());
        };
        let highest = self.store.highest_assigned().await?;
        if highest.is_some_and(|highest| wanted <= highest) {
            // Passed: the check is not made again, as Go keeps its outcome
            // (`atLeastOutcome.done`).
            self.selection.at_least = None;
            return Ok(());
        }
        Err(Error::SequenceNotCommitted(
            gotoes::SequenceNotCommitted::new(wanted, highest),
        ))
    }

    /// Resolves the boundaries of a read that starts at the latest event
    /// of a schema type, when the query left them to the first poll (a
    /// read with `at_least`). Go: `resolveDeferredBoundaries`.
    pub(super) async fn resolve_boundaries(&mut self) -> Result<(), Error> {
        let Start::LatestOfSchemaType(schema_type) = &self.selection.start else {
            return Ok(());
        };
        if self.selection.boundaries.is_some() {
            return Ok(());
        }
        let boundaries = self
            .store
            .latest_schema_boundaries(&self.selection.filters, schema_type, self.selection.to_seq)
            .await?;
        self.selection.boundaries = Some(boundaries);
        Ok(())
    }

    /// Bounds a historical `LatestN` read by its window, so that it
    /// delivers what the window counts: its upper bound the window's last
    /// sequence, and an empty window nothing. Go reads on above the latest
    /// N, to events appended while it reads; not here (founder decision
    /// 90, `TIDY.md` "2026-12-18, slice Q2" item 3).
    fn end_at_window(&mut self) {
        match self.window {
            Some(StartWindow::Empty) => self.remaining = Some(0),
            Some(StartWindow::Events { last, .. }) => {
                let bounded = self
                    .selection
                    .to_seq
                    .map_or(last.seq, |to| to.min(last.seq));
                self.selection.to_seq = Some(bounded);
            }
            None => {}
        }
    }

    /// The position the read starts after: the sequence of `AfterSeq`, the
    /// one before the first of the latest N matching events for `LatestN`,
    /// whose window it keeps, or 0. Go: `resolveStart`.
    pub(super) async fn resolve_start(&mut self) -> Result<i64, Error> {
        match self.selection.start {
            Start::AfterSeq(seq) => Ok(seq.get()),
            Start::LatestN(latest_n) => {
                let query = ReadQuery {
                    filters: &self.selection.filters,
                    boundaries: self.selection.boundaries.as_deref(),
                    after: None,
                    from_time: self.time_start(),
                    to_seq: self.selection.to_seq.map(gotoes::Seq::get),
                    latest_n: Some(latest_n),
                };
                let (start, window) = self
                    .store
                    .start_before_latest_n(&query, self.selection.limit)
                    .await?;
                self.window = Some(window);
                Ok(start)
            }
            _ => Ok(0),
        }
    }

    /// The start of a `LatestOfSchemaType` read with one filter whose
    /// schema types are empty or hold the type: one below its boundary,
    /// below which it selects no event and after which a read selects what
    /// this one selects (founder decision 92); 0 when it has no boundary,
    /// and for any other read, which no one sequence reproduces (`TIDY.md`
    /// "2026-12-23, slice R1" item 1).
    pub(super) fn boundary_start(&self) -> i64 {
        let Start::LatestOfSchemaType(schema_type) = &self.selection.start else {
            return 0;
        };
        let resumable = match self.selection.filters.as_slice() {
            [] => true,
            [only] => {
                only.schema_types.is_empty()
                    || only.schema_types.iter().any(|held| held == schema_type)
            }
            _ => false,
        };
        match self.selection.boundaries.as_deref() {
            Some([Some(boundary)]) if resumable => boundary.get() - 1,
            _ => 0,
        }
    }
}

/// `to_seq` lowered to `bound`, as Go lowers `ToSequence` to the open's
/// bound.
fn lowered(to_seq: Option<Seq>, bound: Seq) -> Seq {
    to_seq.map_or(bound, |to_seq| to_seq.min(bound))
}
