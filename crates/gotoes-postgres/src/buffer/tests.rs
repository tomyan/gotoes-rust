//! Tests for the store's buffer. Go's tests of these files all run against
//! a database; each test here that checks the buffer's part of one names it.
//! `golden.rs` replays the scripts Go's buffer was driven through.

use std::collections::HashSet;

use gotoes::{EventMetadata, Origin, Seq};
use time::OffsetDateTime;

use super::event_buffer::BufferEntry;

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

fn set(seqs: &[i64]) -> HashSet<i64> {
    seqs.iter().copied().collect()
}

fn every(_: &EventMetadata) -> bool {
    true
}
