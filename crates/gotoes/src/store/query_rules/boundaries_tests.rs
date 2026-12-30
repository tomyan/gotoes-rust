//! Tests of a read from the latest event of a schema type: one boundary
//! for the whole filter list (founder decision 103), and from it the
//! events the filters accept, the boundary event only if they accept it
//! (founder decision 106). Go: `resolveLatestSchemaBoundary` and
//! `eventMatchesQuery` (`memorystore/latest_schema.go`) at `8fb72a1`,
//! which made the same change; at `d9c89c7` Go has one boundary for each
//! filter (`GO-FINDINGS.md` 32 and 34). The memory store's
//! `query/latest_schema_tests.rs` and the kit's latest schema type suite
//! test the same rule through the stores.

use std::cell::Cell;

use time::Duration;

use super::Selection;
use super::fixture_tests::{
    AcceptsEvent, NOW, counted, delivery, expiring, newest_first, quote, received, seqs,
};
use crate::fixture_tests::seq;
use crate::{Event, Filter, QueryOptions, Start};

const REVISED: &str = "quote_revised_v1";

fn from_latest_revision() -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestOfSchemaType(REVISED.to_owned()))
}

/// The sequences of `events` that the selection of `filters` with
/// `options`, resolved over `events`, accepts.
fn selected(events: &[Event], filters: Vec<Filter>, options: &QueryOptions) -> Vec<i64> {
    let selection =
        Selection::new(filters, options, NOW, newest_first(events)).expect("a known start");
    seqs(
        events
            .iter()
            .filter(|event| selection.accepts_event(event, NOW)),
    )
}

#[test]
fn given_a_filter_with_a_revision_then_the_read_starts_at_its_last_revision() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-1", REVISED),
        received(3, "delivery-1"),
        quote(4, "delivery-1", REVISED),
        received(5, "delivery-1"),
        received(6, "delivery-2"),
    ];

    let selected = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision(),
    );

    assert_eq!(selected, [4, 5]);
}

// Founder decision 106: the revision is the boundary though the filter's
// schema types leave it out, and is not selected.
#[test]
fn given_a_filter_of_other_schema_types_then_the_revision_is_the_boundary_and_is_not_selected() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-1", REVISED),
        received(3, "delivery-1"),
        quote(4, "delivery-1", "quote_withdrawn_v1"),
    ];
    let filter = delivery("delivery-1").with_schema_types(["quote_received_v1"]);

    let selected = selected(&events, vec![filter], &from_latest_revision());

    assert_eq!(selected, [3]);
}

#[test]
fn given_a_filter_with_no_revision_then_the_filter_alone_decides() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-2", REVISED),
        received(3, "delivery-1"),
    ];

    let selected = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision(),
    );

    assert_eq!(selected, [1, 3]);
}

#[test]
fn given_no_filters_then_the_read_starts_at_the_last_revision_of_any_aggregate() {
    let events = [
        quote(1, "delivery-1", REVISED),
        received(2, "delivery-1"),
        quote(3, "delivery-2", REVISED),
        received(4, "delivery-1"),
    ];

    let selected = selected(&events, Vec::new(), &from_latest_revision());

    assert_eq!(selected, [3, 4]);
}

// Founder decision 103: one boundary, the later of the two filters'
// revisions; the first filter's events below it are not selected.
#[test]
fn given_two_filters_then_the_read_starts_at_the_latest_revision_either_accepts() {
    let events = [
        quote(1, "delivery-1", REVISED),
        received(2, "delivery-1"),
        received(3, "delivery-2"),
        quote(4, "delivery-2", REVISED),
        received(5, "delivery-2"),
        received(6, "delivery-1"),
    ];
    let filters = vec![delivery("delivery-1"), delivery("delivery-2")];

    let selected = selected(&events, filters, &from_latest_revision());

    assert_eq!(selected, [4, 5, 6]);
}

#[test]
fn given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-1", REVISED),
        received(3, "delivery-1"),
        expiring(quote(4, "delivery-1", REVISED), NOW),
        received(5, "delivery-1"),
    ];

    let selected = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision(),
    );

    assert_eq!(selected, [2, 3, 5]);
}

#[test]
fn given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-1", REVISED),
        received(3, "delivery-1"),
        quote(4, "delivery-1", REVISED),
        received(5, "delivery-1"),
    ];

    let at_three = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision().with_to_seq(seq(3)),
    );
    let at_four = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision().with_to_seq(seq(4)),
    );

    assert_eq!(at_three, [2, 3]);
    assert_eq!(at_four, [4]);
}

#[test]
fn given_the_boundaries_fixed_then_a_later_revision_does_not_move_them() {
    let events = [quote(1, "delivery-1", REVISED), received(2, "delivery-1")];
    let selection = Selection::new(
        Vec::new(),
        &from_latest_revision(),
        NOW,
        newest_first(&events),
    )
    .expect("a known start");

    assert!(selection.accepts_event(&quote(3, "delivery-1", REVISED), NOW));
    assert!(selection.accepts_event(&received(4, "delivery-1"), NOW));
}

#[test]
fn given_a_boundary_expiring_later_then_it_stops_being_selected_and_the_boundary_stays() {
    let events = [
        received(1, "delivery-1"),
        expiring(quote(2, "delivery-1", REVISED), NOW + Duration::hours(1)),
        received(3, "delivery-1"),
    ];
    let selection = Selection::new(
        Vec::new(),
        &from_latest_revision(),
        NOW,
        newest_first(&events),
    )
    .expect("a known start");
    let later = NOW + Duration::hours(1);

    assert_eq!(
        seqs(events.iter().filter(|e| selection.accepts_event(e, later))),
        [3]
    );
}

#[test]
fn given_a_boundary_then_no_older_event_is_read() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-2", REVISED),
        received(3, "delivery-1"),
        quote(4, "delivery-1", REVISED),
        received(5, "delivery-2"),
    ];
    let filters = vec![delivery("delivery-1"), delivery("delivery-2")];
    let read = Cell::new(0);

    Selection::new(
        filters,
        &from_latest_revision(),
        NOW,
        counted(&events, &read),
    )
    .expect("a known start");

    assert_eq!(read.get(), 2);
}

#[test]
fn given_no_revision_any_filter_accepts_then_every_event_is_read() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-3", REVISED),
        received(3, "delivery-1"),
    ];
    let filters = vec![delivery("delivery-1"), delivery("delivery-2")];
    let read = Cell::new(0);

    Selection::new(
        filters,
        &from_latest_revision(),
        NOW,
        counted(&events, &read),
    )
    .expect("a known start");

    assert_eq!(read.get(), 3);
}

#[test]
fn given_a_failed_read_then_the_selection_fails_with_it() {
    let events = [received(1, "delivery-1"), received(2, "delivery-1")];
    let failing = newest_first(&events)
        .take(1)
        .chain([Err(crate::NotSupported::new("reading row 1"))]);

    let refused =
        Selection::new(Vec::new(), &from_latest_revision(), NOW, failing).expect_err("a failure");

    assert_eq!(refused.to_string(), "reading row 1 is not supported");
}

#[test]
fn given_two_filters_accepting_the_same_revision_then_it_is_the_boundary_of_both() {
    let events = [
        quote(1, "delivery-1", REVISED),
        received(2, "delivery-1"),
        quote(3, "delivery-1", REVISED),
        received(4, "delivery-1"),
    ];
    let filters = vec![delivery("delivery-1"), Filter::default()];

    assert_eq!(selected(&events, filters, &from_latest_revision()), [3, 4]);
}

// Founder decision 103: a later revision that no filter accepts is not the
// boundary (Go `8fb72a1`, "a newer boundary-type event outside every
// filter").
#[test]
fn given_a_later_revision_outside_every_filter_then_the_boundary_is_the_latest_one_inside() {
    let events = [
        quote(1, "delivery-1", REVISED),
        received(2, "delivery-1"),
        quote(3, "delivery-2", REVISED),
        received(4, "delivery-1"),
    ];

    let selected = selected(
        &events,
        vec![delivery("delivery-1")],
        &from_latest_revision(),
    );

    assert_eq!(selected, [1, 2, 4]);
}

// Founder decisions 103 and 106: the boundary is a revision of
// delivery 1, which only the first filter accepts with its schema types
// left out; the first filter's schema types refuse it, and the second
// filter, which holds revisions, is of delivery 2, so it is not selected.
#[test]
fn given_a_boundary_that_no_filter_accepts_with_its_schema_types_then_it_is_not_selected() {
    let events = [
        quote(1, "delivery-2", REVISED),
        received(2, "delivery-1"),
        quote(3, "delivery-1", REVISED),
        received(4, "delivery-1"),
        quote(5, "delivery-2", REVISED),
    ];
    let received_of_one = delivery("delivery-1").with_schema_types(["quote_received_v1"]);
    let revisions_of_two = delivery("delivery-2").with_schema_types([REVISED]);

    let selected = selected(
        &events,
        vec![received_of_one, revisions_of_two],
        &from_latest_revision().with_to_seq(seq(4)),
    );

    assert_eq!(selected, [4]);
}

// Founder decision 103: with overlapping filters the read stops at the
// first revision either accepts (`TIDY.md` "2026-12-26, slice SR1"
// item 4, `reviews/SR1/adversary.md` n13).
#[test]
fn given_overlapping_filters_then_the_read_stops_at_the_newest_revision() {
    let events = [
        received(1, "delivery-1"),
        quote(2, "delivery-1", REVISED),
        received(3, "delivery-1"),
        quote(4, "delivery-1", REVISED),
    ];
    let filters = vec![delivery("delivery-1"), Filter::default()];
    let read = Cell::new(0);

    Selection::new(
        filters,
        &from_latest_revision(),
        NOW,
        counted(&events, &read),
    )
    .expect("a known start");

    assert_eq!(read.get(), 1);
}
