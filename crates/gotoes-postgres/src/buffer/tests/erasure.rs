//! Tests for removing erased sequences, with and without a read in progress.

use super::super::reader_buffer::{ReadOutcome, ReaderBuffer};
use super::super::stats::BufferStats;
use super::reader_buffer::taken;
use super::{entries, entry, every, set};

fn held(reader: &ReaderBuffer) -> Vec<i64> {
    let mut seqs = Vec::new();
    let mut position = reader.buffer.floor;
    while let ReadOutcome::Found(found) = reader.read(position, every).outcome {
        let seq = found.metadata.seq.get();
        assert!(seq > position, "a read from {position} found {seq}");
        position = seq;
        seqs.push(seq);
    }
    seqs
}

#[test]
fn given_no_read_in_progress_then_erased_entries_go_and_the_watermark_and_floor_stay() {
    let mut reader = taken(100, entries(1, 5, 10), 5);

    reader.drop_erased(&set(&[2, 4, 9]));

    assert_eq!(held(&reader), [1, 3, 5]);
    assert_eq!(
        reader.stats(),
        BufferStats {
            entries: 3,
            bytes: 30,
            oldest_seq: 1,
            newest_seq: 5,
            watermark: 5,
        }
    );
    assert_eq!(reader.buffer.floor, 0);
}

// Go: postgresstore/buffer_erase_test.go,
// TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem.
// The buffer's part: the read is in progress, the erasure arrives, the read
// then gives the erased row, and the row appended after is the only entry.
#[test]
fn given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it()
{
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();

    reader.drop_erased(&set(&[1]));
    reader.take(entry(1, 10));
    reader.cover(1);
    reader.end_read();

    assert_eq!(reader.stats().entries, 0);
    assert_eq!(reader.stats().watermark, 1, "the watermark passes the row");

    reader.begin_read();
    reader.take(entry(2, 10));
    reader.cover(2);
    reader.end_read();

    assert_eq!(held(&reader), [2]);
    assert_eq!(reader.stats().entries, 1);
}

#[test]
fn given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones() {
    let mut reader = taken(100, entries(1, 2, 10), 2);
    reader.begin_read();
    reader.take(entry(3, 10));

    reader.drop_erased(&set(&[2, 4]));
    reader.drop_erased(&set(&[6]));
    for row in entries(4, 7, 10) {
        reader.take(row);
    }

    assert_eq!(held(&reader), [1, 3, 5, 7]);
    assert_eq!(reader.stats().watermark, 7);
    assert_eq!(reader.stats().bytes, 40);
}

#[test]
fn given_an_erasure_with_no_read_in_progress_then_a_later_read_takes_that_sequence() {
    let mut reader = ReaderBuffer::new(100);

    reader.drop_erased(&set(&[1]));
    reader.begin_read();
    reader.take(entry(1, 10));

    assert_eq!(held(&reader), [1]);
}

#[test]
fn given_an_erasure_during_a_read_that_has_ended_then_a_later_read_takes_that_sequence() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();
    reader.drop_erased(&set(&[1]));
    reader.end_read();

    reader.begin_read();
    reader.take(entry(1, 10));
    reader.end_read();

    assert_eq!(held(&reader), [1]);
}

#[test]
fn given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();
    reader.end_read();

    reader.drop_erased(&set(&[1]));
    reader.begin_read();
    reader.take(entry(1, 10));

    assert_eq!(held(&reader), [1]);
}

#[test]
fn given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing() {
    let mut reader = taken(30, entries(1, 3, 10), 3);
    reader.begin_read();

    reader.drop_erased(&set(&[4]));
    reader.take(entry(4, 500));

    assert_eq!(held(&reader), [1, 2, 3]);
    assert_eq!(reader.buffer.floor, 0);
    assert_eq!(reader.stats().watermark, 4);
}

#[test]
fn given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();
    reader.drop_erased(&set(&[1]));
    reader.end_read();

    reader.take(entry(1, 10));

    assert_eq!(held(&reader), [1]);
}

#[test]
fn given_a_second_begin_during_a_read_then_the_erasures_are_kept() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();
    reader.drop_erased(&set(&[1]));

    reader.begin_read();
    reader.take(entry(1, 10));
    reader.take(entry(2, 10));

    assert_eq!(held(&reader), [2]);
}

#[test]
fn given_an_erased_sequence_then_it_is_kept_out_each_time_it_is_given() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();
    reader.drop_erased(&set(&[1]));

    reader.take(entry(1, 10));
    reader.take(entry(1, 10));

    assert_eq!(reader.stats().entries, 0);
}

#[test]
fn given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again() {
    let mut reader = taken(100, entries(1, 3, 10), 3);
    reader.begin_read();

    reader.drop_erased(&set(&[2, 3]));
    reader.take(entry(2, 10));
    reader.take(entry(3, 10));
    reader.take(entry(4, 10));

    assert_eq!(held(&reader), [1, 4]);
}

// Go: postgresstore/shared_reader_buffer.go, cover, sets only the
// watermark; the read in progress and its erasures last until endRead
// (postgresstore/buffer_erase.go).
#[test]
fn given_cover_during_a_read_then_the_erasures_before_and_after_it_keep_their_rows_out() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();

    reader.drop_erased(&set(&[5]));
    reader.cover(4);
    reader.drop_erased(&set(&[6]));
    reader.take(entry(5, 10));
    reader.take(entry(6, 10));
    reader.end_read();

    assert_eq!(held(&reader), [0_i64; 0]);
    assert_eq!(
        reader.stats(),
        BufferStats {
            watermark: 6,
            ..BufferStats::default()
        }
    );
}
