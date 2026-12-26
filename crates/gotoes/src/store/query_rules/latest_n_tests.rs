//! Tests of `ResolvedStart` for a `LatestN` start: the position it reads
//! from, the start it reports (founder decision 94), its window and its
//! events. Go: `cursorBeforeLatestN` (`memorystore/store.go`), from which
//! the reported start departs; the memory store's `live/start_tests.rs`
//! and `query/start_tests.rs` test the same rules through the store.

use std::cell::Cell;
use std::num::NonZeroU32;

use super::fixture_tests::{
    NOW, counted, delivery, expiring, newest_first, no_events, received, seqs,
};
use super::start_tests::{five, historical, latest, live, resolved, window};
use super::{ResolvedStart, Selection};
use crate::StartWindow;
use crate::fixture_tests::seq;

#[test]
fn given_the_first_of_the_last_n_at_sequence_one_then_it_reads_from_the_first_event() {
    let events = vec![received(1, "delivery-1"), received(2, "delivery-1")];

    let start = resolved(&events, &historical(latest(2)));

    assert_eq!(start.position(), None);
    assert_eq!(start.start_after(), None);
}

#[test]
fn given_none_selected_then_the_window_is_empty() {
    let events = vec![received(1, "delivery-2")];

    let start = resolved(&events, &historical(latest(2)));

    assert_eq!(start.window(), Some(StartWindow::Empty));
    assert_eq!(start.into_latest().map(|events| events.len()), Some(0));
}

#[test]
fn given_a_limit_then_the_window_and_events_are_the_oldest_of_the_last_n() {
    let events = five();
    let limit = NonZeroU32::new(2).expect("two");

    let start = resolved(&events, &historical(latest(3)).with_limit(limit));

    assert_eq!(start.position(), Some(seq(1)));
    assert_eq!(start.window(), Some(window(2, 3, 2)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2, 3]);
}

#[test]
fn given_a_live_query_then_it_keeps_the_window_and_not_the_events() {
    let events = five();

    let start = resolved(&events, &live(latest(2)));

    assert_eq!(start.position(), Some(seq(2)));
    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(start.window(), Some(window(3, 5, 2)));
    assert!(start.into_latest().is_none());
}

#[test]
fn given_a_to_seq_then_the_last_n_are_at_or_below_it() {
    let events = five();

    let start = resolved(&events, &historical(latest(1)).with_to_seq(seq(4)));

    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [3]);
}

/// Founder decision 94.
#[test]
fn given_more_than_n_selected_then_it_reads_from_and_reports_one_below_the_last_n() {
    let events = five();

    let start = resolved(&events, &historical(latest(2)));

    assert_eq!(start.position(), Some(seq(2)));
    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(start.window(), Some(window(3, 5, 2)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [3, 5]);
}

/// Founder decision 94: not the stored event before the first, as Go's
/// `cursorBeforeLatestN` reports it.
#[test]
fn given_gaps_in_the_sequences_then_it_reports_one_below_the_first_of_the_last_n() {
    let events = vec![received(2, "delivery-1"), received(7, "delivery-1")];

    let start = resolved(&events, &historical(latest(1)));

    assert_eq!(start.start_after(), Some(seq(6)));
    assert_eq!(start.position(), Some(seq(6)));
}

/// Founder decision 94: not `None`, as Go's `cursorBeforeLatestN` reports
/// when `n` or fewer match.
#[test]
fn given_exactly_n_selected_then_it_reads_from_and_reports_one_below_the_first() {
    let events = five();

    let start = resolved(&events, &historical(latest(3)));

    assert_eq!(start.position(), Some(seq(1)));
    assert_eq!(start.start_after(), Some(seq(1)));
    assert_eq!(start.window(), Some(window(2, 5, 3)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2, 3, 5]);
}

#[test]
fn given_fewer_than_n_selected_then_it_starts_one_below_the_first_and_keeps_them_all() {
    let events = five();

    let start = resolved(&events, &historical(latest(4)));

    assert_eq!(start.position(), Some(seq(1)));
    assert_eq!(start.start_after(), Some(seq(1)));
    assert_eq!(start.window(), Some(window(2, 5, 3)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2, 3, 5]);
}

/// Founder decision 94: as `Now` reports.
#[test]
fn given_none_selected_then_it_reads_from_and_reports_the_highest_sequence() {
    let events = vec![received(1, "delivery-2"), received(2, "delivery-2")];
    let selection = Selection::new(
        vec![delivery("delivery-1")],
        &live(latest(1)),
        NOW,
        no_events(),
    )
    .expect("a known start");

    let start = ResolvedStart::new(&selection, Some(seq(9)), NOW, newest_first(&events))
        .expect("no failure");
    let empty = ResolvedStart::new(&selection, None, NOW, no_events()).expect("no failure");

    assert_eq!(start.position(), Some(seq(9)));
    assert_eq!(start.start_after(), Some(seq(9)));
    assert_eq!(start.window(), Some(StartWindow::Empty));
    assert_eq!(empty.position(), None);
    assert_eq!(empty.start_after(), None);
}

#[test]
fn given_n_selected_then_no_older_event_is_read() {
    let events = five();
    for (n, read_to) in [(1, 1), (2, 3), (3, 4)] {
        let selection = Selection::new(
            vec![delivery("delivery-1")],
            &historical(latest(n)),
            NOW,
            no_events(),
        )
        .expect("a known start");
        let read = Cell::new(0);

        ResolvedStart::new(&selection, None, NOW, counted(&events, &read)).expect("no failure");

        assert_eq!(read.get(), read_to, "{n}");
    }
}

#[test]
fn given_fewer_than_n_selected_then_every_event_is_read() {
    let events = five();
    let selection = Selection::new(
        vec![delivery("delivery-1")],
        &historical(latest(4)),
        NOW,
        no_events(),
    )
    .expect("a known start");
    let read = Cell::new(0);

    ResolvedStart::new(&selection, None, NOW, counted(&events, &read)).expect("no failure");

    assert_eq!(read.get(), 5);
}

#[test]
fn given_an_expired_event_among_the_newest_then_it_is_not_one_of_the_last_n() {
    let events = vec![
        received(1, "delivery-1"),
        received(2, "delivery-1"),
        expiring(received(3, "delivery-1"), NOW),
    ];

    let start = resolved(&events, &historical(latest(1)));

    assert_eq!(start.start_after(), Some(seq(1)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2]);
}
