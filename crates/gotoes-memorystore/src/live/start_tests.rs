//! Where a live stream starts, and how it goes on from there: the cases
//! Go's `RunStartPositionContract` and `RunFromLatestSchemaTypeContract`
//! do not have. The cases of Go's contract suites run from `tests/contracts.rs`,
//! through `gotoes-testkit`.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Clock, ErasureConfig, EventParams, EventStore, Filter, Owners, Payload, Seq, Start};
use time::OffsetDateTime;

use crate::MemoryStore;
use crate::fixture_tests::{
    Now, QuoteRevised, live_from, next_ids, quote_received, ready, started,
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

/// A clock whose wall time a test sets, and may set back; its instants and
/// sleeps are the system's.
#[derive(Clone)]
struct SetClock(std::sync::Arc<std::sync::Mutex<OffsetDateTime>>);

impl SetClock {
    fn set(&self, now: OffsetDateTime) {
        *self.0.lock().expect("the clock") = now;
    }
}

impl Clock for SetClock {
    type Sleep = <gotoes::SystemClock as Clock>::Sleep;

    fn now(&self) -> OffsetDateTime {
        *self.0.lock().expect("the clock")
    }

    fn instant(&self) -> std::time::Instant {
        gotoes::SystemClock.instant()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        gotoes::SystemClock.sleep(duration)
    }
}

// New (`reviews/R1/cold.md`, third round): a live stream of the latest n reads on from the
// start it reports, so an event that had expired when it opened, visible again because the
// clock went back, is not delivered: with none, fewer than n and exactly n selected
// (`reviews/R1/adversary.md`, round 3, M1 and M2, here refused).
#[tokio::test]
async fn given_the_clock_set_back_then_a_live_latest_n_stream_delivers_nothing_at_or_below_its_start()
 {
    let opened = ManualClock::DEFAULT_START;
    for (latest, kept, start) in [(1, false, 1), (5, true, 1), (1, true, 1)] {
        let clock = SetClock(std::sync::Arc::new(std::sync::Mutex::new(opened)));
        let store = MemoryStore::with_clock(clock.clone());
        store.start().expect("started");
        append_owned(
            &store,
            "expiring",
            "scope-a",
            Some(opened + Duration::from_secs(1)),
        );
        if kept {
            append_owned(&store, "kept", "scope-a", None);
        }
        clock.set(opened + Duration::from_secs(2));
        let n = NonZeroU32::new(latest).expect("not zero");
        let mut stream = live_from(&store, Vec::new(), Start::LatestN(n));
        let reported = gotoes::QueryStart::start_after(&mut stream).now();
        assert_eq!(reported, Ok(Seq::try_from(start).ok()), "latest {latest}");
        clock.set(opened);
        append_owned(&store, "later", "scope-a", None);
        let expected: &[&str] = if kept { &["kept", "later"] } else { &["later"] };
        assert_eq!(
            next_ids(&mut stream, expected.len()).await,
            expected,
            "latest {latest}"
        );
    }
}
