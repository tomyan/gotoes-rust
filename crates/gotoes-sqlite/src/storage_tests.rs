//! Failures of the database under the store's operations: a row the store
//! cannot read, and a delete the database refuses. Not in Go, whose memory
//! store cannot fail there; the rows of `MAPPING.md` Area Q say what each
//! operation does.

use std::task::Poll;

use gotoes::{
    EraserStore, ErasureConfig, EventParams, EventStore, Filter, QueryOptions, QueryStart, Start,
    StoreError, StoreErrorKind,
};
use time::{Duration, OffsetDateTime};

use crate::erasure::erase_expired_at;
use crate::fixture_tests::{
    Blocking, Now, QuoteReceived, integer, live_from, next, quote, quote_received, ready, scope,
    seq, stored_ids,
};
use crate::{Error, SqliteStore};

/// Makes the metadata of the event at `at` unreadable.
fn spoil(store: &SqliteStore, at: i64) {
    let changed = store
        .database()
        .execute(
            "UPDATE events SET metadata = 'not json' WHERE seq = ?1",
            [at],
        )
        .expect("an update");
    assert_eq!(changed, 1);
}

/// Puts back the metadata of the event at `at`, kept by [`keep`].
fn mend(store: &SqliteStore, at: i64, metadata: &str) {
    store
        .database()
        .execute(
            "UPDATE events SET metadata = ?1 WHERE seq = ?2",
            rusqlite::params![metadata, at],
        )
        .expect("an update");
}

/// The stored metadata of the event at `at`.
fn keep(store: &SqliteStore, at: i64) -> String {
    store
        .database()
        .query_row("SELECT metadata FROM events WHERE seq = ?1", [at], |row| {
            row.get(0)
        })
        .expect("the metadata")
}

fn is_storage(error: &Error) -> bool {
    matches!(error, Error::Storage { .. }) && error.kind() == StoreErrorKind::Other
}

#[test]
fn given_an_unreadable_row_when_read_historically_then_storage_until_it_is_mended() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .add_event_now(quote("quote-2", "swift"))
        .expect("appended");
    let metadata = keep(&store, 2);
    spoil(&store, 2);

    let mut stream = store
        .query_events(vec![Filter::default()], QueryOptions::default())
        .now();

    for _ in 0..2 {
        assert!(
            matches!(ready(&mut stream), Poll::Ready(Some(Err(ref error))) if is_storage(error))
        );
    }
    assert!(
        stream
            .start_after()
            .now()
            .is_err_and(|error| is_storage(&error))
    );
    assert!(format!("{stream:?}").contains("unresolved"), "{stream:?}");
    mend(&store, 2, &metadata);
    let ids: Vec<String> = std::iter::from_fn(|| match ready(&mut stream) {
        Poll::Ready(Some(item)) => Some(item.expect("an event").event.metadata.id),
        Poll::Ready(None) => None,
        Poll::Pending => panic!("a historical stream waited"),
    })
    .collect();
    assert_eq!(ids, ["quote-1", "quote-2"]);
}

#[test]
fn given_an_unreadable_row_when_a_query_is_resolved_then_its_start_is_reported_after_mending() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let metadata = keep(&store, 1);
    spoil(&store, 1);
    let options = QueryOptions::default().with_start(Start::LatestN(std::num::NonZeroU32::MIN));
    let mut stream = store.query_events(vec![Filter::default()], options).now();
    assert!(
        stream
            .start_after()
            .now()
            .is_err_and(|error| is_storage(&error))
    );

    mend(&store, 1, &metadata);

    assert_eq!(stream.start_after().now(), Ok(None));
    assert!(
        matches!(ready(&mut stream), Poll::Ready(Some(Ok(ref event))) if event.event.metadata.id == "quote-1")
    );
}

#[tokio::test]
async fn given_a_live_read_when_its_next_row_is_unreadable_then_storage_and_then_the_same_event() {
    let store = crate::fixture_tests::started();
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .add_event_now(quote("quote-2", "swift"))
        .expect("appended");
    assert_eq!(
        next(&mut stream).await.expect("an event").event.metadata.id,
        "quote-1"
    );
    let metadata = keep(&store, 2);
    spoil(&store, 2);

    let failed = next(&mut stream).await;
    assert!(failed.as_ref().is_err_and(is_storage), "{failed:?}");
    mend(&store, 2, &metadata);

    let event = next(&mut stream).await.expect("an event");
    assert_eq!(
        (event.event.metadata.id.as_str(), event.event.metadata.seq),
        ("quote-2", seq(2))
    );
}

#[test]
fn given_an_unreadable_row_when_read_by_sequence_then_storage() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    spoil(&store, 1);

    let read = store.event_by_seq_now(seq(1));

    assert!(read.as_ref().is_err_and(is_storage), "{read:?}");
    assert!(
        read.is_err_and(|error| error.to_string().starts_with("sqlite: ")),
        "the text names the store"
    );
}

#[test]
fn given_an_unreadable_row_when_appended_against_its_key_then_storage_and_nothing_appended() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .database()
        .execute("UPDATE events SET data = X'00' WHERE seq = 1", [])
        .expect("an update");
    let highest = integer(&store, "SELECT last_seq FROM sequence_counter");

    let added = store.add_event_now(quote("quote-1", "acme"));

    assert!(added.as_ref().is_err_and(is_storage), "{added:?}");
    assert_eq!(
        integer(&store, "SELECT last_seq FROM sequence_counter"),
        highest
    );
    assert_eq!(stored_ids(&store), ["quote-1"]);
}

fn expiring(id: &str, expires_at: OffsetDateTime) -> EventParams<QuoteReceived> {
    EventParams::new("fact", id, quote_received("acme", id))
        .with_owner("o")
        .with_namespace("n")
        .with_id(id)
        .with_erasure(ErasureConfig::at(expires_at))
}

/// A trigger that makes the database refuse to delete the event `id`.
fn refuse_deleting(store: &SqliteStore, id: &str) {
    store
        .database()
        .execute_batch(&format!(
            "CREATE TRIGGER held BEFORE DELETE ON events WHEN old.id = '{id}' \
             BEGIN SELECT RAISE(ABORT, 'held'); END"
        ))
        .expect("a trigger");
}

#[test]
fn given_a_delete_refused_when_expired_events_are_erased_then_none_are_and_the_run_fails() {
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store");
    for id in ["expired-1", "expired-2", "expired-3"] {
        store
            .add_event_now(expiring(id, now - Duration::hours(1)))
            .expect("appended");
    }
    refuse_deleting(&store, "expired-2");

    let run = erase_expired_at(&mut store.database(), now);

    assert!(run.as_ref().is_err_and(is_storage), "{run:?}");
    assert_eq!(stored_ids(&store), ["expired-1", "expired-2", "expired-3"]);
}

#[test]
fn given_a_delete_refused_when_an_aggregate_is_erased_then_storage_and_none_are() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .add_event_now(quote("quote-2", "swift"))
        .expect("appended");
    refuse_deleting(&store, "quote-2");

    let erased = store
        .erase_aggregate_events(&scope("default", "quotes", "delivery", "delivery-1"))
        .now();

    assert!(erased.as_ref().is_err_and(is_storage), "{erased:?}");
    assert_eq!(stored_ids(&store), ["quote-1", "quote-2"]);
}

#[test]
fn given_storage_then_its_text_and_kind() {
    let error = Error::Storage {
        detail: "disk I/O error".to_owned(),
    };

    assert_eq!(error.to_string(), "sqlite: disk I/O error");
    assert_eq!(error.kind(), StoreErrorKind::Other);
}
