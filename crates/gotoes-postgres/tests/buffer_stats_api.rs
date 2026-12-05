//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public. `BufferStats` is non-exhaustive, so a caller
//! starts from its default and sets the public fields.

use std::ops::RangeInclusive;

use gotoes::Seq;
use gotoes_postgres::BufferStats;

/// Every field, named with its type.
fn every_field(stats: &BufferStats) -> (usize, usize, Option<RangeInclusive<Seq>>, Option<Seq>) {
    let BufferStats {
        entries,
        bytes,
        held,
        watermark,
        ..
    } = stats;
    (*entries, *bytes, held.clone(), *watermark)
}

// Go: postgresstore/buffer_stats_test.go,
// TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero compares with
// the zero value; Go's zero sequences are `None` here (slice I5b).
#[test]
fn the_default_buffer_stats_hold_nothing_and_have_no_watermark() {
    assert_eq!(every_field(&BufferStats::default()), (0, 0, None, None));
}

#[test]
fn given_only_public_items_then_buffer_stats_are_set_read_cloned_compared_and_debugged() {
    let seq = |value| Seq::try_from(value).expect("a sequence is 1 or more");
    let mut stats = BufferStats::default();
    stats.entries = 2;
    stats.bytes = 40;
    stats.held = Some(seq(7)..=seq(8));
    stats.watermark = Some(seq(9));

    let copy = stats.clone();

    assert_eq!(copy, stats);
    assert_ne!(copy, BufferStats::default());
    assert_eq!(
        every_field(&copy),
        (2, 40, Some(seq(7)..=seq(8)), Some(seq(9)))
    );
    assert_eq!(
        format!("{stats:?}"),
        "BufferStats { entries: 2, bytes: 40, held: Some(Seq(7)..=Seq(8)), watermark: Some(Seq(9)) }"
    );
}
