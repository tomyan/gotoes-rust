//! Where a historical read starts. Go: `orderedReader.start`,
//! `startWatermark`, `prepareAtLeast`, `resolveDeferredBoundaries`,
//! `resolveStart` (`ordered_reader.go`) and `refuseUncommitted`
//! (`at_least_sequence.go`) at commit d9c89c7, on the store's one
//! endpoint, its primary.

use gotoes::{Clock, Start, StartWindow};

use super::OrderedReader;
use crate::error::read::ReadFailure;
use crate::query_sql::ReadQuery;
use crate::{ConnectionSource, Error, ReadError};

impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
    /// Resolves the start once: the at-least check, the boundaries a read
    /// with `at_least` left to now, the start position, and the
    /// contiguity check's start, at the persisted watermark when the
    /// position is below it. Go: `start` on a store whose endpoint is its
    /// primary.
    pub(crate) async fn start(&mut self) -> Result<(), Error> {
        if self.started {
            return Ok(());
        }
        self.refuse_uncommitted().await?;
        self.resolve_boundaries().await?;
        let start = self.resolve_start().await?;
        self.end_at_window();
        let store = &self.store;
        let persisted = store
            .persisted_watermark_value(&|| store.timestamp())
            .await
            .map_err(|error| Error::Read(ReadError::new(ReadFailure::WatermarkLoad(error))))?;
        let persisted = persisted.map_or(0, gotoes::Seq::get);
        self.position = start;
        self.started_after = start;
        self.watermark = start.max(persisted);
        self.anchored = start <= persisted;
        self.started = true;
        Ok(())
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
}
