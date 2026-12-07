//! Where a historical read starts. Go: `orderedReader.start`,
//! `startWatermark`, `prepareAtLeast`, `resolveDeferredBoundaries`,
//! `resolveStart` (`ordered_reader.go`) and `refuseUncommitted`
//! (`at_least_sequence.go`) at commit d9c89c7, on the store's one
//! endpoint, its primary.

use gotoes::{Clock, Start};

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
    pub(super) async fn start(&mut self) -> Result<(), Error> {
        if self.started {
            return Ok(());
        }
        self.refuse_uncommitted().await?;
        self.resolve_boundaries().await?;
        let start = self.resolve_start().await?;
        let store = &self.store;
        let persisted = store
            .persisted_watermark_value(&|| store.timestamp())
            .await
            .map_err(|error| Error::Read(ReadError::new(ReadFailure::WatermarkLoad(error))))?;
        let persisted = persisted.map_or(0, gotoes::Seq::get);
        self.position = start;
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

    /// The position the read starts after: the sequence of `AfterSeq`, the
    /// one before the first of the latest N matching events for `LatestN`,
    /// or 0. Go: `resolveStart`.
    pub(super) async fn resolve_start(&self) -> Result<i64, Error> {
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
                Ok(self.store.start_before_latest_n(&query).await?)
            }
            _ => Ok(0),
        }
    }
}
