//! Time-based erasure, one run at a chosen time. Go:
//! `memorystore/erase_expired_test.go`.

use gotoes::{ErasureConfig, EventParams, Seq};
use time::{Duration, OffsetDateTime};

use crate::MemoryStore;
use crate::fixture_tests::{QuoteReceived, quote_received, stored_ids, stored_keys};

fn expiring_params(id: &str, expires_at: OffsetDateTime) -> EventParams<QuoteReceived> {
    EventParams::new("fact", "expiring", quote_received("acme", id))
        .with_owner("o")
        .with_namespace("n")
        .with_id(id)
        .with_erasure(ErasureConfig {
            expires_at: Some(expires_at),
        })
}

/// Go's `appendExpiring`.
fn append_expiring(store: &MemoryStore, id: &str, expires_at: OffsetDateTime) -> Seq {
    store
        .add_event(expiring_params(id, expires_at))
        .expect("appended")
}

// Go: TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved
#[test]
fn given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go()
 {
    let now = OffsetDateTime::now_utc();
    let store = MemoryStore::new();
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
        .add_event(
            EventParams::new("fact", "kept", quote_received("acme", "kept"))
                .with_owner("o")
                .with_namespace("n")
                .with_id("never-expires"),
        )
        .expect("appended");

    let erased = store.erase_expired_at(now);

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
    let store = MemoryStore::new();
    append_expiring(&store, "at-the-margin", now - Duration::minutes(5));
    append_expiring(
        &store,
        "just-past",
        now - Duration::minutes(5) - Duration::nanoseconds(1),
    );

    assert_eq!(store.erase_expired_at(now), 1);
    assert_eq!(stored_ids(&store), ["at-the-margin"]);
}

// Go: TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain
#[test]
fn given_a_removed_event_then_its_id_can_be_appended_again() {
    let now = OffsetDateTime::now_utc();
    let store = MemoryStore::new();
    let first = append_expiring(&store, "reused", now - Duration::minutes(10));
    store.erase_expired_at(now);

    let second = append_expiring(&store, "reused", now + Duration::hours(1));

    assert!(second > first);
    assert_eq!(stored_ids(&store), ["reused"]);
}

#[test]
fn given_events_expired_long_ago_when_erased_on_demand_then_they_are_removed_and_counted() {
    let now = OffsetDateTime::now_utc();
    let store = MemoryStore::new();
    append_expiring(&store, "a", now - Duration::hours(2));
    append_expiring(&store, "b", now + Duration::hours(2));
    append_expiring(&store, "c", now - Duration::hours(1));

    assert_eq!(store.erase_expired_events(), 2);
    assert_eq!(stored_ids(&store), ["b"]);
    assert_eq!(store.erase_expired_events(), 0);
}
