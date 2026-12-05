//! The buffer's entries, its byte bound and its floor (Go's `buffer.go`).

use std::collections::{HashSet, VecDeque};

use gotoes::{EventMetadata, Seq};

use super::stats::BufferStats;

/// One buffered row: its metadata and its stored JSON, never a decoded
/// value. The bytes are not written after the entry is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BufferEntry {
    /// The row's metadata.
    pub(crate) metadata: EventMetadata,
    /// The row's payload as stored.
    pub(crate) data: Vec<u8>,
}

/// The rows in (floor, covered] that are neither internal nor erased, in
/// sequence order.
///
/// It holds at most `bound` bytes of stored payload (the sum of the lengths
/// of `data`), dropping its oldest entries when it would hold more; one
/// entry larger than the bound is held on its own. A consumer at or above
/// `floor` reads the buffer and one below it reads the table up to `floor`.
#[derive(Debug)]
pub(crate) struct EventBuffer {
    /// The entries, lowest sequence first.
    entries: VecDeque<BufferEntry>,
    bytes: usize,
    bound: usize,
    /// Every row above it and at or below the reader's watermark is an
    /// entry; `None`, Go's zero, when that holds for every row. Eviction
    /// raises it to the evicted sequence.
    floor: Option<Seq>,
}

impl EventBuffer {
    /// An empty buffer that holds at most `bound` bytes of stored payload.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            bound,
            floor: None,
        }
    }

    /// Appends an entry, then evicts to the bound. The entry's sequence
    /// must be above every entry held; it is not checked.
    pub(crate) fn add(&mut self, entry: BufferEntry) {
        self.bytes += entry.data.len();
        self.entries.push_back(entry);
        self.evict_to_bound();
    }

    /// Drops the oldest entries while the bytes exceed the bound and more
    /// than one entry is held.
    fn evict_to_bound(&mut self) {
        while self.bytes > self.bound && self.entries.len() > 1 {
            let Some(oldest) = self.entries.pop_front() else {
                return;
            };
            self.bytes -= oldest.data.len();
            self.floor = Some(oldest.metadata.seq);
        }
    }

    /// Every row above it and at or below the reader's watermark is an
    /// entry.
    pub(crate) fn floor(&self) -> Option<Seq> {
        self.floor
    }

    /// Sets the floor, whatever it was. The prefill at start sets it below
    /// the oldest row it read when older rows exist.
    pub(crate) fn set_floor(&mut self, floor: Option<Seq>) {
        self.floor = floor;
    }

    /// The number of entries held.
    pub(crate) fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// The first entry above `position` that `matches`, with the number of
    /// entries above it. `None` when no entry above `position` matches. A
    /// `position` of `None`, Go's zero, is below every entry.
    pub(crate) fn first_matching_above(
        &self,
        position: Option<Seq>,
        matches: impl Fn(&EventMetadata) -> bool,
    ) -> Option<(&BufferEntry, usize)> {
        let first = self.first_above(position);
        let (offset, entry) = self
            .entries
            .range(first..)
            .enumerate()
            .find(|(_, entry)| matches(&entry.metadata))?;
        Some((entry, self.entries.len() - first - offset - 1))
    }

    /// The index of the first entry above `position`, or the number of
    /// entries. A `position` of `None` is below every entry.
    pub(crate) fn first_above(&self, position: Option<Seq>) -> usize {
        self.entries
            .partition_point(|entry| Some(entry.metadata.seq) <= position)
    }

    /// Removes the entries at the given sequences. The floor does not move:
    /// the erased rows are gone from the table too, so the buffer still
    /// holds every remaining row above it.
    pub(crate) fn drop_erased(&mut self, erased: &HashSet<Seq>) {
        let mut dropped = 0;
        self.entries.retain(|entry| {
            let erased = erased.contains(&entry.metadata.seq);
            if erased {
                dropped += entry.data.len();
            }
            !erased
        });
        self.bytes -= dropped;
    }

    /// The entries, bytes and sequence range held. The watermark is `None`,
    /// as Go's is zero: the buffer does not know it.
    pub(crate) fn stats(&self) -> BufferStats {
        let held = self
            .entries
            .front()
            .zip(self.entries.back())
            .map(|(oldest, newest)| oldest.metadata.seq..=newest.metadata.seq);
        BufferStats {
            entries: self.entries.len(),
            bytes: self.bytes,
            held,
            watermark: None,
        }
    }
}
