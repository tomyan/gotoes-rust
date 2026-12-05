//! Tests for the fill at start.

use super::super::reader_buffer::{BufferRead, ReadOutcome, ReaderBuffer};
use super::super::stats::BufferStats;
use super::{at, entry, every, floor_of, set, stats};

fn prefilled(
    bound: usize,
    watermark: i64,
    newest_first: &[i64],
    size: usize,
    stopped_early: bool,
) -> ReaderBuffer {
    let mut reader = ReaderBuffer::new(bound);
    reader.cover(at(watermark));
    reader.begin_read();
    reader.prefill(
        newest_first.iter().map(|&seq| entry(seq, size)).collect(),
        stopped_early,
    );
    reader.end_read();
    reader
}

fn outcome_seq(read: &BufferRead) -> Option<i64> {
    match &read.outcome {
        ReadOutcome::Found(found) => Some(found.metadata.seq.get()),
        ReadOutcome::BelowFloor | ReadOutcome::Nothing => None,
    }
}

// Go: postgresstore/buffer_prefill_test.go,
// TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint.
// The buffer's part: a sequence among the rows that is not buffered (there,
// the gap marker, an internal row) leaves the rows on either side as entries.
#[test]
fn given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero() {
    let reader = prefilled(100, 6, &[5, 4, 2, 1], 10, false);

    assert_eq!(reader.stats(), stats(4, 40, 1, 5, 6));
    assert_eq!(floor_of(&reader), at(0));
    let read = reader.read(at(0), every);
    assert_eq!((outcome_seq(&read), read.queued), (Some(1), 3));
    let read = reader.read(at(2), every);
    assert_eq!((outcome_seq(&read), read.queued), (Some(4), 1));
}

#[test]
fn given_an_empty_table_then_the_buffer_is_empty_and_the_floor_is_zero() {
    let reader = prefilled(100, 0, &[], 10, false);

    assert_eq!(reader.stats(), BufferStats::default());
    assert_eq!(floor_of(&reader), at(0));
}

// Go: postgresstore/buffer_prefill_test.go,
// TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour.
// The buffer's part: the read stopped early after the newest four rows, so
// the oldest row is below the floor and is read from the table.
#[test]
fn given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken()
{
    const MEBIBYTE: usize = 1 << 20;
    let reader = prefilled(64 * MEBIBYTE, 5, &[5, 4, 3, 2], MEBIBYTE, true);

    assert_eq!(reader.stats(), stats(4, 4 * MEBIBYTE, 2, 5, 5));
    assert_eq!(floor_of(&reader), at(1));
    let read = reader.read(at(0), every);
    assert_eq!(
        (&read.outcome, read.floor, read.queued),
        (&ReadOutcome::BelowFloor, at(1), 4)
    );
    assert_eq!(outcome_seq(&reader.read(at(1), every)), Some(2));
}

// Go: postgresstore/buffer_prefill_test.go,
// TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip
// and
// TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder.
// The buffer's part: given the newest thousand rows of fifteen hundred.
#[test]
fn given_the_newest_thousand_of_fifteen_hundred_rows_then_they_are_held_and_a_stream_below_reads_the_table()
 {
    let newest_first: Vec<i64> = (501..=1500).rev().collect();

    let reader = prefilled(64 << 20, 1500, &newest_first, 30, true);

    assert_eq!(reader.stats(), stats(1000, 30_000, 501, 1500, 1500));
    assert_eq!(floor_of(&reader), at(500));
    assert_eq!(reader.read(at(499), every).outcome, ReadOutcome::BelowFloor);
    let read = reader.read(at(500), every);
    assert_eq!((outcome_seq(&read), read.queued), (Some(501), 999));
}

#[test]
fn given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row() {
    let reader = prefilled(100, 20, &[20, 17], 10, true);

    assert_eq!(floor_of(&reader), at(16));
    assert_eq!(reader.read(at(15), every).outcome, ReadOutcome::BelowFloor);
    assert_eq!(outcome_seq(&reader.read(at(16), every)), Some(17));
}

#[test]
fn given_more_than_the_bound_read_then_adding_evicts_the_oldest_and_raises_the_floor_further() {
    let reader = prefilled(25, 9, &[9, 8, 7, 6], 10, true);

    assert_eq!(reader.stats(), stats(2, 20, 8, 9, 9));
    assert_eq!(floor_of(&reader), at(7));
}

#[test]
fn prefill_does_not_move_the_watermark() {
    let reader = prefilled(100, 9, &[4, 3], 10, false);

    assert_eq!(reader.stats().watermark, at(9));
}

// Go: postgresstore/buffer_erase_test.go,
// TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem.
// The buffer's part: the erasure arrives between the read's start and its
// rows.
#[test]
fn given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row() {
    let mut reader = ReaderBuffer::new(100);
    reader.cover(at(2));
    reader.begin_read();

    reader.drop_erased(&set(&[1]));
    reader.prefill(vec![entry(2, 10), entry(1, 10)], false);
    reader.end_read();

    assert_eq!(reader.stats(), stats(1, 10, 2, 2, 2));
    assert_eq!(outcome_seq(&reader.read(at(0), every)), Some(2));
}

#[test]
fn given_the_oldest_row_of_an_early_stop_erased_then_the_floor_is_still_just_below_it() {
    let mut reader = ReaderBuffer::new(100);
    reader.cover(at(9));
    reader.begin_read();

    reader.drop_erased(&set(&[7]));
    reader.prefill(vec![entry(9, 10), entry(8, 10), entry(7, 10)], true);

    assert_eq!(reader.stats(), stats(2, 20, 8, 9, 9));
    assert_eq!(floor_of(&reader), at(6));
}

#[test]
fn given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero() {
    let reader = prefilled(100, 9, &[9, 8, 5], 10, false);

    assert_eq!(floor_of(&reader), at(0));
    let read = reader.read(at(0), every);
    assert_eq!(
        (outcome_seq(&read), read.floor, read.queued),
        (Some(5), None, 2)
    );
}

// Go: postgresstore/shared_reader_buffer.go, prefill: the floor is the
// oldest row's sequence less one, which is Go's 0 for a row at 1; here
// `None` (slice I5b).
#[test]
fn given_an_early_stop_whose_oldest_row_is_the_first_sequence_then_there_is_no_floor() {
    let reader = prefilled(100, 3, &[3, 2, 1], 10, true);

    assert_eq!(floor_of(&reader), None);
    assert_eq!(outcome_seq(&reader.read(None, every)), Some(1));
    assert_eq!(reader.stats(), stats(3, 30, 1, 3, 3));
}

#[test]
fn given_rows_above_the_watermark_then_prefill_leaves_the_watermark() {
    let reader = prefilled(100, 2, &[5, 4], 10, false);

    assert_eq!(reader.stats(), stats(2, 20, 4, 5, 2));
}

#[test]
fn given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row() {
    let mut reader = ReaderBuffer::new(10);
    for seq in 1..=6 {
        reader.take(entry(seq, 10));
    }
    reader.drop_erased(&set(&[6]));
    assert_eq!((floor_of(&reader), reader.stats().entries), (at(5), 0));

    reader.prefill(vec![entry(4, 5), entry(3, 5)], true);

    assert_eq!(floor_of(&reader), at(2));
    assert_eq!(reader.stats(), stats(2, 10, 3, 4, 6));
}

// Go: postgresstore/shared_reader_buffer.go, prefill: the floor is set only
// when the read stopped early, and the rows are added to the entries held.
#[test]
fn given_entries_held_and_a_floor_above_zero_then_a_prefill_of_every_row_keeps_both() {
    let mut reader = ReaderBuffer::new(10);
    for seq in 1..=6 {
        reader.take(entry(seq, 10));
    }
    assert_eq!(floor_of(&reader), at(5));

    reader.begin_read();
    reader.prefill(Vec::new(), false);
    reader.end_read();

    assert_eq!(floor_of(&reader), at(5));
    assert_eq!(reader.stats(), stats(1, 10, 6, 6, 6));
}
