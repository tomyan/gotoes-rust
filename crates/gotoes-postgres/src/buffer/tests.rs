//! Tests for the store's buffer. Go's tests of these files all run against
//! a database; each test here that checks the buffer's part of one names it.
//! `golden.rs` replays the scripts Go's buffer was driven through.

use std::collections::HashSet;

use gotoes::{EventMetadata, Origin, Seq};
use time::OffsetDateTime;

use super::event_buffer::BufferEntry;
use super::reader_buffer::ReaderBuffer;
use super::stats::BufferStats;

mod erasure;
mod event_buffer;
mod golden;
mod prefill;
mod reader_buffer;

/// The payload `golden/gen/postgres_buffer_gen_test.go.txt` gives the row
/// at `seq`: `size` letters, starting at a letter the sequence chooses.
fn payload(seq: i64, size: usize) -> Vec<u8> {
    let first = u8::try_from(seq.rem_euclid(26)).expect("below 26");
    (0..size)
        .map(|index| b'a' + (first + u8::try_from(index % 26).expect("below 26")) % 26)
        .collect()
}

/// A quote event's row at `seq` with a payload of `size` bytes.
fn entry(seq: i64, size: usize) -> BufferEntry {
    BufferEntry {
        metadata: EventMetadata {
            seq: Seq::try_from(seq).expect("a buffer entry's sequence is 1 or more"),
            id: format!("quote-event-{seq}"),
            owner: "team:demo".to_owned(),
            created: OffsetDateTime::UNIX_EPOCH,
            schema_type: "quote_received_v1".to_owned(),
            aggregate_type: "quote".to_owned(),
            aggregate_id: format!("quote-{seq}"),
            namespace: "delivery".to_owned(),
            erasure: None,
            origin: Origin::default(),
        },
        data: payload(seq, size),
    }
}

/// Rows of `size` bytes at each sequence from `first` to `last`.
fn entries(first: i64, last: i64, size: usize) -> Vec<BufferEntry> {
    (first..=last).map(|seq| entry(seq, size)).collect()
}

fn set(seqs: &[i64]) -> HashSet<Seq> {
    seqs.iter().map(|&seq| self::seq(seq)).collect()
}

/// The sequence `seq`, which must be 1 or above.
fn seq(seq: i64) -> Seq {
    Seq::try_from(seq).expect("a sequence is 1 or more")
}

/// A position, floor or watermark written as Go writes it: 0 is `None`,
/// Go's "before the first sequence" (decision 25).
fn at(seq: i64) -> Option<Seq> {
    (seq != 0).then(|| self::seq(seq))
}

/// The buffer's stats, with Go's zeros for "none": `oldest` and `newest`
/// of 0 are an empty buffer, a `watermark` of 0 is none.
fn stats(entries: usize, bytes: usize, oldest: i64, newest: i64, watermark: i64) -> BufferStats {
    BufferStats {
        entries,
        bytes,
        held: (oldest != 0).then(|| seq(oldest)..=seq(newest)),
        watermark: at(watermark),
    }
}

/// The reader's floor, as a read gives it.
fn floor_of(reader: &ReaderBuffer) -> Option<Seq> {
    reader.read(None, |_| false).floor
}

fn every(_: &EventMetadata) -> bool {
    true
}
