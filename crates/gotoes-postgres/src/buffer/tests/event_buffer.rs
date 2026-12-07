//! Tests for the entries, the byte bound, eviction and the floor.

use super::super::DEFAULT_BUFFER_BYTES;
use super::super::event_buffer::BufferEntry;
use super::super::event_buffer::EventBuffer;
use super::super::stats::BufferStats;
use super::{at, entries, entry, every, seq, set, stats};

/// Every entry held, oldest first, read through the buffer's own reads.
fn held(buffer: &EventBuffer) -> Vec<BufferEntry> {
    let mut held = Vec::new();
    let mut position = None;
    while let Some((found, _)) = buffer.first_matching_above(position, every) {
        position = Some(found.metadata.seq);
        held.push(found.clone());
    }
    held
}

fn seqs(buffer: &EventBuffer) -> Vec<i64> {
    held(buffer)
        .iter()
        .map(|entry| entry.metadata.seq.get())
        .collect()
}

fn filled(bound: usize, rows: Vec<BufferEntry>) -> EventBuffer {
    let mut buffer = EventBuffer::new(bound);
    for row in rows {
        buffer.add(row);
    }
    buffer
}

/// The buffer's stats: it does not know the watermark.
fn buffer_stats(entries: usize, bytes: usize, oldest: i64, newest: i64) -> BufferStats {
    stats(entries, bytes, oldest, newest, 0)
}

// Go: postgresstore/config.go, DefaultBufferBytes ("64 MiB of stored
// payload"); docs/design/streaming.md gives it as 67,108,864 bytes.
#[test]
fn the_default_bound_is_64_mebibytes() {
    assert_eq!(DEFAULT_BUFFER_BYTES.get(), 67_108_864);
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero. The store's
// part (no reader before Start) comes with the store; this is the value.
#[test]
fn given_no_entries_then_every_stat_is_zero() {
    let buffer = EventBuffer::new(100);

    assert_eq!(buffer.stats(), BufferStats::default());
    assert_eq!(buffer.stats(), buffer_stats(0, 0, 0, 0));
    assert_eq!(buffer.floor(), at(0));
}

#[test]
fn given_rows_within_the_bound_then_all_are_held_in_order_and_bytes_is_the_sum_of_payload_lengths()
{
    let mut buffer = EventBuffer::new(100);

    buffer.add(entry(4, 10));
    buffer.add(entry(5, 0));
    buffer.add(entry(9, 25));

    assert_eq!(seqs(&buffer), [4, 5, 9]);
    assert_eq!(buffer.stats(), buffer_stats(3, 35, 4, 9));
    assert_eq!(buffer.floor(), at(0));
    assert_eq!(held(&buffer)[2], entry(9, 25), "the entry is held as given");
}

#[test]
fn given_rows_that_total_exactly_the_bound_then_none_is_evicted() {
    let buffer = filled(30, entries(1, 3, 10));

    assert_eq!(buffer.stats(), buffer_stats(3, 30, 1, 3));
    assert_eq!(buffer.floor(), at(0));
}

#[test]
fn given_one_byte_over_the_bound_then_the_oldest_entry_is_evicted_and_the_floor_is_its_sequence() {
    let mut buffer = filled(30, entries(1, 3, 10));

    buffer.add(entry(4, 1));

    assert_eq!(seqs(&buffer), [2, 3, 4]);
    assert_eq!(buffer.stats(), buffer_stats(3, 21, 2, 4));
    assert_eq!(buffer.floor(), at(1));
}

#[test]
fn given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted() {
    let mut buffer = filled(30, vec![entry(2, 10), entry(5, 10), entry(7, 10)]);

    buffer.add(entry(8, 15));

    assert_eq!(seqs(&buffer), [7, 8]);
    assert_eq!(buffer.stats(), buffer_stats(2, 25, 7, 8));
    assert_eq!(buffer.floor(), at(5));
}

// Go: postgresstore/buffer_bound_test.go,
// TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved.
// The buffer's part, with the test's bound and row count; the payloads here
// are exactly 1,024 bytes, so the counts are exact.
#[test]
fn given_three_times_the_bound_added_then_bytes_stay_at_the_bound_and_the_oldest_entry_moved() {
    const BOUND: usize = 16 * 1024;
    let mut buffer = EventBuffer::new(BOUND);

    for row in entries(1, 48, 1024) {
        buffer.add(row);
        assert!(buffer.stats().bytes <= BOUND, "{:?}", buffer.stats());
    }

    assert_eq!(buffer.stats(), buffer_stats(16, BOUND, 33, 48));
    assert_eq!(buffer.floor(), at(32));
}

// Go: postgresstore/buffer_bound_test.go,
// TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt.
#[test]
fn given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it() {
    const BOUND: usize = 16 * 1024;
    let mut buffer = EventBuffer::new(BOUND);

    buffer.add(entry(1, 4 * BOUND));

    assert_eq!(buffer.stats(), buffer_stats(1, 4 * BOUND, 1, 1));
    assert_eq!(buffer.floor(), at(0));

    buffer.add(entry(2, 1024));

    assert_eq!(buffer.stats(), buffer_stats(1, 1024, 2, 2));
    assert_eq!(buffer.floor(), at(1));
}

#[test]
fn given_entries_held_when_a_row_larger_than_the_bound_is_added_then_it_evicts_all_of_them() {
    let mut buffer = filled(30, entries(1, 3, 10));

    buffer.add(entry(4, 31));

    assert_eq!(buffer.stats(), buffer_stats(1, 31, 4, 4));
    assert_eq!(buffer.floor(), at(3));
}

#[test]
fn given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing() {
    let mut buffer = filled(0, entries(1, 3, 2));
    assert_eq!(buffer.stats(), buffer_stats(1, 2, 3, 3));

    buffer.add(entry(4, 0));
    assert_eq!(buffer.stats(), buffer_stats(1, 0, 4, 4));

    buffer.add(entry(5, 0));
    assert_eq!(buffer.stats(), buffer_stats(2, 0, 4, 5));
    assert_eq!(buffer.floor(), at(3));
}

#[test]
fn first_above_is_the_index_of_the_first_entry_with_a_higher_sequence() {
    let buffer = filled(
        100,
        vec![entry(3, 1), entry(4, 1), entry(8, 1), entry(9, 1)],
    );

    let found: Vec<usize> = [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, i64::MAX]
        .into_iter()
        .map(|seq| buffer.first_above(at(seq)))
        .collect();

    assert_eq!(found, [0, 0, 0, 1, 2, 2, 2, 3, 4, 4, 4]);
    assert_eq!(EventBuffer::new(100).first_above(None), 0);
}

#[test]
fn given_erased_sequences_then_those_entries_go_the_rest_keep_their_order_and_the_floor_stays() {
    let mut buffer = filled(
        40,
        vec![entry(1, 10), entry(2, 10), entry(3, 3), entry(4, 9)],
    );
    buffer.add(entry(5, 10));
    buffer.add(entry(6, 7));
    assert_eq!(
        (seqs(&buffer), buffer.floor()),
        (vec![2, 3, 4, 5, 6], at(1))
    );

    buffer.drop_erased(&set(&[4, 6, 1, 77]));

    assert_eq!(seqs(&buffer), [2, 3, 5]);
    assert_eq!(buffer.stats(), buffer_stats(3, 23, 2, 5));
    assert_eq!(buffer.floor(), at(1));
}

#[test]
fn given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before() {
    let mut buffer = filled(30, entries(1, 4, 10));

    buffer.drop_erased(&set(&[2, 3, 4]));

    assert_eq!(buffer.stats(), buffer_stats(0, 0, 0, 0));
    assert_eq!(buffer.floor(), at(1));

    buffer.drop_erased(&set(&[]));
    for row in entries(5, 8, 10) {
        buffer.add(row);
    }

    assert_eq!(buffer.stats(), buffer_stats(3, 30, 6, 8));
    assert_eq!(buffer.floor(), at(5));
}

// Go: postgresstore/buffer_bound_sweep_test.go,
// TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound.
// The buffer's part. Go appends 200 MiB as 3,200 rows of 64 KiB; this adds
// the same 200 MiB as 200 rows of 1 MiB, which reaches the bound the same way.
#[test]
fn given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound() {
    const MEBIBYTE: usize = 1 << 20;
    let mut buffer = EventBuffer::new(DEFAULT_BUFFER_BYTES.get());

    for seq in 1..=200 {
        let mut row = entry(seq, 0);
        row.data = vec![b'x'; MEBIBYTE];
        buffer.add(row);
        assert!(
            buffer.stats().bytes <= DEFAULT_BUFFER_BYTES.get(),
            "at {seq}"
        );
    }

    assert_eq!(
        buffer.stats(),
        buffer_stats(64, DEFAULT_BUFFER_BYTES.get(), 137, 200)
    );
    assert_eq!(buffer.floor(), at(136));
}

// Go: postgresstore/buffer_bound_test.go,
// TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_ThenNothingAboveTheHeldSequenceIsBufferedUntilItCommitsAndTheBoundHolds.
// The buffer's part: once the held row commits, the buffer takes it and the
// rows above it and evicts to the bound, past the held row. That nothing
// above it is buffered before then is the watermark's rule, with the reader.
#[test]
fn given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_then_the_bound_holds_and_that_row_is_evicted()
 {
    const BOUND: usize = 16 * 1024;
    let mut buffer = filled(BOUND, entries(1, 16, 1024));
    assert_eq!(buffer.stats(), buffer_stats(16, BOUND, 1, 16));
    let held = 17;

    for row in entries(held, held + 32, 1024) {
        buffer.add(row);
        assert!(buffer.stats().bytes <= BOUND);
    }

    assert_eq!(buffer.stats(), buffer_stats(16, BOUND, 34, 49));
    let oldest = buffer.stats().held.map(|held| *held.start());
    assert!(oldest > Some(seq(held)));
}
