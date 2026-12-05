//! The buffer with the shared reader's watermark and the erasures made
//! during a read: the parts of Go's `shared_reader_buffer.go` and
//! `buffer_erase.go` that use no database.

use std::collections::HashSet;

use gotoes::{EventMetadata, Seq};

use super::event_buffer::{BufferEntry, EventBuffer};
use super::stats::BufferStats;

/// What a stream at some position reads from the buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BufferRead {
    /// The entry found, or why there is none.
    pub(crate) outcome: ReadOutcome,
    /// The buffer's floor; `None`, Go's zero, when the buffer holds every
    /// row at or below the watermark.
    pub(crate) floor: Option<Seq>,
    /// The number of entries above the entry found, or every entry when
    /// the position is below the floor; zero when nothing was found.
    pub(crate) queued: usize,
    /// Every matching row at or below it has been read into the buffer;
    /// `None`, Go's zero, before a row has been.
    pub(crate) watermark: Option<Seq>,
}

/// The three results of a read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReadOutcome {
    /// The first matching entry above the position: the caller's own copy.
    Found(Box<BufferEntry>),
    /// The position is below the floor: the stream reads the table up to
    /// the floor.
    BelowFloor,
    /// Nothing matching is buffered above the position.
    Nothing,
}

/// The state Go's shared reader guards with its mutex, less the channels:
/// the buffer, the watermark, and the sequences erased while a read of rows
/// into the buffer is in progress.
#[derive(Debug)]
pub(crate) struct ReaderBuffer {
    buffer: EventBuffer,
    /// The highest sequence whose rows the buffer has taken; `None` before
    /// any.
    watermark: Option<Seq>,
    /// True while a read of rows into the buffer is in progress.
    reading: bool,
    /// The sequences erased during that read, which it must not take.
    erased_while_reading: HashSet<Seq>,
}

impl ReaderBuffer {
    /// An empty buffer of the given bound, with no watermark.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            buffer: EventBuffer::new(bound),
            watermark: None,
            reading: false,
            erased_while_reading: HashSet::new(),
        }
    }

    /// Marks a read of rows into the buffer as in progress. The caller
    /// calls it before it sends the read's query.
    pub(crate) fn begin_read(&mut self) {
        self.reading = true;
    }

    /// Ends the read and forgets the sequences erased during it: a later
    /// read's snapshot is taken after those erasures committed.
    pub(crate) fn end_read(&mut self) {
        self.reading = false;
        self.erased_while_reading.clear();
    }

    /// Adds one row of a newly proven range, unless it was erased during
    /// the read in progress, and raises the watermark to it either way.
    pub(crate) fn take(&mut self, entry: BufferEntry) {
        let seq = entry.metadata.seq;
        self.add_unless_erased(entry);
        self.watermark = Some(seq);
    }

    /// Sets the watermark: to the end of a range whose rows the buffer has
    /// taken (the rows above the last one taken are internal), or to what
    /// the proof at start reached. It is not compared with the watermark
    /// held.
    pub(crate) fn cover(&mut self, watermark: Option<Seq>) {
        self.watermark = watermark;
    }

    /// Fills the buffer at start from the newest rows at or below the
    /// watermark, given newest first, leaving out those erased during the
    /// read. `stopped_early` says the read stopped at a limit, so older
    /// rows exist: the floor is then one below the oldest row given,
    /// `None` when that row is at 1, whatever the floor was. A read that stopped early gave at least one row; with
    /// none, the floor is left as it is.
    pub(crate) fn prefill(&mut self, newest_first: Vec<BufferEntry>, stopped_early: bool) {
        if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok();
            self.buffer.set_floor(below);
        }
        for entry in newest_first.into_iter().rev() {
            self.add_unless_erased(entry);
        }
    }

    /// Removes the erased sequences from the buffer and, while a read is in
    /// progress, keeps them so that the read does not take them.
    pub(crate) fn drop_erased(&mut self, erased: &HashSet<Seq>) {
        self.buffer.drop_erased(erased);
        if self.reading {
            self.erased_while_reading.extend(erased);
        }
    }

    /// The first entry above `position` that `matches`, or that the
    /// position is below the floor, or that nothing matching is buffered
    /// above it, with the floor and the watermark of the same state. A
    /// `position` of `None`, Go's zero, is below every sequence.
    pub(crate) fn read(
        &self,
        position: Option<Seq>,
        matches: impl Fn(&EventMetadata) -> bool,
    ) -> BufferRead {
        let floor = self.buffer.floor();
        let (outcome, queued) = if position < floor {
            (ReadOutcome::BelowFloor, self.buffer.entry_count())
        } else {
            match self.buffer.first_matching_above(position, matches) {
                Some((entry, queued)) => (ReadOutcome::Found(Box::new(entry.clone())), queued),
                None => (ReadOutcome::Nothing, 0),
            }
        };
        BufferRead {
            outcome,
            floor,
            queued,
            watermark: self.watermark,
        }
    }

    /// The buffer's stats with the watermark, as one state.
    pub(crate) fn stats(&self) -> BufferStats {
        BufferStats {
            watermark: self.watermark,
            ..self.buffer.stats()
        }
    }

    /// Adds the entry unless it was erased during the read in progress.
    fn add_unless_erased(&mut self, entry: BufferEntry) {
        if !self.erased_while_reading.contains(&entry.metadata.seq) {
            self.buffer.add(entry);
        }
    }
}
