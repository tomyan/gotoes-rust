//! Where a live stream starts, and how it goes on from there. Go: the live
//! cases of `RunStartPositionContract`
//! (`internal/testutil/start_position_contract.go`) and
//! `RunFromLatestSchemaTypeContract`
//! (`internal/testutil/from_latest_schema_type_contract.go`), which
//! `memorystore/start_position_test.go` and
//! `memorystore/from_latest_schema_type_test.go` run.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Clock, ErasureConfig, EventParams, EventStore, Filter, Owners, Payload, Seq, Start};
use time::{OffsetDateTime, UtcOffset};

use crate::MemoryStore;
use crate::fixture_tests::{
    Now, QuoteReceived, QuoteRevised, live_from, next, next_ids, quote_received, ready, started,
};
use gotoes_testkit::ManualClock;

/// Go's `appendContractEvent`, with a payload of type `P`.
fn append_as<C: Clock + 'static, P: Payload + Send + 'static>(
    store: &MemoryStore<C>,
    id: &str,
    owner: &str,
    payload: P,
) -> Seq {
    store
        .add_event(
            EventParams::new("contract", "a", payload)
                .with_id(id)
                .with_owner(owner)
                .with_namespace("domain"),
        )
        .now()
        .expect("appended")
}

/// Go's `appendContractEvent` of a tail event.
fn append<C: Clock + 'static>(store: &MemoryStore<C>, id: &str) -> Seq {
    append_as(store, id, "scope-a", quote_received("acme", "1"))
}

// Go: RunStartPositionContract, "Given visible events when a live query starts from now then the
// later event is delivered once"
#[tokio::test]
async fn given_an_event_before_when_a_live_read_starts_from_now_then_only_the_later_event_comes_once()
 {
    let store = started();
    append(&store, "before");
    let mut stream = live_from(&store, Vec::new(), Start::Now);
    append(&store, "after");

    assert_eq!(next_ids(&mut stream, 1).await, ["after"]);
    assert!(ready(&mut stream).is_pending(), "delivered twice");
}

// Go: RunStartPositionContract, "Given concurrent appends around query setup when live queries
// start from now then before events are excluded or delivered once as the store allows and later
// events are not missed", with FromNowAfterNewest, as the memory store's test passes
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_appends_racing_the_making_of_a_live_read_from_now_then_none_before_it_and_every_later_one_come()
 {
    let store = started();
    for iteration in 0..20 {
        let before = format!("before-{iteration}");
        let racing = format!("racing-{iteration}");
        let after = format!("after-{iteration}");
        append(&store, &before);
        let writer = store.clone();
        let racing_id = racing.clone();
        let writing = tokio::spawn(async move { append(&writer, &racing_id) });

        let mut stream = live_from(&store, Vec::new(), Start::Now);
        writing.await.expect("the racing append finished");
        append(&store, &after);

        let mut seen = Vec::new();
        while seen.last() != Some(&after) {
            seen.push(next(&mut stream).await.expect("an event").event.metadata.id);
        }
        assert!(!seen.contains(&before), "{seen:?}");
        assert!(
            seen == [after.clone()] || seen == [racing, after],
            "{seen:?}"
        );
    }
}

// Go: RunStartPositionContract, "Given more events than the latest window when queried with LatestN
// then the existing initial window is retained"
#[tokio::test]
async fn given_more_events_than_the_latest_window_when_read_live_then_the_window_is_delivered() {
    let store = started();
    append(&store, "first");
    append(&store, "second");
    append(&store, "third");
    let two = NonZeroU32::new(2).expect("not zero");

    let mut stream = live_from(&store, Vec::new(), Start::LatestN(two));

    assert_eq!(next_ids(&mut stream, 2).await, ["second", "third"]);
}

// Go: RunStartPositionContract, "Given a live LatestN stream when events are appended before its
// first Next then it delivers the latest N at its open and then every one of them"
#[tokio::test]
async fn given_a_live_latest_one_when_events_are_appended_before_its_first_read_then_it_delivers_the_latest_and_then_each()
 {
    let store = started();
    append(&store, "first");
    append(&store, "second");
    let mut stream = live_from(&store, Vec::new(), Start::LatestN(NonZeroU32::MIN));
    append(&store, "after-1");
    append(&store, "after-2");

    assert_eq!(
        next_ids(&mut stream, 3).await,
        ["second", "after-1", "after-2"]
    );
}

// Go: RunStartPositionContract, "Given a live FromLatestSchemaType stream when events of the type
// are appended before its first Next then it delivers from the latest one at its open and then
// every one of them"
#[tokio::test]
async fn given_a_live_read_from_the_latest_schema_type_when_events_of_it_are_appended_before_its_first_read_then_it_delivers_from_the_latest_and_then_each()
 {
    let store = started();
    append(&store, "first");
    append(&store, "second");
    let start = Start::LatestOfSchemaType(QuoteReceived::SCHEMA_TYPE.to_owned());
    let mut stream = live_from(&store, Vec::new(), start);
    append(&store, "after-1");
    append(&store, "after-2");

    assert_eq!(
        next_ids(&mut stream, 3).await,
        ["second", "after-1", "after-2"]
    );
}

// Go: RunStartPositionContract, "Given a time boundary when a live query catches up then it hands
// off from matching history to later events", the boundary written seven hours west of UTC
#[tokio::test]
async fn given_a_live_read_from_an_events_creation_time_then_it_delivers_it_and_then_a_later_append()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    append(&store, "earlier");
    clock.advance(Duration::from_millis(2));
    let boundary = append(&store, "boundary");
    let created = store
        .event_by_seq(boundary)
        .now()
        .expect("stored")
        .metadata
        .created;
    let west = created.to_offset(UtcOffset::from_hms(-7, 0, 0).expect("an offset"));
    let mut stream = live_from(&store, Vec::new(), Start::Time(west));

    assert_eq!(next_ids(&mut stream, 1).await, ["boundary"]);
    append(&store, "live");
    assert_eq!(next_ids(&mut stream, 1).await, ["live"]);
}

// Go: RunStartPositionContract, "Given an event in the interval when reading a live stream later
// then the query-start cut-off does not slide": window 100 ms, wait 150 ms (intervalCaseWindow,
// intervalCaseSleep), on a clock the test moves
#[tokio::test]
async fn given_an_event_in_the_interval_when_the_live_read_is_made_later_then_the_cut_off_does_not_slide()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    append(&store, "in-window-at-query-start");
    let mut stream = live_from(
        &store,
        Vec::new(),
        Start::Interval(Duration::from_millis(100)),
    );
    clock.advance(Duration::from_millis(150));

    assert_eq!(next_ids(&mut stream, 1).await, ["in-window-at-query-start"]);
    append(&store, "live-after-cut-off");
    assert_eq!(next_ids(&mut stream, 1).await, ["live-after-cut-off"]);
}

// Go: RunFromLatestSchemaTypeContract, "Given a live rewind query when an event is appended after
// boundary resolution then it is delivered exactly once"
#[tokio::test]
async fn given_a_live_rewind_when_an_event_is_appended_after_the_boundary_is_resolved_then_it_is_delivered_once()
 {
    let store = started();
    append_as(&store, "boundary", "scope-a", revised());
    let scope_a = Filter::default().with_owners(Owners::Only(vec!["scope-a".to_owned()]));
    let start = Start::LatestOfSchemaType(QuoteRevised::SCHEMA_TYPE.to_owned());
    let mut stream = live_from(&store, vec![scope_a], start);
    append(&store, "tail");

    assert_eq!(next_ids(&mut stream, 2).await, ["boundary", "tail"]);
    assert!(ready(&mut stream).is_pending(), "delivered twice");
}

fn revised() -> QuoteRevised {
    QuoteRevised {
        carrier: "acme".to_owned(),
        price: "1".to_owned(),
    }
}

// Not in Go's contract: a live read after a sequence the store has not reached waits for it.
#[tokio::test]
async fn given_a_live_read_after_a_sequence_not_yet_assigned_then_it_starts_once_that_sequence_is_passed()
 {
    let store = started();
    append(&store, "first");
    let mut stream = live_from(
        &store,
        Vec::new(),
        Start::AfterSeq(Seq::try_from(2).expect("a sequence")),
    );
    append(&store, "second");
    assert!(ready(&mut stream).is_pending(), "the second is not after 2");

    append(&store, "third");

    assert_eq!(next_ids(&mut stream, 1).await, ["third"]);
}

// Not in Go's contract: a live read stops at its upper bound and waits.
#[tokio::test]
async fn given_a_live_read_with_an_upper_bound_then_events_above_it_are_not_delivered() {
    let store = started();
    append(&store, "first");
    let options = gotoes::QueryOptions::default()
        .with_to_seq(Seq::try_from(2).expect("a sequence"))
        .with_delivery(gotoes::Delivery::Live);
    let mut stream = store.query_events(Vec::new(), options).now();
    append(&store, "second");
    append(&store, "third");

    assert_eq!(next_ids(&mut stream, 2).await, ["first", "second"]);
    assert!(
        ready(&mut stream).is_pending(),
        "the third is above the bound"
    );
}

// Go: cursorBeforeLatestN returns 0 when no more than n events match, so every matching event
// comes (memorystore/store.go)
#[tokio::test]
async fn given_fewer_events_than_the_latest_window_when_read_live_then_each_comes_and_then_a_later_one()
 {
    let store = started();
    append(&store, "first");
    append(&store, "second");
    let three = NonZeroU32::new(3).expect("not zero");

    let mut stream = live_from(&store, Vec::new(), Start::LatestN(three));
    append(&store, "later");

    assert_eq!(next_ids(&mut stream, 3).await, ["first", "second", "later"]);
}

/// Appends `id` under `owner`, expiring at `expires_at` when given.
fn append_owned<C: Clock + 'static>(
    store: &MemoryStore<C>,
    id: &str,
    owner: &str,
    expires_at: Option<time::OffsetDateTime>,
) {
    let mut params = EventParams::new("contract", "a", quote_received("acme", "1"))
        .with_id(id)
        .with_owner(owner)
        .with_namespace("domain");
    if let Some(expires_at) = expires_at {
        params = params.with_erasure(gotoes::ErasureConfig::at(expires_at));
    }
    store.add_event(params).now().expect("appended");
}

// Go: cursorBeforeLatestN counts the events the query selects (eventMatchesFilters), not every
// stored one: another owner's events and an expired event among the latest are not counted
#[tokio::test]
async fn given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_then_the_two_it_selects_come()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    let soon = clock.now() + Duration::from_secs(1);
    append_owned(&store, "a-1", "scope-a", None);
    append_owned(&store, "a-2", "scope-a", None);
    append_owned(&store, "b-1", "scope-b", None);
    append_owned(&store, "a-3", "scope-a", None);
    append_owned(&store, "a-expiring", "scope-a", Some(soon));
    append_owned(&store, "b-2", "scope-b", None);
    clock.advance(Duration::from_secs(2));
    let scope_a = Filter::default().with_owners(Owners::Only(vec!["scope-a".to_owned()]));
    let two = NonZeroU32::new(2).expect("not zero");

    let mut stream = live_from(&store, vec![scope_a], Start::LatestN(two));
    append_owned(&store, "a-later", "scope-a", None);

    assert_eq!(next_ids(&mut stream, 3).await, ["a-2", "a-3", "a-later"]);
}

// Go reads time.Now() where this store reads its clock: a live read judges expiry on the store's
// clock, which the test sets two days before the system's time
#[tokio::test]
async fn given_a_store_on_its_own_clock_when_read_live_then_expiry_is_judged_on_that_clock() {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    append_owned(
        &store,
        "expired-here",
        "scope-a",
        Some(clock.now() - Duration::from_secs(1)),
    );
    append_owned(
        &store,
        "expired-on-the-system-only",
        "scope-a",
        Some(clock.now() + Duration::from_hours(1)),
    );

    let mut stream = live_from(&store, Vec::new(), Start::Beginning);

    assert_eq!(
        next_ids(&mut stream, 1).await,
        ["expired-on-the-system-only"]
    );
}

/// Appends, as [`append_as`] does under the owner `scope-a`, an event that
/// expires at `expires_at`.
fn append_expiring<C: Clock + 'static, P: Payload + Send + 'static>(
    store: &MemoryStore<C>,
    id: &str,
    payload: P,
    expires_at: OffsetDateTime,
) -> Seq {
    store
        .add_event(
            EventParams::new("contract", "a", payload)
                .with_id(id)
                .with_owner("scope-a")
                .with_namespace("domain")
                .with_erasure(ErasureConfig::at(expires_at)),
        )
        .now()
        .expect("appended")
}

/// A started store on a clock two days before the system's, as the
/// clock stands still at 2026-12-03 09:30 UTC.
fn started_on_its_own_clock() -> (MemoryStore<ManualClock>, ManualClock) {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    (store, clock)
}

// Not in Go's contract: Go's memory store reads time.Now() where this store reads its clock. The
// live LatestN window is counted on that clock, where the last event, expired on the system's
// clock only, is visible (the adversary of slice M2, live_selection_sysnow)
#[tokio::test]
async fn given_a_store_on_its_own_clock_when_read_live_from_the_latest_two_then_the_window_is_counted_on_that_clock()
 {
    let (store, clock) = started_on_its_own_clock();
    append(&store, "first");
    append(&store, "second");
    let expires_at = clock.now() + Duration::from_hours(1);
    append_expiring(
        &store,
        "expired-on-the-system-only",
        quote_received("acme", "1"),
        expires_at,
    );
    let two = NonZeroU32::new(2).expect("not zero");

    let mut stream = live_from(&store, Vec::new(), Start::LatestN(two));

    assert_eq!(
        next_ids(&mut stream, 2).await,
        ["second", "expired-on-the-system-only"]
    );
    store.close();
}

// Not in Go's contract: Go's memory store reads time.Now() where this store reads its clock. A live
// read's boundary is resolved on that clock, where the last boundary, expired on the system's
// clock only, is visible (the adversary of slice M2, live_selection_new_sysnow)
#[tokio::test]
async fn given_a_store_on_its_own_clock_whose_last_boundary_expired_on_the_system_clock_only_when_read_live_then_it_starts_from_it()
 {
    let (store, clock) = started_on_its_own_clock();
    append_as(&store, "first-boundary", "scope-a", revised());
    append(&store, "between");
    let expires_at = clock.now() + Duration::from_hours(1);
    append_expiring(&store, "late-boundary", revised(), expires_at);
    append(&store, "tail");
    let start = Start::LatestOfSchemaType(QuoteRevised::SCHEMA_TYPE.to_owned());

    let mut stream = live_from(&store, Vec::new(), start);

    assert_eq!(next_ids(&mut stream, 2).await, ["late-boundary", "tail"]);
    store.close();
}
