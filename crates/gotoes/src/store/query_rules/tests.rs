//! Tests of `Selection`: the rule each start adds to the filters, the
//! read's `to_seq` and expiry, and the snapshot's selection. Ported from
//! the memory store's unit tests of the same rules, which the memory
//! store's tests and the contract suites still test through the store.

use std::cell::Cell;
use std::num::NonZeroU32;

use time::Duration;

use super::Selection;
use super::fixture_tests::{
    AcceptsEvent, NOW, counted, created, delivery, expiring, newest_first, no_events, received,
};
use crate::fixture_tests::seq;
use crate::{Filter, QueryOptions, Start};

/// The selection of `filters` with `options` over no stored events.
fn selection(filters: Vec<Filter>, options: &QueryOptions) -> Selection {
    Selection::new(filters, options, NOW, no_events()).expect("a known start")
}

fn from(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

#[test]
fn given_a_start_from_the_beginning_then_the_filters_alone_decide() {
    let selection = selection(vec![delivery("delivery-1")], &from(Start::Beginning));

    assert!(selection.accepts_event(&received(1, "delivery-1"), NOW));
    assert!(!selection.accepts_event(&received(2, "delivery-2"), NOW));
}

#[test]
fn given_no_filters_then_every_visible_event_is_selected() {
    let selection = selection(Vec::new(), &from(Start::Beginning));

    assert!(selection.accepts_event(&received(1, "delivery-1"), NOW));
    assert!(selection.accepts_event(&received(2, "delivery-2"), NOW));
}

#[test]
fn given_a_latest_n_or_a_now_start_then_the_filters_alone_decide() {
    for start in [Start::LatestN(NonZeroU32::MIN), Start::Now] {
        let selection = selection(vec![delivery("delivery-1")], &from(start.clone()));

        assert!(
            selection.accepts_event(&received(1, "delivery-1"), NOW),
            "{start:?}"
        );
        assert!(
            !selection.accepts_event(&received(2, "delivery-2"), NOW),
            "{start:?}"
        );
    }
}

#[test]
fn given_a_to_seq_then_an_event_at_it_is_selected_and_one_above_it_is_not() {
    let options = from(Start::Beginning).with_to_seq(seq(2));
    let selection = selection(Vec::new(), &options);

    assert!(selection.accepts_event(&received(2, "delivery-1"), NOW));
    assert!(!selection.accepts_event(&received(3, "delivery-1"), NOW));
}

#[test]
fn given_an_after_seq_start_then_only_later_events_the_filters_accept_are_selected() {
    let selection = selection(vec![delivery("delivery-1")], &from(Start::AfterSeq(seq(2))));

    assert!(!selection.accepts_event(&received(2, "delivery-1"), NOW));
    assert!(selection.accepts_event(&received(3, "delivery-1"), NOW));
    assert!(!selection.accepts_event(&received(4, "delivery-2"), NOW));
}

#[test]
fn given_a_time_start_then_events_created_at_or_after_it_that_the_filters_accept_are_selected() {
    let selection = selection(vec![delivery("delivery-1")], &from(Start::Time(created(2))));

    assert!(!selection.accepts_event(&received(1, "delivery-1"), NOW));
    assert!(selection.accepts_event(&received(2, "delivery-1"), NOW));
    assert!(selection.accepts_event(&received(3, "delivery-1"), NOW));
    assert!(!selection.accepts_event(&received(4, "delivery-2"), NOW));
}

#[test]
fn given_an_interval_start_not_resolved_to_a_time_then_the_selection_is_refused() {
    let options = from(Start::Interval(std::time::Duration::from_mins(1)));

    let refused = Selection::new(Vec::new(), &options, NOW, no_events())
        .expect_err("an interval is resolved by the store first");

    assert_eq!(refused.to_string(), "this start is not supported");
}

#[test]
fn given_an_interval_resolved_to_a_time_then_it_selects_as_that_time_does() {
    let options =
        from(Start::Interval(std::time::Duration::from_secs(1))).resolve_time_start(created(3));
    let selection = selection(Vec::new(), &options);

    assert!(!selection.accepts_event(&received(1, "delivery-1"), NOW));
    assert!(selection.accepts_event(&received(2, "delivery-1"), NOW));
}

#[test]
fn given_an_event_expired_at_the_read_then_no_start_selects_it() {
    let event = expiring(received(1, "delivery-1"), NOW);
    for start in [
        Start::Beginning,
        Start::LatestN(NonZeroU32::MIN),
        Start::Time(created(1)),
        Start::LatestOfSchemaType("quote_received_v1".to_owned()),
    ] {
        let events = [event.clone()];
        let options = from(start.clone());
        let selection =
            Selection::new(Vec::new(), &options, NOW, newest_first(&events)).expect("known");

        assert!(!selection.accepts_event(&event, NOW), "{start:?}");
        assert!(
            selection.accepts_event(&event, NOW - Duration::nanoseconds(1)),
            "{start:?}"
        );
    }
}

#[test]
fn given_a_live_read_then_an_event_that_expires_later_stops_being_selected_then() {
    let event = expiring(received(1, "delivery-1"), NOW + Duration::hours(1));
    let selection = selection(Vec::new(), &from(Start::Beginning));

    assert!(selection.accepts_event(&event, NOW));
    assert!(!selection.accepts_event(&event, NOW + Duration::hours(1)));
}

#[test]
fn given_a_start_that_needs_no_boundaries_then_the_events_are_not_read() {
    let events = [received(1, "delivery-1"), received(2, "delivery-1")];
    for start in [
        Start::Beginning,
        Start::AfterSeq(seq(1)),
        Start::Time(created(1)),
        Start::LatestN(NonZeroU32::MIN),
        Start::Now,
    ] {
        let read = Cell::new(0);

        Selection::new(
            Vec::new(),
            &from(start.clone()),
            NOW,
            counted(&events, &read),
        )
        .expect("a known start");

        assert_eq!(read.get(), 0, "{start:?}");
    }
}

#[test]
fn given_a_snapshot_selection_then_the_filters_decide_with_no_to_seq_and_expired_events_hidden() {
    let selection = Selection::from(vec![delivery("delivery-1")]);

    assert!(selection.accepts_event(&received(1_000_000, "delivery-1"), NOW));
    assert!(!selection.accepts_event(&received(1, "delivery-2"), NOW));
    assert!(!selection.accepts_event(&expiring(received(2, "delivery-1"), NOW), NOW));
}

/// Go: the expiry check of `eventMatchesRange`; the memory store's
/// `given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it`.
#[test]
fn given_an_expiry_then_an_event_is_expired_from_that_instant_and_not_before_it() {
    let mut event = expiring(received(1, "delivery-1"), NOW);

    assert!(event.metadata.is_expired(NOW));
    assert!(event.metadata.is_expired(NOW + Duration::nanoseconds(1)));
    assert!(!event.metadata.is_expired(NOW - Duration::nanoseconds(1)));
    event.metadata.erasure = Some(crate::ErasureConfig::default());
    assert!(!event.metadata.is_expired(NOW));
    event.metadata.erasure = None;
    assert!(!event.metadata.is_expired(NOW));
}
