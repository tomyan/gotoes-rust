//! Start positions and the upper bound of a historical read. Go: the
//! historical cases of `RunStartPositionContract`
//! (`internal/testutil/start_position_contract.go`), which
//! `memorystore/start_position_test.go` runs, and the memory store's
//! `LatestN` cut (`memorystore/store.go`).

use std::num::NonZeroU32;
use std::time::Duration as StdDuration;

use gotoes::{Clock, EventParams, Filter, Owners, QueryOptions, Seq, Start};
use time::UtcOffset;

use crate::MemoryStore;
use crate::fixture_tests::Blocking;
use crate::fixture_tests::{QuoteReceived, ids, quote_received, seq};
use gotoes_testkit::ManualClock;

/// The window of the interval tests: Go's `intervalCaseWindow`. The store
/// reads a clock the test moves, so nothing passes but what the test moves
/// it by (`TIDY.md`, "2026-12-05, slice M1", item 10).
const INTERVAL_WINDOW: StdDuration = StdDuration::from_millis(100);

/// How far the interval tests move the clock, which puts an event appended
/// before outside the window: Go's `intervalCaseSleep`.
const INTERVAL_WAIT: StdDuration = StdDuration::from_millis(150);

/// How far the time-start tests move the clock between two appends, as
/// Go's contract sleeps 2 ms.
const BETWEEN_APPENDS: StdDuration = StdDuration::from_millis(2);

/// Go's `appendContractEvent`.
fn append<C: Clock + 'static>(store: &MemoryStore<C>, id: &str, owner: &str) -> Seq {
    store
        .add_event_now(
            EventParams::new("contract", "a", quote_received("acme", "1"))
                .with_id(id)
                .with_owner(owner)
                .with_namespace("domain"),
        )
        .expect("appended")
}

fn read<C: Clock + 'static>(
    store: &MemoryStore<C>,
    filters: &[Filter],
    options: &QueryOptions,
) -> Vec<String> {
    ids(&store.read_events(filters, options).expect("read"))
}

fn from(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

fn latest(n: u32) -> Start {
    Start::LatestN(NonZeroU32::new(n).expect("not zero"))
}

// Go: RunStartPositionContract, "Given authorised events when queried without a selector then the
// scope is returned from the beginning"
#[test]
fn given_no_start_when_read_then_the_scope_is_returned_from_the_beginning() {
    let store = MemoryStore::new();
    append(&store, "a-first", "scope-a");
    append(&store, "b-first", "scope-b");
    append(&store, "a-second", "scope-a");
    let scope_a = Filter::default().with_owners(Owners::Only(vec!["scope-a".to_owned()]));

    assert_eq!(
        read(&store, &[scope_a], &QueryOptions::default()),
        ["a-first", "a-second"]
    );
}

// Go: RunStartPositionContract, "Given a sequence boundary when queried since that sequence then
// only later events are returned"
#[test]
fn given_a_start_after_a_sequence_when_read_then_only_later_events_are_returned() {
    let store = MemoryStore::new();
    let boundary = append(&store, "first", "scope-a");
    append(&store, "second", "scope-a");
    append(&store, "third", "scope-a");

    assert_eq!(
        read(&store, &[], &from(Start::AfterSeq(boundary))),
        ["second", "third"]
    );
}

#[test]
fn given_a_start_after_the_highest_sequence_when_read_then_nothing_is_returned() {
    let store = MemoryStore::new();
    let last = append(&store, "first", "scope-a");

    assert!(read(&store, &[], &from(Start::AfterSeq(last))).is_empty());
}

// Go: RunStartPositionContract, "Given visible events when a historical query starts from now then
// it returns an empty result"
#[test]
fn given_a_start_from_now_when_read_historically_then_nothing_is_returned() {
    let store = MemoryStore::new();
    append(&store, "before", "scope-a");

    assert!(read(&store, &[], &from(Start::Now)).is_empty());
}

// Go: RunStartPositionContract, "Given lower and upper sequence bounds when queried then the
// inclusive upper bound is honoured"
#[test]
fn given_lower_and_upper_sequence_bounds_when_read_then_the_upper_bound_is_inclusive() {
    let store = MemoryStore::new();
    let lower = append(&store, "first", "scope-a");
    append(&store, "second", "scope-a");
    let upper = append(&store, "third", "scope-a");
    append(&store, "fourth", "scope-a");

    let bounded = from(Start::AfterSeq(lower)).with_to_seq(upper);

    assert_eq!(read(&store, &[], &bounded), ["second", "third"]);
}

#[test]
fn given_only_an_upper_bound_when_read_then_events_up_to_it_are_returned() {
    let store = MemoryStore::new();
    append(&store, "first", "scope-a");
    let upper = append(&store, "second", "scope-a");
    append(&store, "third", "scope-a");

    let bounded = QueryOptions::default().with_to_seq(upper);

    assert_eq!(read(&store, &[], &bounded), ["first", "second"]);
}

// Go: RunStartPositionContract (runTimeStartContract), "Given events around a time boundary when
// queried FromTime then the boundary is inclusive and earlier events are excluded"
#[test]
fn given_a_start_at_an_events_creation_time_in_another_zone_when_read_then_it_and_later_events_are_returned()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append(&store, "earlier", "scope-a");
    clock.advance(BETWEEN_APPENDS);
    let boundary = append(&store, "boundary", "scope-a");
    let created = store
        .event_by_seq_now(boundary)
        .expect("stored")
        .metadata
        .created;
    append(&store, "later", "scope-a");
    let in_tokyo = created.to_offset(UtcOffset::from_hms(9, 0, 0).expect("an offset"));

    assert_eq!(
        read(&store, &[], &from(Start::Time(in_tokyo))),
        ["boundary", "later"]
    );
}

// Go: RunStartPositionContract (runTimeStartContract), "Given events outside and inside an interval
// when queried FromInterval then only the current window is returned". Go's window is 100 ms and
// its wait 150 ms (intervalCaseWindow, intervalCaseSleep), on a clock the test moves.
#[test]
fn given_events_outside_and_inside_an_interval_when_read_then_only_the_window_is_returned() {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append(&store, "outside", "scope-a");
    clock.advance(INTERVAL_WAIT);
    append(&store, "inside", "scope-a");

    let window = from(Start::Interval(INTERVAL_WINDOW));

    assert_eq!(read(&store, &[], &window), ["inside"]);
}

// The memory store's `LatestN` cut (memorystore/store.go, QueryEvents): the last n events the read
// selects. Go's contract tests it on a live stream only.
#[test]
fn given_more_events_than_the_latest_window_when_read_then_the_last_n_selected_are_returned() {
    let store = MemoryStore::new();
    append(&store, "first", "scope-a");
    append(&store, "other", "scope-b");
    append(&store, "second", "scope-a");
    append(&store, "third", "scope-a");
    let scope_a = Filter::default().with_owners(Owners::Only(vec!["scope-a".to_owned()]));

    assert_eq!(
        read(&store, &[scope_a], &from(latest(2))),
        ["second", "third"]
    );
}

#[test]
fn given_fewer_events_than_the_latest_window_when_read_then_all_are_returned() {
    let store = MemoryStore::new();
    append(&store, "first", "scope-a");
    append(&store, "second", "scope-a");

    assert_eq!(read(&store, &[], &from(latest(2))), ["first", "second"]);
    assert_eq!(read(&store, &[], &from(latest(3))), ["first", "second"]);
    assert_eq!(read(&store, &[], &from(latest(1))), ["second"]);
}

#[test]
fn given_a_latest_window_and_an_upper_bound_when_read_then_the_window_ends_at_the_bound() {
    let store = MemoryStore::new();
    append(&store, "first", "scope-a");
    append(&store, "second", "scope-a");
    let upper = append(&store, "third", "scope-a");
    append(&store, "fourth", "scope-a");

    let bounded = from(latest(2)).with_to_seq(upper);

    assert_eq!(read(&store, &[], &bounded), ["second", "third"]);
}

#[test]
fn given_a_latest_window_above_a_hundred_when_read_then_it_is_not_capped() {
    let store = MemoryStore::new();
    let batch: Vec<EventParams<QuoteReceived>> = (0..150)
        .map(|index| {
            EventParams::new("contract", "a", quote_received("acme", "1"))
                .with_id(index.to_string())
        })
        .collect();
    store.add_batch_now(batch).expect("appended");

    let events = store.read_events(&[], &from(latest(120))).expect("read");

    assert_eq!(events.len(), 120);
    assert_eq!(events[0].metadata.seq, seq(31));
}

fn scope(owner: &str) -> Filter {
    Filter::default().with_owners(Owners::Only(vec![owner.to_owned()]))
}

#[test]
fn given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned()
 {
    let store = MemoryStore::new();
    let boundary = append(&store, "a-first", "scope-a");
    append(&store, "b-later", "scope-b");
    append(&store, "a-later", "scope-a");

    assert_eq!(
        read(
            &store,
            &[scope("scope-a")],
            &from(Start::AfterSeq(boundary))
        ),
        ["a-later"]
    );
}

#[test]
fn given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append(&store, "a-earlier", "scope-a");
    clock.advance(BETWEEN_APPENDS);
    let boundary = append(&store, "a-boundary", "scope-a");
    let created = store
        .event_by_seq_now(boundary)
        .expect("stored")
        .metadata
        .created;
    append(&store, "b-later", "scope-b");
    append(&store, "a-later", "scope-a");

    assert_eq!(
        read(&store, &[scope("scope-a")], &from(Start::Time(created))),
        ["a-boundary", "a-later"]
    );
}

#[test]
fn given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append(&store, "a-outside", "scope-a");
    clock.advance(INTERVAL_WAIT);
    append(&store, "b-inside", "scope-b");
    append(&store, "a-inside", "scope-a");

    let window = from(Start::Interval(INTERVAL_WINDOW));

    assert_eq!(read(&store, &[scope("scope-a")], &window), ["a-inside"]);
}

#[test]
fn given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts()
 {
    let store = MemoryStore::new();
    append(&store, "a-first", "scope-a");
    append(&store, "a-second", "scope-a");
    append(&store, "b-newest", "scope-b");

    assert_eq!(
        read(&store, &[scope("scope-a")], &from(latest(2))),
        ["a-first", "a-second"]
    );
}
