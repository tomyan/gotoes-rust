//! A historical read: the matching events in sequence order, never past
//! the contiguous watermark (Go's `docs/design/event-storage.md`, section
//! "Stream ordering invariant"). Go: `orderedReader`'s historical half
//! (`ordered_reader.go`, `ordered_reader_refusals.go` and
//! `ordered_reader_unfilled.go`) at commit d9c89c7, for a writable store
//! with one endpoint.

mod start;

use std::time::Duration;

use gotoes::{Clock, Event, Filter, Seq, Start};
use time::OffsetDateTime;

use crate::error::read::Failure;
use crate::gap_fill::GapFillError;
use crate::persisted_watermark::CheckpointError;
use crate::query_sql::ReadQuery;
use crate::store::AdvanceFailure;
use crate::{ConnectionSource, Error, PostgresStore, ReadError};

/// How many matching events one query reads. Go: `readBatchSize`.
pub(crate) const READ_BATCH_SIZE: usize = 100;

/// How long a read waits at a sequence whose fill was refused before it
/// looks again. Go: `livePollInterval`, chosen, not measured.
const UNFILLED_POLL: Duration = Duration::from_millis(100);

/// What one advance leaves the read to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Advanced {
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
}

/// A historical read in progress. Go: `orderedReader`.
#[derive(Debug)]
pub(crate) struct OrderedReader<S, C> {
    store: PostgresStore<S, C>,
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
}

impl<S, C> OrderedReader<S, C> {
    /// A read of `selection` through `store`.
    pub(crate) const fn new(store: PostgresStore<S, C>, selection: Selection) -> Self {
        Self {
            store,
            selection,
            started: false,
            position: 0,
            watermark: 0,
            anchored: false,
            fill_refusal_warned: false,
            failure: None,
        }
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
            if self.advance().await? == Advanced::Ended {
                return Ok(Vec::new());
            }
        }
    }

    /// One advance of the watermark, then the checkpoint when it moved, or
    /// the wait at a sequence it could not fill. [`Advanced::Ended`] when
    /// nothing above the watermark is visible. Go: the body of
    /// `nextBatch`'s loop.
    async fn advance(&mut self) -> Result<Advanced, Error> {
        let advanced = self.store.advance_watermark(self.watermark).await;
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
            return Ok(Advanced::Ended);
        } else {
            self.store.sleep(UNFILLED_POLL).await;
        }
        Ok(Advanced::Again)
    }

    /// The sequence of a fill the server refused as a write, handing the
    /// read's first to the warning handler; any other failure ends the
    /// read. Go: `unfilledOrFailure` and `warnFillRefusedOnce`.
    fn refused_fill(&mut self, failure: AdvanceFailure) -> Result<Seq, Error> {
        let AdvanceFailure::Fill(fill) = failure else {
            return Err(Error::Read(failure.into_read_error()));
        };
        let Some(seq) = fill.refused_seq() else {
            return Err(Error::Read(ReadError::new(Failure::Fill(fill))));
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
    /// as a write does not end the read; the store's first is handed to
    /// the warning handler. Go: `recordIfAnchored` on a store not started.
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
            }) if is_refusal(&source) => {
                store.warn_checkpoint_refused_once(watermark, source);
                Ok(())
            }
            Err(error) => Err(Error::Read(ReadError::new(Failure::Checkpoint(error)))),
        }
    }

    /// The matching events in (position, upper], or none when the position
    /// has reached `upper`, which must be at or below a contiguous
    /// watermark. Go: `nextBatchBelow` and `readMatching`.
    async fn next_batch_below(&mut self, upper: i64) -> Result<Vec<Event>, Error> {
        if let Some(failure) = &self.failure {
            return Err(Error::Read(failure.clone()));
        }
        if self.position >= upper {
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
        let (events, failure) = self.store.read_matching(&query, READ_BATCH_SIZE).await?;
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
            Some(last) if events.len() == READ_BATCH_SIZE => last.metadata.seq.get(),
            _ => upper,
        };
        Ok(events)
    }
}

/// Whether a checkpoint's insert was refused as a write. Go:
/// `isWriteRefusal`.
fn is_refusal(error: &tokio_postgres::Error) -> bool {
    let facts = crate::error_class::ErrorFacts {
        sqlstate: error.code().map(tokio_postgres::error::SqlState::code),
        kinds: &[],
    };
    crate::error_class::is_write_refusal(&facts)
}
