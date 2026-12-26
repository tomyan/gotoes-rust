//! Time-based erasure, one run at a chosen time. Go:
//! `memorystore/erase_expired_test.go`.

use gotoes::{ErasureConfig, EventParams, Seq};
use time::{Duration, OffsetDateTime};

use crate::SqliteStore;
use crate::erasure::erase_expired_at;
use crate::fixture_tests::Blocking;
use crate::fixture_tests::{QuoteReceived, quote_received, stored_ids, stored_keys};

fn expiring_params(id: &str, expires_at: OffsetDateTime) -> EventParams<QuoteReceived> {
    EventParams::new("fact", "expiring", quote_received("acme", id))
        .with_owner("o")
        .with_namespace("n")
        .with_id(id)
        .with_erasure(ErasureConfig::at(expires_at))
}

/// Go's `appendExpiring`.
fn append_expiring(store: &SqliteStore, id: &str, expires_at: OffsetDateTime) -> Seq {
    store
        .add_event_now(expiring_params(id, expires_at))
        .expect("appended")
}

// Go: TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved
#[test]
fn given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go()
 {
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store opens");
    append_expiring(
        &store,
        "expired-past-the-margin",
        now - Duration::minutes(10),
    );
    append_expiring(
        &store,
        "expired-within-the-margin",
        now - Duration::minutes(4),
    );
    append_expiring(&store, "expires-later", now + Duration::hours(1));
    store
        .add_event_now(
            EventParams::new("fact", "kept", quote_received("acme", "kept"))
                .with_owner("o")
                .with_namespace("n")
                .with_id("never-expires"),
        )
        .expect("appended");

    let erased = erase_expired_at(&mut store.database(), now).expect("erased");

    assert_eq!(erased, 1);
    assert_eq!(
        stored_ids(&store),
        [
            "expired-within-the-margin",
            "expires-later",
            "never-expires"
        ]
    );
    assert_eq!(stored_keys(&store), 3);
}

#[test]
fn given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept() {
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store opens");
    append_expiring(&store, "at-the-margin", now - Duration::minutes(5));
    append_expiring(
        &store,
        "just-past",
        now - Duration::minutes(5) - Duration::nanoseconds(1),
    );

    assert_eq!(
        erase_expired_at(&mut store.database(), now).expect("erased"),
        1
    );
    assert_eq!(stored_ids(&store), ["at-the-margin"]);
}

// Go: TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain
#[test]
fn given_a_removed_event_then_its_id_can_be_appended_again() {
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first = append_expiring(&store, "reused", now - Duration::minutes(10));
    erase_expired_at(&mut store.database(), now).expect("erased");

    let second = append_expiring(&store, "reused", now + Duration::hours(1));

    assert!(second > first);
    assert_eq!(stored_ids(&store), ["reused"]);
}

#[test]
fn given_events_expired_long_ago_when_erased_on_demand_then_they_are_removed_and_counted() {
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store opens");
    append_expiring(&store, "a", now - Duration::hours(2));
    append_expiring(&store, "b", now + Duration::hours(2));
    append_expiring(&store, "c", now - Duration::hours(1));

    assert_eq!(
        erase_expired_at(&mut store.database(), OffsetDateTime::now_utc()).expect("erased"),
        2
    );
    assert_eq!(stored_ids(&store), ["b"]);
    assert_eq!(
        erase_expired_at(&mut store.database(), OffsetDateTime::now_utc()).expect("erased"),
        0
    );
}

// Go: TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder
#[tokio::test]
async fn given_a_live_stream_behind_a_removed_event_then_it_delivers_the_rest_in_order() {
    let now = OffsetDateTime::now_utc();
    let store = crate::fixture_tests::started();
    let mut live = crate::fixture_tests::live_from(&store, Vec::new(), gotoes::Start::Beginning);
    append_expiring(&store, "before", now + Duration::hours(1));
    append_expiring(&store, "expired", now - Duration::minutes(10));
    append_expiring(&store, "after", now + Duration::hours(1));

    erase_expired_at(&mut store.database(), now).expect("erased");

    assert_eq!(
        crate::fixture_tests::next_ids(&mut live, 2).await,
        ["before", "after"]
    );
}
