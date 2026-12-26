//! Tests of `ResolvedStart`: where each start reads from, the start it
//! reports, and a `LatestN` query's window and events. Go:
//! `liveStartCursor` and `cursorBeforeLatestN` (`memorystore/store.go`);
//! the memory store's `live/start_tests.rs`, `live/reported_start_tests.rs`
//! and `query/start_tests.rs`, and the kit's start position and all-stores
//! suites, test the same rules through the stores.

use std::cell::Cell;
use std::num::NonZeroU32;

use super::fixture_tests::{
    NOW, counted, created, delivery, expiring, newest_first, no_events, received, seqs,
};
use super::{ResolvedStart, Selection};
use crate::fixture_tests::seq;
use crate::{Delivery, Event, NotSupported, QueryOptions, Seq, Start, StartWindow, WindowEnd};

fn latest(n: u32) -> Start {
    Start::LatestN(NonZeroU32::new(n).expect("a test's n is 1 or more"))
}

fn historical(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

fn live(start: Start) -> QueryOptions {
    historical(start).with_delivery(Delivery::Live)
}

/// The start of a query of delivery 1's events with `options` over
/// `events`, when the highest sequence assigned is the last event's.
fn resolved<'a>(events: &'a [Event], options: &QueryOptions) -> ResolvedStart<&'a Event> {
    let selection = Selection::new(vec![delivery("delivery-1")], options, NOW, no_events())
        .expect("a known start");
    let highest = events.last().map(|event| event.metadata.seq);
    ResolvedStart::new(&selection, highest, NOW, newest_first(events)).expect("no failure")
}

fn window(first: i64, last: i64, count: u32) -> StartWindow {
    StartWindow::Events {
        count: NonZeroU32::new(count).expect("a window of events"),
        first: WindowEnd {
            seq: seq(first),
            created: created(first),
        },
        last: WindowEnd {
            seq: seq(last),
            created: created(last),
        },
    }
}

/// Five events: delivery 1 at 2, 3 and 5, delivery 2 at 1 and 4.
fn five() -> Vec<Event> {
    vec![
        received(1, "delivery-2"),
        received(2, "delivery-1"),
        received(3, "delivery-1"),
        received(4, "delivery-2"),
        received(5, "delivery-1"),
    ]
}

#[test]
fn given_a_now_start_then_it_reads_and_reports_from_the_highest_sequence() {
    let events = five();
    let selection =
        Selection::new(Vec::new(), &live(Start::Now), NOW, no_events()).expect("a known start");
    let read = Cell::new(0);

    let start = ResolvedStart::new(&selection, Some(seq(9)), NOW, counted(&events, &read))
        .expect("no failure");

    assert_eq!(start.position(), Some(seq(9)));
    assert_eq!(start.start_after(), Some(seq(9)));
    assert_eq!(start.window(), None);
    assert_eq!(read.get(), 0);
    assert!(start.into_latest().is_none());
}

#[test]
fn given_an_after_seq_start_then_it_reads_from_the_first_event_and_reports_the_sequence() {
    let events = five();

    let start = resolved(&events, &live(Start::AfterSeq(seq(3))));

    assert_eq!(start.position(), None);
    assert_eq!(start.start_after(), Some(seq(3)));
    assert_eq!(start.window(), None);
}

#[test]
fn given_a_start_with_no_cursor_then_it_reads_from_the_first_event_and_reports_none() {
    let events = five();
    for start in [
        Start::Beginning,
        Start::Time(created(2)),
        Start::LatestOfSchemaType("quote_received_v1".to_owned()),
    ] {
        let selection =
            Selection::new(Vec::new(), &live(start.clone()), NOW, newest_first(&events))
                .expect("a known start");
        let read = Cell::new(0);

        let resolved = ResolvedStart::new(&selection, Some(seq(5)), NOW, counted(&events, &read))
            .expect("no failure");

        assert_eq!(resolved.position(), None, "{start:?}");
        assert_eq!(resolved.start_after(), None, "{start:?}");
        assert_eq!(resolved.window(), None, "{start:?}");
        assert_eq!(read.get(), 0, "{start:?}");
        assert!(resolved.into_latest().is_none(), "{start:?}");
    }
}

/// Go: `cursorBeforeLatestN`, more than n matching.
#[test]
fn given_more_than_n_selected_then_it_reports_the_stored_event_before_the_last_n() {
    let events = five();

    let start = resolved(&events, &historical(latest(2)));

    assert_eq!(start.position(), Some(seq(2)));
    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(start.window(), Some(window(3, 5, 2)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [3, 5]);
}

#[test]
fn given_an_unselected_event_just_before_the_last_n_then_it_reports_that_event() {
    let events = five();

    let start = resolved(&events, &historical(latest(1)));

    assert_eq!(start.position(), Some(seq(4)));
    assert_eq!(start.start_after(), Some(seq(4)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [5]);
}

#[test]
fn given_an_expired_event_just_before_the_last_n_then_it_reports_that_event() {
    let events = vec![
        received(1, "delivery-1"),
        expiring(received(2, "delivery-1"), NOW),
        received(3, "delivery-1"),
    ];

    let start = resolved(&events, &historical(latest(1)));

    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(start.position(), Some(seq(2)));
}

#[test]
fn given_gaps_in_the_sequences_then_it_reports_the_stored_event_and_reads_from_one_below() {
    let events = vec![received(2, "delivery-1"), received(7, "delivery-1")];

    let start = resolved(&events, &historical(latest(1)));

    assert_eq!(start.start_after(), Some(seq(2)));
    assert_eq!(start.position(), Some(seq(6)));
}

/// Go: `cursorBeforeLatestN`, `len(matching) <= n`.
#[test]
fn given_exactly_n_selected_then_it_reports_none_and_reads_from_one_below_the_first() {
    let events = five();

    let start = resolved(&events, &historical(latest(3)));

    assert_eq!(start.position(), Some(seq(1)));
    assert_eq!(start.start_after(), None);
    assert_eq!(start.window(), Some(window(2, 5, 3)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2, 3, 5]);
}

#[test]
fn given_the_first_of_the_last_n_at_sequence_one_then_it_reads_from_the_first_event() {
    let events = vec![received(1, "delivery-1"), received(2, "delivery-1")];

    let start = resolved(&events, &historical(latest(2)));

    assert_eq!(start.position(), None);
    assert_eq!(start.start_after(), None);
}

#[test]
fn given_fewer_than_n_selected_then_it_reads_from_the_first_event_and_keeps_them_all() {
    let events = five();

    let start = resolved(&events, &historical(latest(4)));

    assert_eq!(start.position(), None);
    assert_eq!(start.start_after(), None);
    assert_eq!(start.window(), Some(window(2, 5, 3)));
    assert_eq!(seqs(start.into_latest().expect("historical")), [2, 3, 5]);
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

#[test]
fn given_n_plus_one_selected_then_no_older_event_is_read() {
    let events = five();
    let options = historical(latest(1));
    let selection = Selection::new(vec![delivery("delivery-1")], &options, NOW, no_events())
        .expect("a known start");
    let read = Cell::new(0);

    let start =
        ResolvedStart::new(&selection, None, NOW, counted(&events, &read)).expect("no failure");

    assert_eq!(start.start_after(), Some(seq(4)));
    assert_eq!(read.get(), 3);
}

#[test]
fn given_the_event_before_the_last_n_is_selected_then_no_older_event_is_read() {
    let events = five();
    let options = historical(latest(2));
    let selection = Selection::new(vec![delivery("delivery-1")], &options, NOW, no_events())
        .expect("a known start");
    let read = Cell::new(0);

    ResolvedStart::new(&selection, None, NOW, counted(&events, &read)).expect("no failure");

    assert_eq!(read.get(), 4);
}

#[test]
fn given_a_failed_read_then_the_start_fails_with_it() {
    let events = five();
    let selection = Selection::new(Vec::new(), &historical(latest(9)), NOW, no_events())
        .expect("a known start");
    let failing = newest_first(&events)
        .take(2)
        .chain([Err(NotSupported::new("reading row 3"))]);

    let refused = ResolvedStart::new(&selection, None, NOW, failing).expect_err("a failure");

    assert_eq!(refused.to_string(), "reading row 3 is not supported");
}

#[test]
fn given_a_failed_read_after_the_last_n_then_the_start_fails_with_it() {
    let events = five();
    let selection = Selection::new(Vec::new(), &historical(latest(1)), NOW, no_events())
        .expect("a known start");
    let unselected = received(1, "delivery-3");
    let failing = newest_first(&events)
        .take(1)
        .chain([Ok(&unselected), Err(NotSupported::new("reading row 3"))]);
    let selection_of_three = Selection::new(
        vec![delivery("delivery-1")],
        &historical(latest(1)),
        NOW,
        no_events(),
    )
    .expect("a known start");

    let refused = ResolvedStart::new(&selection_of_three, None, NOW, failing).expect_err("failure");
    let first_failing = newest_first(&events)
        .take(1)
        .chain([Err(NotSupported::new("reading row 2"))]);
    let refused_first =
        ResolvedStart::new(&selection, None, NOW, first_failing).expect_err("failure");

    assert_eq!(refused.to_string(), "reading row 3 is not supported");
    assert_eq!(refused_first.to_string(), "reading row 2 is not supported");
}

#[test]
fn given_owned_events_then_it_gives_back_the_events_it_was_handed() {
    let events = five();
    let options = historical(latest(1));
    let selection = Selection::new(Vec::new(), &options, NOW, no_events()).expect("a known start");
    let owned = events.iter().rev().cloned().map(Ok::<Event, NotSupported>);

    let start = ResolvedStart::new(&selection, None, NOW, owned).expect("no failure");

    let latest = start.into_latest().expect("historical");
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].metadata.seq, Seq::try_from(5).expect("five"));
}
