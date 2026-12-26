//! A historical read: the matching events in sequence order, never past
//! the contiguous watermark (Go's `docs/design/event-storage.md`, section
//! "Stream ordering invariant"). Go: `orderedReader`'s historical half
//! (`ordered_reader.go`, `ordered_reader_refusals.go` and
//! `ordered_reader_unfilled.go`) at commit d9c89c7, for a writable store
//! with one endpoint.

pub(crate) mod live;
mod start;

use std::num::NonZeroU32;

use gotoes::{Clock, Event, Filter, Seq, Start, StartWindow};
use time::OffsetDateTime;

use crate::error::read::ReadFailure;
use crate::error_class::is_driver_write_refusal;
use crate::gap_fill::GapFillError;
use crate::persisted_watermark::CheckpointError;
use crate::query_sql::ReadQuery;
use crate::shared_reader::LIVE_POLL_INTERVAL;
use crate::store::AdvanceFailure;
use crate::{ConnectionSource, Error, ReadError, Store};

/// How many matching events one query reads. Go: `readBatchSize`.
pub(crate) const READ_BATCH_SIZE: usize = 100;

/// What one advance leaves the read to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterAdvance {
    /// Nothing above the watermark is visible: the read has ended.
    Ended,
    /// Read again from the new watermark.
    Again,
}

/// What the read selects, fixed when it is made.
#[derive(Debug, Clone)]
pub(crate) struct Selection {
    /// The filters.
    pub(crate) filters: Vec<Filter>,
    /// Where the read starts, its time start resolved.
    pub(crate) start: Start,
    /// The highest sequence the read returns.
    pub(crate) to_seq: Option<Seq>,
    /// The sequence a read with `at_least` must include.
    pub(crate) at_least: Option<Seq>,
    /// Each branch's boundary, for a read that starts at the latest event
    /// of a schema type; `None` until resolved.
    pub(crate) boundaries: Option<Vec<Option<Seq>>>,
    /// The most events the read returns (`QueryOptions::limit`).
    pub(crate) limit: Option<NonZeroU32>,
}

/// A historical read in progress. Go: `orderedReader`.
#[derive(Debug)]
pub(crate) struct OrderedReader<S, C> {
    store: Store<S, C>,
    selection: Selection,
    started: bool,
    /// Every matching event at or below it has been returned.
    position: i64,
    /// Every sequence in (start, watermark] has a committed row.
    watermark: i64,
    /// The read's contiguity check started at or below the persisted
    /// watermark, so its watermark holds for the whole table.
    anchored: bool,
    /// The read has handed a refused fill to the warning handler.
    fill_refusal_warned: bool,
    /// A row that did not read, met after events that are returned first;
    /// every later batch returns it. Go: `failure`.
    failure: Option<ReadError>,
    /// How many more events the read returns under its limit; `None` for
    /// no limit. Not in Go, which has no limit.
    remaining: Option<u32>,
    /// The position the start resolved, kept as the position moves on.
    started_after: i64,
    /// The window of a `LatestN` read, once its start is resolved; `None`
    /// for any other start. Not in Go (founder decision 90).
    window: Option<StartWindow>,
}

impl<S, C> OrderedReader<S, C> {
    /// A read of `selection` through `store`.
    pub(crate) fn new(store: Store<S, C>, selection: Selection) -> Self {
        let remaining = selection.limit.map(NonZeroU32::get);
        Self {
            store,
            selection,
            started: false,
            position: 0,
            watermark: 0,
            anchored: false,
            fill_refusal_warned: false,
            failure: None,
            remaining,
            started_after: 0,
            window: None,
        }
    }

    /// Where the read started, once its start is resolved: the sequence it
    /// starts after (`None` for 0), the `LatestN` window, the start time.
    pub(crate) fn started(&self) -> Option<crate::started::Started> {
        self.started.then(|| crate::started::Started {
            after: Seq::try_from(self.started_after).ok(),
            window: self.window,
            time: self.time_start(),
        })
    }

    /// Whether the read has returned as many events as its limit allows.
    pub(crate) const fn at_limit(&self) -> bool {
        matches!(self.remaining, Some(0))
    }

    /// Counts `returned` events against the limit.
    fn count(&mut self, returned: usize) {
        if let Some(remaining) = &mut self.remaining {
            let returned = u32::try_from(returned).unwrap_or(u32::MAX);
            *remaining = remaining.saturating_sub(returned);
        }
    }

    /// The rows one query reads: [`READ_BATCH_SIZE`], or what the limit
    /// leaves when that is fewer, so that the limit is in the SQL.
    pub(crate) fn batch_size(&self) -> usize {
        self.remaining
            .and_then(|remaining| usize::try_from(remaining).ok())
            .map_or(READ_BATCH_SIZE, |remaining| remaining.min(READ_BATCH_SIZE))
    }

    /// The read's time start, which stays a condition of every query.
    const fn time_start(&self) -> Option<OffsetDateTime> {
        match self.selection.start {
            Start::Time(time) => Some(time),
            _ => None,
        }
    }
}

impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
    /// The next matching events at or below the read's own contiguous
    /// watermark and its `to_seq`, advancing the watermark as needed; empty
    /// when nothing more is readable. Go: `start` and `nextBatch`.
    pub(crate) async fn next_batch(&mut self) -> Result<Vec<Event>, Error> {
        if self.at_limit() {
            return Ok(Vec::new());
        }
        self.start().await?;
        let limit = self.selection.to_seq.map_or(0, Seq::get);
        loop {
            let upper = if limit > 0 {
                self.watermark.min(limit)
            } else {
                self.watermark
            };
            let events = self.next_batch_below(upper).await?;
            if !events.is_empty() {
                return Ok(events);
            }
            if limit > 0 && self.watermark >= limit {
                return Ok(Vec::new());
            }
            if self.advance().await? == AfterAdvance::Ended {
                return Ok(Vec::new());
            }
        }
    }

    /// One advance of the watermark, then the checkpoint when it moved, or
    /// the wait at a sequence it could not fill. [`AfterAdvance::Ended`] when
    /// nothing above the watermark is visible. Go: the body of
    /// `nextBatch`'s loop.
    async fn advance(&mut self) -> Result<AfterAdvance, Error> {
        let advanced = self.store.advance_watermark(self.watermark, None).await;
        // An advance never moves the watermark down.
        let progressed = advanced.advance.watermark != self.watermark;
        self.watermark = advanced.advance.watermark;
        let unfilled = match advanced.failure {
            None => advanced.advance.unfilled,
            Some(failure) => Some(self.refused_fill(failure)?),
        };
        if progressed {
            self.record_if_anchored().await?;
        } else if unfilled.is_none() {
            return Ok(AfterAdvance::Ended);
        } else {
            self.store.sleep(LIVE_POLL_INTERVAL).await;
        }
        Ok(AfterAdvance::Again)
    }

    /// The sequence of a fill the server refused as a write, handing the
    /// read's first to the warning handler; any other failure ends the
    /// read. Go: `unfilledOrFailure` and `warnFillRefusedOnce`.
    fn refused_fill(&mut self, failure: AdvanceFailure) -> Result<Seq, Error> {
        let AdvanceFailure::Fill(fill) = failure else {
            return Err(Error::Read(failure.into_read_error()));
        };
        let Some(seq) = fill.refused_seq() else {
            return Err(Error::Read(ReadError::new(ReadFailure::Fill(fill))));
        };
        if !self.fill_refusal_warned {
            self.fill_refusal_warned = true;
            if let GapFillError::Statement { source, .. } = fill {
                self.store.warn_fill_refused(seq, source);
            }
        }
        Ok(seq)
    }

    /// Records the watermark as the persisted one when it holds for the
    /// whole table and a checkpoint is due. A checkpoint the server refuses
    /// as a write does not end the read: a started store records it in
    /// its health, and a store not started, or closed, hands its first to
    /// the warning handler. Go: `recordIfAnchored` on a writable store.
    async fn record_if_anchored(&self) -> Result<(), Error> {
        if !self.anchored {
            return Ok(());
        }
        let Ok(proven) = Seq::try_from(self.watermark) else {
            return Ok(());
        };
        let store = &self.store;
        match store
            .record_watermark_if_due(proven, &|| store.timestamp())
            .await
        {
            Ok(()) => Ok(()),
            Err(CheckpointError::Insert {
                watermark, source, ..
            }) if is_driver_write_refusal(&source) => {
                store.checkpoint_refused(watermark, source);
                Ok(())
            }
            Err(error) => Err(Error::Read(ReadError::new(ReadFailure::Checkpoint(error)))),
        }
    }

    /// The matching events in (position, upper], or none when the position
    /// has reached `upper`, which must be at or below a contiguous
    /// watermark. Go: `nextBatchBelow` and `readMatching`.
    async fn next_batch_below(&mut self, upper: i64) -> Result<Vec<Event>, Error> {
        if let Some(failure) = &self.failure {
            return Err(Error::Read(failure.clone()));
        }
        if self.position >= upper || self.at_limit() {
            return Ok(Vec::new());
        }
        let query = ReadQuery {
            filters: &self.selection.filters,
            boundaries: self.selection.boundaries.as_deref(),
            after: Some(self.position),
            from_time: self.time_start(),
            to_seq: Some(upper),
            latest_n: None,
        };
        let batch_size = self.batch_size();
        let (events, failure) = self.store.read_matching(&query, batch_size).await?;
        self.count(events.len());
        if let Some(failure) = failure {
            // Go returns the events before the row, then the failure, at
            // once when no event came before it.
            self.failure = Some(failure.clone());
            if events.is_empty() {
                return Err(Error::Read(failure));
            }
            return Ok(events);
        }
        // A batch shorter than the limit read every match up to `upper`; a
        // read that finds none ends there, as Go's loop does on its next
        // turn.
        self.position = match events.last() {
            Some(last) if events.len() == batch_size => last.metadata.seq.get(),
            _ => upper,
        };
        Ok(events)
    }
}
