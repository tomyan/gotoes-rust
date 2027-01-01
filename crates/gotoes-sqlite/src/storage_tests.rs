//! Failures of the database under the store's operations: a row the store
//! cannot read, and a delete the database refuses. Not in Go, whose memory
//! store cannot fail there; the rows of `MAPPING.md` Area Q say what each
//! operation does.

use std::task::Poll;

use gotoes::{
    ConsistentSnapshotStore, EraserStore, ErasureConfig, EventParams, EventStore, Filter,
    QueryOptions, QueryStart, Start, StoreError, StoreErrorKind,
};
use gotoes_testkit::ready_now;
use time::{Duration, OffsetDateTime};

use crate::erasure::erase_expired_at;
use crate::fixture_tests::{
    Blocking, QuoteReceived, integer, live_from, next, quote, quote_received, ready, scope, seq,
    stored_ids,
};
use crate::{Error, SqliteStore, UnusableDatabase};

/// Makes the metadata of the event at `at` unreadable: its offset is text,
/// which no read's condition looks at.
fn spoil(store: &SqliteStore, at: i64) {
    let changed = store
        .database()
        .execute(
            "UPDATE events SET created_offset = 'not an offset' WHERE seq = ?1",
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
            "UPDATE events SET created_offset = CAST(?1 AS INTEGER) WHERE seq = ?2",
            rusqlite::params![metadata, at],
        )
        .expect("an update");
}

/// The stored metadata of the event at `at` that [`spoil`] changes.
fn keep(store: &SqliteStore, at: i64) -> String {
    store
        .database()
        .query_row(
            "SELECT CAST(created_offset AS TEXT) FROM events WHERE seq = ?1",
            [at],
            |row| row.get(0),
        )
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

    let mut stream =
        ready_now(store.query_events(vec![Filter::default()], QueryOptions::default()));

    for _ in 0..2 {
        assert!(
            matches!(ready(&mut stream), Poll::Ready(Some(Err(ref error))) if is_storage(error))
        );
    }
    assert!(ready_now(stream.start_after()).is_err_and(|error| is_storage(&error)));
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
    let mut stream = ready_now(store.query_events(vec![Filter::default()], options));
    assert!(ready_now(stream.start_after()).is_err_and(|error| is_storage(&error)));

    mend(&store, 1, &metadata);

    assert_eq!(ready_now(stream.start_after()), Ok(None));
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

    let erased = ready_now(store.erase_aggregate_events(&scope(
        "default",
        "quotes",
        "delivery",
        "delivery-1",
    )));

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
    assert!(std::error::Error::source(&error).is_none());
    assert!(error.held_store_error().is_none());
    assert_eq!(error.batch_position(), None);
}

#[test]
fn given_unusable_then_its_text_and_kind_are_storage_s() {
    let error = Error::Unusable(UnusableDatabase::NoCounter);

    assert_eq!(error.to_string(), "sqlite: the sequence counter is missing");
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&error).is_none());
    assert!(error.held_store_error().is_none());
    assert_eq!(error.batch_position(), None);
}

#[test]
fn given_unusable_when_it_passes_through_the_machinery_then_it_comes_back_as_it_was() {
    let error = Error::Unusable(UnusableDatabase::NoCounter);

    let local = error.clone().into_local();

    assert!(
        matches!(local, gotoes_localstore::Error::Store(_)),
        "{local:?}"
    );
    assert_eq!(Error::from_local(local), error);
}

#[test]
fn given_an_insert_refused_part_way_through_a_batch_then_nothing_is_stored() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .database()
        .execute_batch(
            "CREATE TRIGGER held BEFORE INSERT ON events WHEN new.id = 'quote-2' \
             BEGIN SELECT RAISE(ABORT, 'held'); END",
        )
        .expect("a trigger");

    let added = store.add_batch_now([quote("quote-1", "acme"), quote("quote-2", "swift")]);

    assert!(added.as_ref().is_err_and(is_storage), "{added:?}");
    assert_eq!(stored_ids(&store), Vec::<String>::new());
    store
        .database()
        .execute_batch("DROP TRIGGER held")
        .expect("dropped");
    assert_eq!(store.add_event_now(quote("quote-3", "rapid")), Ok(seq(1)));
}

#[test]
fn given_an_unreadable_expiring_row_when_expired_events_are_erased_then_none_are_and_the_run_fails()
{
    let now = OffsetDateTime::now_utc();
    let store = SqliteStore::open_in_memory().expect("a store");
    for id in ["expired-1", "expired-2", "expired-3"] {
        store
            .add_event_now(expiring(id, now - Duration::hours(1)))
            .expect("appended");
    }
    spoil(&store, 2);

    let run = erase_expired_at(&mut store.database(), now);

    assert!(run.as_ref().is_err_and(is_storage), "{run:?}");
    assert_eq!(stored_ids(&store), ["expired-1", "expired-2", "expired-3"]);
}

#[tokio::test]
async fn given_an_unreadable_row_when_a_snapshot_is_taken_then_storage_before_the_build() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .add_event_now(quote("quote-2", "swift"))
        .expect("appended");
    spoil(&store, 2);
    let built = std::sync::atomic::AtomicBool::new(false);

    let appended = store
        .append_event_from_snapshot(vec![Filter::default()], |_| {
            built.store(true, std::sync::atomic::Ordering::Relaxed);
            async { Ok::<_, std::convert::Infallible>(quote("rollup-1", "acme")) }
        })
        .await;

    assert!(
        matches!(&appended, Err(gotoes::SnapshotError::Store(error)) if is_storage(error)),
        "{appended:?}"
    );
    assert!(!built.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(stored_ids(&store), ["quote-1", "quote-2"]);
}

/// A historical query of `start` on a store holding one quote whose row is
/// unreadable when the query is made and mended after: the query's stream.
fn unresolved_then_mended(store: &SqliteStore, start: Start) -> crate::QueryStream {
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let metadata = keep(store, 1);
    spoil(store, 1);
    let options = QueryOptions::default().with_start(start);
    let mut stream = ready_now(store.query_events(vec![Filter::default()], options));
    assert!(matches!(ready(&mut stream), Poll::Ready(Some(Err(ref error))) if is_storage(error)));
    mend(store, 1, &metadata);
    stream
}

#[test]
fn given_an_unresolved_latest_n_query_when_mended_then_its_window_is_reported_first() {
    let store = SqliteStore::open_in_memory().expect("a store");
    let mut stream = unresolved_then_mended(&store, Start::LatestN(std::num::NonZeroU32::MIN));

    assert!(
        ready_now(stream.window()).is_ok_and(|window| window.is_some()),
        "the window is reported once the query resolves"
    );
}

#[test]
fn given_an_unresolved_time_query_when_mended_then_its_start_time_is_reported_first() {
    let store = SqliteStore::open_in_memory().expect("a store");
    let time = OffsetDateTime::UNIX_EPOCH;
    let mut stream = unresolved_then_mended(&store, Start::Time(time));

    assert_eq!(ready_now(stream.start_time()), Ok(Some(time)));
}

#[tokio::test]
async fn given_an_unreadable_row_when_a_live_query_is_made_then_storage_until_it_is_mended() {
    let store = crate::fixture_tests::started();
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let metadata = keep(&store, 1);
    spoil(&store, 1);
    let mut stream = live_from(
        &store,
        Vec::new(),
        Start::LatestN(std::num::NonZeroU32::MIN),
    );
    assert!(matches!(ready(&mut stream), Poll::Ready(Some(Err(ref error))) if is_storage(error)));

    mend(&store, 1, &metadata);

    let event = next(&mut stream).await.expect("an event");
    assert_eq!(event.event.metadata.id, "quote-1");
}

#[tokio::test]
async fn given_a_live_read_with_a_limit_then_a_storage_error_is_not_counted_against_it() {
    let store = crate::fixture_tests::started();
    let options = QueryOptions::default()
        .with_delivery(gotoes::Delivery::Live)
        .with_limit(std::num::NonZeroU32::new(2).expect("two"));
    let mut stream = ready_now(store.query_events(Vec::new(), options));
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .add_event_now(quote("quote-2", "swift"))
        .expect("appended");
    let metadata = keep(&store, 2);
    spoil(&store, 2);

    assert_eq!(
        next(&mut stream).await.expect("an event").event.metadata.id,
        "quote-1"
    );
    let failed = next(&mut stream).await;
    assert!(failed.as_ref().is_err_and(is_storage), "{failed:?}");
    mend(&store, 2, &metadata);

    assert_eq!(
        next(&mut stream).await.expect("an event").event.metadata.id,
        "quote-2"
    );
    assert!(matches!(ready(&mut stream), Poll::Ready(None)));
}

#[tokio::test]
async fn given_an_unresolved_live_query_when_the_store_is_closed_then_the_stream_is_closed() {
    let store = crate::fixture_tests::started();
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    spoil(&store, 1);
    let mut stream = live_from(
        &store,
        Vec::new(),
        Start::LatestN(std::num::NonZeroU32::MIN),
    );
    assert!(matches!(ready(&mut stream), Poll::Ready(Some(Err(ref error))) if is_storage(error)));

    store.close();

    for _ in 0..2 {
        assert!(matches!(
            ready(&mut stream),
            Poll::Ready(Some(Err(Error::StreamClosed)))
        ));
    }
    assert_eq!(ready_now(stream.start_after()), Err(Error::StreamClosed));
}

/// A store with a quote for `delivery-1` at sequence 1 and one for
/// `delivery-2` at sequence 2, the event at `unreadable` spoilt, and a
/// filter for each delivery.
fn two_filters_one_unreadable(unreadable: i64) -> (SqliteStore, [Filter; 2]) {
    let store = SqliteStore::open_in_memory().expect("a store");
    for delivery in ["delivery-1", "delivery-2"] {
        let quote = EventParams::new("delivery", delivery, quote_received("acme", "12.50"))
            .with_namespace("quotes");
        store.add_event_now(quote).expect("appended");
    }
    spoil(&store, unreadable);
    let filters = ["delivery-1", "delivery-2"].map(|id| Filter::default().with_aggregate_ids([id]));
    (store, filters)
}

#[test]
fn given_two_filters_and_the_oldest_row_unreadable_when_one_event_is_read_then_storage() {
    let (store, filters) = two_filters_one_unreadable(1);
    let first = QueryOptions::default().with_limit(std::num::NonZeroU32::MIN);

    let read = store.read_events(&filters, &first);

    assert!(read.is_err_and(|error| is_storage(&error)));
}

#[test]
fn given_two_filters_and_the_newest_row_unreadable_when_the_latest_is_read_then_storage() {
    let (store, filters) = two_filters_one_unreadable(2);
    let latest = QueryOptions::default().with_start(Start::LatestN(std::num::NonZeroU32::MIN));

    let read = store.read_events(&filters, &latest);

    assert!(read.is_err_and(|error| is_storage(&error)));
}
