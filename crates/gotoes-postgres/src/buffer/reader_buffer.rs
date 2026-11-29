//! The buffer with the shared reader's watermark and the erasures made
//! during a read: the parts of Go's `shared_reader_buffer.go` and
//! `buffer_erase.go` that use no database.

use std::collections::HashSet;

use gotoes::EventMetadata;

use super::event_buffer::{BufferEntry, EventBuffer};
use super::stats::BufferStats;

/// What a stream at some position reads from the buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BufferRead {
    /// The entry found, or why there is none.
    pub(crate) outcome: ReadOutcome,
    /// The buffer's floor.
    pub(crate) floor: i64,
    /// The number of entries above the entry found, or every entry when
    /// the position is below the floor; zero when nothing was found.
    pub(crate) queued: usize,
    /// Every matching row at or below it has been read into the buffer.
    pub(crate) watermark: i64,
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
    pub(super) buffer: EventBuffer,
    /// The highest sequence whose rows the buffer has taken.
    watermark: i64,
    /// True while a read of rows into the buffer is in progress.
    reading: bool,
    /// The sequences erased during that read, which it must not take.
    erased_while_reading: HashSet<i64>,
}

impl ReaderBuffer {
    /// An empty buffer of the given bound, with the watermark at zero.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            buffer: EventBuffer::new(bound),
            watermark: 0,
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
        self.watermark = seq;
    }

    /// Sets the watermark: to the end of a range whose rows the buffer has
    /// taken (the rows above the last one taken are internal), or to what
    /// the proof at start reached. It is not compared with the watermark
    /// held.
    pub(crate) fn cover(&mut self, watermark: i64) {
        self.watermark = watermark;
    }

    /// Fills the buffer at start from the newest rows at or below the
    /// watermark, given newest first, leaving out those erased during the
    /// read. `stopped_early` says the read stopped at a limit, so older
    /// rows exist: the floor is then one below the oldest row given
    /// (wrapping at the lowest sequence, as Go's subtraction does), whatever
    /// the floor was. A read that stopped early gave at least one row; with
    /// none, the floor is left as it is.
    pub(crate) fn prefill(&mut self, newest_first: Vec<BufferEntry>, stopped_early: bool) {
        if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
            self.buffer.floor = oldest.metadata.seq.wrapping_sub(1);
        }
        for entry in newest_first.into_iter().rev() {
            self.add_unless_erased(entry);
        }
    }

    /// Removes the erased sequences from the buffer and, while a read is in
    /// progress, keeps them so that the read does not take them.
    pub(crate) fn drop_erased(&mut self, erased: &HashSet<i64>) {
        self.buffer.drop_erased(erased);
        if self.reading {
            self.erased_while_reading.extend(erased);
        }
    }

    /// The first entry above `position` that `matches`, or that the
    /// position is below the floor, or that nothing matching is buffered
    /// above it, with the floor and the watermark of the same state.
    pub(crate) fn read(
        &self,
        position: i64,
        matches: impl Fn(&EventMetadata) -> bool,
    ) -> BufferRead {
        let entries = &self.buffer.entries;
        let (outcome, queued) = if position < self.buffer.floor {
            (ReadOutcome::BelowFloor, entries.len())
        } else {
            let first = self.buffer.first_above(position);
            let found = entries
                .range(first..)
                .enumerate()
                .find(|(_, entry)| matches(&entry.metadata));
            match found {
                Some((offset, entry)) => (
                    ReadOutcome::Found(Box::new(entry.clone())),
                    entries.len() - first - offset - 1,
                ),
                None => (ReadOutcome::Nothing, 0),
            }
        };
        BufferRead {
            outcome,
            floor: self.buffer.floor,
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
