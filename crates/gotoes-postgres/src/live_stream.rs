//! One live query, read from the store's shared reader and its buffer.
//! Go: `bufferedLiveStream` (`live_stream.go`) and `fixOpenBound`
//! (`live_start.go`) at commit d9c89c7; `awaitReader` waits for a reader
//! not ready at the open.
//!
//! At or above the buffer's floor the stream takes the next matching entry
//! from the buffer, its own copy; below the floor it reads the table
//! through its own ordered reader up to the floor, a page at a time. Both
//! are at or below the reader's watermark, so the stream passes no
//! sequence that can still commit and fills no gap itself (Go's
//! `docs/design/event-storage.md`, "Stream ordering invariant"). With
//! nothing to read it waits for the watermark to move.

use std::collections::VecDeque;
use std::sync::Arc;

use gotoes::{Clock, Event, Seq, Start, StartWindow, StreamEvent, StreamPosition, StreamState};
use serde_json::value::RawValue;
use tokio::sync::watch;

use crate::buffer::event_buffer::BufferEntry;
use crate::buffer::reader_buffer::{BufferRead, ReadOutcome};
use crate::ordered_reader::OrderedReader;
use crate::query_match::matches_query;
use crate::shared_reader::SharedReader;
use crate::{ConnectionSource, Error, ReadError};

#[cfg(test)]
mod tests;

/// `read`'s outcome, or [`Error::StreamClosed`] as soon as the store
/// closes, the read being dropped. Go: the gate's `select` on the store's
/// close beside the read.
async fn until_closed<T>(
    closed: &mut watch::Receiver<bool>,
    read: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    tokio::select! {
        outcome = read => outcome,
        _ = closed.wait_for(|closed| *closed) => Err(Error::StreamClosed),
    }
}

/// What a read of the buffer leads the stream to do next.
enum Step {
    /// Deliver this event, or yield this error.
    Deliver(Box<Result<StreamEvent, Error>>),
    /// Deliver from the page of the table just read.
    Read,
    /// Wait for the watermark to move, the reader to end or the store to
    /// close.
    Wait,
}

/// A live query in progress. Go: `bufferedLiveStream`.
#[derive(Debug)]
pub(crate) struct LiveStream<S, C> {
    shared: Arc<SharedReader>,
    /// Resolves the start and reads the table below the floor; its
    /// position is the stream's.
    table: OrderedReader<S, C>,
    /// The bound the store fixed when the stream opened, which a start that
    /// depends on what the table holds (`Now`, `LatestN`,
    /// `LatestOfSchemaType`) is resolved at or below; the other starts do
    /// not read it. Go: `openBound`, which Go fixes for those three alone
    /// (`needsOpenBound`).
    bound: Option<Seq>,
    /// The table page being delivered, and the buffer's entry count when
    /// it was read. Go: `tablePage`, `tableQueued`.
    page: VecDeque<Event>,
    page_queued: usize,
    /// The failure that ended the stream: a buffered payload that did not
    /// read. Go: `failure`.
    failure: Option<ReadError>,
    /// Sees each move of the reader's watermark.
    moved: watch::Receiver<()>,
    /// True once the store is closed.
    closed: watch::Receiver<bool>,
    /// Whether the stream's start is resolved, and where.
    start: Resolution,
}

/// Whether a live stream's start is resolved: the sequence it starts
/// after once it is.
#[derive(Debug, Clone, Copy)]
enum Resolution {
    Pending,
    After(Option<Seq>),
}

/// An event with its live state. Go: `liveState`.
fn live_state(event: Event, online: bool, queued: usize) -> StreamEvent {
    let position = StreamPosition::default()
        .with_seq(event.metadata.seq)
        .with_timestamp(event.metadata.created);
    let state = StreamState::default()
        .with_online(online)
        .with_queued(queued)
        .with_position(position);
    StreamEvent { event, state }
}

/// The stream's own event from a buffered entry. Go:
/// `registry.DecodeCopy`, less the decode: the store hands on the JSON.
fn event_of(entry: BufferEntry) -> Result<Event, ReadError> {
    let seq = entry.metadata.seq;
    let failed = |source: Box<dyn std::error::Error + Send + Sync>| {
        ReadError::scan(
            format!("read the buffered payload of sequence {seq}"),
            source,
        )
    };
    let text = String::from_utf8(entry.data).map_err(|error| failed(Box::new(error)))?;
    let data = RawValue::from_string(text).map_err(|error| failed(Box::new(error)))?;
    Ok(Event {
        metadata: entry.metadata,
        data,
    })
}

impl<S, C> LiveStream<S, C> {
    /// A stream that reads `shared` and, below its floor, the table
    /// through `table`; `closed` turns true when the store closes. A start
    /// that depends on what the table holds is resolved at or below
    /// `bound`, which the store fixed at the open. Go: `createLiveStream`.
    pub(crate) fn new(
        shared: Arc<SharedReader>,
        table: OrderedReader<S, C>,
        closed: watch::Receiver<bool>,
        bound: Option<Seq>,
    ) -> Self {
        let moved = shared.subscribe();
        Self {
            shared,
            table,
            bound,
            page: VecDeque::new(),
            page_queued: 0,
            failure: None,
            moved,
            closed,
            start: Resolution::Pending,
        }
    }

    /// The error every later poll yields, if the stream can deliver
    /// nothing more: closed first, then its own failure, then the
    /// reader's. Go: the gate's `ended`, then `ended`.
    fn ended(&self) -> Option<Error> {
        if *self.closed.borrow() {
            return Some(Error::StreamClosed);
        }
        self.failure
            .clone()
            .or_else(|| self.shared.failed())
            .map(Error::Read)
    }

    /// Whether the stream has delivered as many events as its limit allows.
    pub(crate) fn at_limit(&self) -> bool {
        self.page.is_empty() && self.table.at_limit()
    }

    /// `limit`, or the stream's `to_seq` when lower. Go: `upperBound`.
    fn upper(&self, limit: Option<Seq>) -> Option<Seq> {
        let to_seq = self.table.selection().to_seq;
        limit.map(|limit| to_seq.map_or(limit, |to_seq| limit.min(to_seq)))
    }
}

impl<S: ConnectionSource, C: Clock> LiveStream<S, C> {
    /// The start and the window of a `LatestN` stream: `Now` and `AfterSeq`
    /// at once, any other start resolved first, once the reader is ready.
    pub(crate) async fn start(&mut self) -> Result<(Option<Seq>, Option<StartWindow>), Error> {
        if let Some(ended) = self.ended() {
            return Err(ended);
        }
        let after = match self.table.selection().start {
            Start::Now => self.bound,
            Start::AfterSeq(seq) => Some(seq),
            _ => self.resolve().await?,
        };
        Ok((after, self.table.started().and_then(|(_, window)| window)))
    }

    /// Resolves the stream's start once the reader is ready, if it has not
    /// been, and returns it. Go: the start of `next`, up to `startLive`.
    async fn resolve(&mut self) -> Result<Option<Seq>, Error> {
        if let Resolution::After(start) = self.start {
            return Ok(start);
        }
        let shared = Arc::clone(&self.shared);
        until_closed(&mut self.closed, async {
            shared.await_ready().await;
            Ok(())
        })
        .await?;
        if let Some(ended) = self.ended() {
            return Err(ended);
        }
        until_closed(&mut self.closed, self.table.start_live(self.bound)).await?;
        let start = self.table.position();
        self.start = Resolution::After(start);
        Ok(start)
    }

    /// The next event. Go: `next`.
    pub(crate) async fn next(&mut self) -> Result<StreamEvent, Error> {
        if let Some(ended) = self.ended() {
            return Err(ended);
        }
        self.resolve().await?;
        loop {
            if let Some(ended) = self.ended() {
                return Err(ended);
            }
            if let Some(event) = self.page.pop_front() {
                return Ok(live_state(event, false, self.page_queued));
            }
            self.moved.borrow_and_update();
            let now = self.table.now();
            let selection = self.table.selection();
            let read = self.shared.read(self.table.position(), |metadata| {
                matches_query(metadata, selection, now)
            });
            match self.step(read).await? {
                Step::Deliver(delivered) => return *delivered,
                Step::Read => {}
                // The wait is here, not in a function of its own, so that
                // the loop always yields to the runtime between reads.
                Step::Wait => {
                    tokio::select! {
                        _ = self.moved.changed() => {}
                        _ = self.closed.changed() => {}
                    }
                }
            }
        }
    }

    /// What one read of the buffer leads to: an event to deliver, a table
    /// page read into the stream's page, or a wait for the watermark to
    /// move.
    async fn step(&mut self, read: BufferRead) -> Result<Step, Error> {
        match read.outcome {
            ReadOutcome::Found(entry) => {
                Ok(Step::Deliver(Box::new(self.deliver(*entry, read.queued))))
            }
            ReadOutcome::BelowFloor => match self.upper(read.floor) {
                Some(upper) if self.table.position() < Some(upper) => {
                    let page = until_closed(&mut self.closed, self.table.page_below(upper)).await?;
                    self.page = page.into();
                    self.page_queued = read.queued;
                    Ok(Step::Read)
                }
                _ => Ok(Step::Wait),
            },
            // Go also raises the position to the watermark here, below which
            // nothing matches; a later read from the lower position finds the
            // same first match, so it is not kept (TIDY.md, "2026-12-06,
            // slice E5", item 11).
            ReadOutcome::Nothing => Ok(Step::Wait),
        }
    }

    /// Delivers the stream's own copy of a buffered entry, counted against
    /// the limit when it reads; one that does not ends the stream. Go: `deliver`.
    fn deliver(&mut self, entry: BufferEntry, queued: usize) -> Result<StreamEvent, Error> {
        let seq = entry.metadata.seq;
        let read = event_of(entry);
        self.table.deliver_at(seq, read.is_ok());
        match read {
            Ok(event) => Ok(live_state(event, true, queued)),
            Err(failure) => {
                self.failure = Some(failure.clone());
                Err(Error::Read(failure))
            }
        }
    }
}
