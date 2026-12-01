//! Tests for taking rows, the watermark and reads.

use gotoes::EventMetadata;

use super::super::reader_buffer::{BufferRead, ReadOutcome, ReaderBuffer};
use super::super::stats::BufferStats;
use super::{entries, entry, every};

/// A buffer that has taken `rows` as one range ending at `to`.
pub(super) fn taken(
    bound: usize,
    rows: Vec<super::super::event_buffer::BufferEntry>,
    to: i64,
) -> ReaderBuffer {
    let mut reader = ReaderBuffer::new(bound);
    reader.begin_read();
    for row in rows {
        reader.take(row);
    }
    reader.cover(to);
    reader.end_read();
    reader
}

fn found(seq: i64, size: usize, floor: i64, queued: usize, watermark: i64) -> BufferRead {
    BufferRead {
        outcome: ReadOutcome::Found(Box::new(entry(seq, size))),
        floor,
        queued,
        watermark,
    }
}

fn nothing(floor: i64, watermark: i64) -> BufferRead {
    BufferRead {
        outcome: ReadOutcome::Nothing,
        floor,
        queued: 0,
        watermark,
    }
}

fn below(floor: i64, queued: usize, watermark: i64) -> BufferRead {
    BufferRead {
        outcome: ReadOutcome::BelowFloor,
        floor,
        queued,
        watermark,
    }
}

fn even(metadata: &EventMetadata) -> bool {
    metadata.seq % 2 == 0
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero.
#[test]
fn given_a_new_buffer_then_every_stat_is_zero_and_a_read_finds_nothing() {
    let reader = ReaderBuffer::new(100);

    assert_eq!(reader.stats(), BufferStats::default());
    assert_eq!(reader.read(0, every), nothing(0, 0));
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend.
#[test]
fn given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them() {
    let reader = taken(100, vec![entry(7, 11), entry(8, 12), entry(9, 13)], 9);

    assert_eq!(
        reader.stats(),
        BufferStats {
            entries: 3,
            bytes: 36,
            oldest_seq: 7,
            newest_seq: 9,
            watermark: 9,
        }
    );
}

#[test]
fn each_row_taken_raises_the_watermark_to_its_sequence() {
    let mut reader = ReaderBuffer::new(100);
    reader.begin_read();

    reader.take(entry(3, 5));
    assert_eq!(
        (reader.stats().watermark, reader.stats().newest_seq),
        (3, 3)
    );

    reader.take(entry(6, 5));
    assert_eq!(
        (reader.stats().watermark, reader.stats().newest_seq),
        (6, 6)
    );
}

#[test]
fn given_internal_rows_at_the_end_of_a_range_then_cover_raises_the_watermark_above_the_newest_entry()
 {
    let reader = taken(100, entries(1, 2, 5), 6);

    assert_eq!(
        reader.stats(),
        BufferStats {
            entries: 2,
            bytes: 10,
            oldest_seq: 1,
            newest_seq: 2,
            watermark: 6,
        }
    );
    assert_eq!(reader.read(2, every), nothing(0, 6));
}

#[test]
fn cover_sets_the_watermark_it_is_given_and_changes_nothing_else() {
    let mut reader = taken(100, entries(1, 3, 5), 3);

    reader.cover(2);
    assert_eq!(reader.stats().watermark, 2);
    assert_eq!(reader.read(2, every), found(3, 5, 0, 0, 2));

    reader.cover(40);
    assert_eq!(reader.stats().watermark, 40);
    assert_eq!(reader.stats().entries, 3);
}

#[test]
fn a_read_finds_the_first_entry_above_the_position() {
    let reader = taken(
        100,
        vec![entry(2, 4), entry(3, 5), entry(5, 6), entry(6, 7)],
        6,
    );

    let wanted = [
        (0, found(2, 4, 0, 3, 6)),
        (1, found(2, 4, 0, 3, 6)),
        (2, found(3, 5, 0, 2, 6)),
        (3, found(5, 6, 0, 1, 6)),
        (4, found(5, 6, 0, 1, 6)),
        (5, found(6, 7, 0, 0, 6)),
        (6, nothing(0, 6)),
        (7, nothing(0, 6)),
        (i64::MAX, nothing(0, 6)),
    ];
    for (position, want) in wanted {
        assert_eq!(reader.read(position, every), want, "from {position}");
    }
}

// Go: postgresstore/buffer_queued_count_test.go,
// TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt.
// Go: postgresstore/buffer.go, eventBuffer.firstAbove (sort.Search for the
// first entry whose Seq is above seq), which shared_reader_buffer.go's
// sharedReader.read starts from. At the highest sequence nothing is above
// it, so a read there finds nothing, and a read one below finds it.
#[test]
fn given_an_entry_at_the_highest_sequence_then_a_read_at_it_finds_nothing_and_one_below_finds_it() {
    let mut buffer = ReaderBuffer::new(100);
    buffer.take(entry(i64::MAX - 1, 1));
    buffer.take(entry(i64::MAX, 1));
    assert_eq!(buffer.read(i64::MAX, every).outcome, ReadOutcome::Nothing);
    let ReadOutcome::Found(found) = buffer.read(i64::MAX - 1, every).outcome else {
        panic!("a read one below the highest sequence finds the entry there");
    };
    assert_eq!(found.metadata.seq, i64::MAX);
}

#[test]
fn given_five_rows_when_a_stream_reads_each_in_turn_then_each_reports_the_entries_above_it() {
    let reader = taken(1000, entries(11, 15, 20), 15);
    assert_eq!(reader.stats().entries, 5);

    let mut position = 0;
    for (index, seq) in (11..=15).enumerate() {
        let read = reader.read(position, every);

        assert_eq!(read, found(seq, 20, 0, 4 - index, 15));
        position = seq;
    }
    assert_eq!(reader.read(position, every), nothing(0, 15));
}

// Go: postgresstore/buffer_queued_count_test.go,
// TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted.
#[test]
fn given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted() {
    let reader = taken(1000, entries(21, 24, 20), 24);
    let wanted = |metadata: &EventMetadata| metadata.aggregate_id == "quote-21";

    assert_eq!(reader.read(0, wanted), found(21, 20, 0, 3, 24));
    assert_eq!(reader.read(21, wanted), nothing(0, 24));
}

#[test]
fn a_read_passes_over_entries_that_do_not_match() {
    let reader = taken(1000, entries(1, 6, 3), 7);

    assert_eq!(reader.read(0, even), found(2, 3, 0, 4, 7));
    assert_eq!(reader.read(2, even), found(4, 3, 0, 2, 7));
    assert_eq!(reader.read(5, even), found(6, 3, 0, 0, 7));
    assert_eq!(reader.read(6, even), nothing(0, 7));
    assert_eq!(reader.read(0, |_| false), nothing(0, 7));
}

#[test]
fn the_filter_is_asked_only_about_entries_above_the_position() {
    let reader = taken(1000, entries(1, 6, 3), 6);
    let asked = std::cell::RefCell::new(Vec::new());

    let read = reader.read(3, |metadata| {
        asked.borrow_mut().push(metadata.seq);
        metadata.seq == 5
    });

    assert_eq!(read, found(5, 3, 0, 1, 6));
    assert_eq!(asked.into_inner(), [4, 5]);
}

// Go: postgresstore/buffer_bound_test.go,
// TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter.
// The buffer's part: below the floor a read says so, and from the floor up
// it finds entries.
#[test]
fn given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry()
 {
    let reader = taken(30, entries(1, 5, 10), 5);
    assert_eq!(reader.stats().oldest_seq, 3);

    assert_eq!(reader.read(-1, every), below(2, 3, 5));
    assert_eq!(reader.read(0, every), below(2, 3, 5));
    assert_eq!(reader.read(1, every), below(2, 3, 5));
    assert_eq!(reader.read(1, |_| false), below(2, 3, 5));
    assert_eq!(reader.read(2, every), found(3, 10, 2, 2, 5));
    assert_eq!(reader.read(3, every), found(4, 10, 2, 1, 5));
}

#[test]
fn given_a_floor_of_zero_then_only_a_negative_position_is_below_it() {
    let reader = taken(100, entries(1, 2, 10), 2);

    assert_eq!(reader.read(-1, every), below(0, 2, 2));
    assert_eq!(reader.read(0, every), found(1, 10, 0, 1, 2));
}

// Go: BUFFERING_PLAN.md, section 2.7, "payload isolation between
// consumers"; postgresstore/payload_isolation_test.go runs the contract
// against a database.
#[test]
fn given_a_consumer_that_changes_what_it_read_then_the_next_read_is_unchanged() {
    let reader = taken(100, vec![entry(1, 8)], 1);

    let ReadOutcome::Found(mut first) = reader.read(0, every).outcome else {
        panic!("the entry is buffered");
    };
    first.data.fill(b'!');
    first.data.push(b'!');
    first.metadata.owner = "team:other".to_owned();

    assert_eq!(reader.read(0, every), found(1, 8, 0, 0, 1));
    assert_eq!(reader.stats().bytes, 8);
}

// Go: postgresstore/buffer_queued_count_test.go,
// TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds.
// The buffer's part: a row the reader has not taken is not counted, and it
// is found once it is taken.
#[test]
fn given_one_row_taken_then_nothing_is_counted_above_it_until_the_next_row_is_taken() {
    let mut reader = taken(1000, vec![entry(1, 8)], 1);

    assert_eq!(reader.read(0, every), found(1, 8, 0, 0, 1));
    assert_eq!(reader.read(1, every), nothing(0, 1));

    reader.begin_read();
    reader.take(entry(3, 8));
    reader.end_read();

    assert_eq!(reader.read(1, every), found(3, 8, 0, 0, 3));
}

#[test]
fn take_sets_the_watermark_to_its_row_with_no_read_in_progress_and_when_the_watermark_is_higher() {
    let mut reader = ReaderBuffer::new(100);

    reader.take(entry(3, 10));
    assert_eq!(reader.stats().watermark, 3);

    reader.cover(20);
    reader.take(entry(7, 10));
    assert_eq!(reader.stats().watermark, 7);
    assert_eq!(reader.stats().entries, 2);
}

// Go: postgresstore/shared_reader_buffer.go, prefill (`Seq - 1`), take and
// read (`position < r.buffer.floor`), and postgresstore/buffer.go,
// evictToBound: int64 arithmetic and comparisons with no clamp at zero.
// A PostgreSQL store's sequences start at 1; for the others the port does
// what Go does.
#[test]
fn given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero() {
    let mut reader = ReaderBuffer::new(20);
    reader.cover(-4);
    reader.begin_read();
    reader.prefill(vec![entry(-6, 10), entry(-7, 10)], true);
    reader.end_read();
    assert_eq!(reader.buffer.floor, -8);

    reader.begin_read();
    reader.take(entry(-5, 10));
    reader.take(entry(-3, 10));
    reader.end_read();

    assert_eq!(
        reader.stats(),
        BufferStats {
            entries: 2,
            bytes: 20,
            oldest_seq: -5,
            newest_seq: -3,
            watermark: -3,
        }
    );
    assert_eq!(reader.buffer.floor, -6);
    assert_eq!(reader.read(-7, every), below(-6, 2, -3));
    assert_eq!(reader.read(-6, every), found(-5, 10, -6, 1, -3));
    assert_eq!(reader.read(-5, every), found(-3, 10, -6, 0, -3));
}
