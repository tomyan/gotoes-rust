//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use gotoes_postgres::BufferStats;

#[test]
fn given_only_public_items_then_buffer_stats_are_built_read_copied_and_compared() {
    let stats = BufferStats {
        entries: 3,
        bytes: 36,
        oldest_seq: 7,
        newest_seq: 9,
        watermark: 9,
    };

    let copy = stats;

    assert_eq!(copy, stats.clone());
    assert_eq!(
        (
            stats.entries,
            stats.bytes,
            stats.oldest_seq,
            stats.newest_seq,
            stats.watermark
        ),
        (3_usize, 36_usize, 7_i64, 9_i64, 9_i64)
    );
    assert_eq!(
        format!("{stats:?}"),
        "BufferStats { entries: 3, bytes: 36, oldest_seq: 7, newest_seq: 9, watermark: 9 }"
    );
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero compares with
// the zero value.
#[test]
fn the_default_buffer_stats_are_all_zero() {
    assert_eq!(
        BufferStats::default(),
        BufferStats {
            entries: 0,
            bytes: 0,
            oldest_seq: 0,
            newest_seq: 0,
            watermark: 0,
        }
    );
}
