//! The buffer's entries, its byte bound and its floor (Go's `buffer.go`).

use std::collections::{HashSet, VecDeque};

use gotoes::EventMetadata;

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
    pub(super) entries: VecDeque<BufferEntry>,
    bytes: usize,
    bound: usize,
    /// Every row above it and at or below the reader's watermark is an
    /// entry. Eviction raises it to the evicted sequence.
    pub(super) floor: i64,
}

impl EventBuffer {
    /// An empty buffer that holds at most `bound` bytes of stored payload.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            bound,
            floor: 0,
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
            self.floor = oldest.metadata.seq.get();
        }
    }

    /// Every row above it and at or below the reader's watermark is an
    /// entry.
    pub(crate) fn floor(&self) -> i64 {
        self.floor
    }

    /// Sets the floor, whatever it was. The prefill at start sets it below
    /// the oldest row it read when older rows exist.
    pub(crate) fn set_floor(&mut self, floor: i64) {
        self.floor = floor;
    }

    /// The number of entries held.
    pub(crate) fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// The first entry above `seq` that `matches`, with the number of
    /// entries above it. `None` when no entry above `seq` matches.
    pub(crate) fn first_matching_above(
        &self,
        seq: i64,
        matches: impl Fn(&EventMetadata) -> bool,
    ) -> Option<(&BufferEntry, usize)> {
        let first = self.first_above(seq);
        let (offset, entry) = self
            .entries
            .range(first..)
            .enumerate()
            .find(|(_, entry)| matches(&entry.metadata))?;
        Some((entry, self.entries.len() - first - offset - 1))
    }

    /// The index of the first entry above `seq`, or the number of entries.
    pub(crate) fn first_above(&self, seq: i64) -> usize {
        self.entries
            .partition_point(|entry| entry.metadata.seq.get() <= seq)
    }

    /// Removes the entries at the given sequences. The floor does not move:
    /// the erased rows are gone from the table too, so the buffer still
    /// holds every remaining row above it.
    pub(crate) fn drop_erased(&mut self, erased: &HashSet<i64>) {
        let mut dropped = 0;
        self.entries.retain(|entry| {
            let erased = erased.contains(&entry.metadata.seq.get());
            if erased {
                dropped += entry.data.len();
            }
            !erased
        });
        self.bytes -= dropped;
    }

    /// The entries, bytes and sequence range held. The watermark is zero:
    /// the buffer does not know it.
    pub(crate) fn stats(&self) -> BufferStats {
        let seq = |entry: Option<&BufferEntry>| entry.map_or(0, |entry| entry.metadata.seq.get());
        BufferStats {
            entries: self.entries.len(),
            bytes: self.bytes,
            oldest_seq: seq(self.entries.front()),
            newest_seq: seq(self.entries.back()),
            watermark: 0,
        }
    }
}
