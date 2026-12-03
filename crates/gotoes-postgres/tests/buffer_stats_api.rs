//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public. `BufferStats` is non-exhaustive, so only the
//! crate makes one with values; its default is made here.

use gotoes_postgres::BufferStats;

/// Every field, named with its type.
fn every_field(stats: BufferStats) -> (usize, usize, i64, i64, i64) {
    let BufferStats {
        entries,
        bytes,
        oldest_seq,
        newest_seq,
        watermark,
        ..
    } = stats;
    (entries, bytes, oldest_seq, newest_seq, watermark)
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero compares with
// the zero value.
#[test]
fn the_default_buffer_stats_are_all_zero() {
    assert_eq!(every_field(BufferStats::default()), (0, 0, 0, 0, 0));
}

#[test]
fn given_only_public_items_then_buffer_stats_are_read_copied_compared_and_debugged() {
    let stats = BufferStats::default();

    let copy = stats;

    assert_eq!(copy, stats.clone());
    assert_eq!(every_field(copy), every_field(stats));
    assert_eq!(
        format!("{stats:?}"),
        "BufferStats { entries: 0, bytes: 0, oldest_seq: 0, newest_seq: 0, watermark: 0 }"
    );
}
