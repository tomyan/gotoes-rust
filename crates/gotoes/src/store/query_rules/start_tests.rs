//! Tests of `ResolvedStart`: where each start reads from, the start it
//! reports, and a `LatestN` query's window and events. Go:
//! `liveStartCursor` and `cursorBeforeLatestN` (`memorystore/store.go`);
//! the memory store's `live/start_tests.rs`, `live/reported_start_tests.rs`
//! and `query/start_tests.rs`, and the kit's start position and all-stores
//! suites, test the same rules through the stores.

use std::cell::Cell;
use std::num::NonZeroU32;

use super::fixture_tests::{NOW, counted, created, delivery, newest_first, no_events, received};
use super::{ResolvedStart, Selection};
use crate::fixture_tests::seq;
use crate::{
    Delivery, Event, Filter, NotSupported, Owners, QueryOptions, Seq, Start, StartWindow, WindowEnd,
};

pub(super) fn latest(n: u32) -> Start {
    Start::LatestN(NonZeroU32::new(n).expect("a test's n is 1 or more"))
}

pub(super) fn historical(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

pub(super) fn live(start: Start) -> QueryOptions {
    historical(start).with_delivery(Delivery::Live)
}

/// The start of a query of delivery 1's events with `options` over
/// `events`, when the highest sequence assigned is the last event's.
pub(super) fn resolved<'a>(
    events: &'a [Event],
    options: &QueryOptions,
) -> ResolvedStart<&'a Event> {
    let selection = Selection::new(vec![delivery("delivery-1")], options, NOW, no_events())
        .expect("a known start");
    let highest = events.last().map(|event| event.metadata.seq);
    ResolvedStart::new(&selection, highest, NOW, newest_first(events)).expect("no failure")
}

pub(super) fn window(first: i64, last: i64, count: u32) -> StartWindow {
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
pub(super) fn five() -> Vec<Event> {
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

#[test]
fn given_a_start_with_no_cursor_then_it_reads_from_the_first_event_and_reports_none() {
    let events = five();
    for start in [Start::Beginning, Start::Time(created(2))] {
        let selection = Selection::new(Vec::new(), &live(start.clone()), NOW, no_events())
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

/// Founder decision 92: one filter whose schema types hold the type.
#[test]
fn given_a_latest_schema_type_start_with_one_filter_then_it_reports_one_below_the_boundary() {
    let events = five();
    let options = live(Start::LatestOfSchemaType("quote_received_v1".to_owned()));
    let selection = Selection::new(
        vec![delivery("delivery-2")],
        &options,
        NOW,
        newest_first(&events),
    )
    .expect("a known start");
    let read = Cell::new(0);

    let resolved = ResolvedStart::new(&selection, Some(seq(5)), NOW, counted(&events, &read))
        .expect("no failure");

    assert_eq!(resolved.position(), None);
    assert_eq!(resolved.start_after(), Some(seq(3)));
    assert_eq!(resolved.window(), None);
    assert_eq!(read.get(), 0);
    assert!(resolved.into_latest().is_none());
}

/// Founder decisions 92, 103 and 106: one below the one boundary for every
/// filter list: no filters, a filter that leaves the type out, two
/// filters (the later of their latest events of the type), and one filter
/// that holds the type; none when no filter accepts an event of the type,
/// or the boundary is the first sequence.
#[test]
fn given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_for_every_filter_list() {
    let events = five();
    let received_type = "quote_received_v1";
    let options = live(Start::LatestOfSchemaType(received_type.to_owned()));
    let other_type = delivery("delivery-2").with_schema_types(["quote_revised_v1"]);
    let both = vec![delivery("delivery-1"), delivery("delivery-2")];
    let holding = delivery("delivery-2").with_schema_types([received_type]);
    let first = vec![Filter::default().with_owners(Owners::Only(vec!["carrier:other".into()]))];
    for (filters, reported) in [
        (Vec::new(), Some(seq(4))),
        (vec![other_type], Some(seq(3))),
        (both, Some(seq(4))),
        (vec![holding], Some(seq(3))),
        (first, None),
    ] {
        let selection = Selection::new(filters.clone(), &options, NOW, newest_first(&events))
            .expect("a known start");

        let resolved =
            ResolvedStart::new(&selection, Some(seq(5)), NOW, no_events()).expect("no failure");

        assert_eq!(resolved.start_after(), reported, "{filters:?}");
        assert_eq!(resolved.position(), None, "{filters:?}");
    }
    let to_two = options.with_to_seq(seq(2));
    let at_first = Selection::new(
        vec![delivery("delivery-2")],
        &to_two,
        NOW,
        newest_first(&events),
    )
    .expect("a known start");
    let resolved =
        ResolvedStart::new(&at_first, Some(seq(5)), NOW, no_events()).expect("no failure");
    assert_eq!(resolved.start_after(), None, "a boundary at sequence 1");
}
