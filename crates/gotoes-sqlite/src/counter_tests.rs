//! The counter changed by another writer after the store opened the
//! database: each call that reads it refuses it as
//! [`Error::Unusable`] (slice SQ3; `MAPPING.md`, Area Q, the `Error` row),
//! and a query that meets it is tried again, as after a failed statement.
//! Not in Go, whose memory store has no counter row.

use std::task::Poll;

use gotoes::{EventStore, Filter, QueryOptions};
use gotoes_testkit::ready_now;

use crate::fixture_tests::{Blocking, quote, ready, seq, stored_ids};
use crate::{Error, SqliteStore, UnusableDatabase};

/// A store holding `quote-1` at sequence 1.
fn store_of_one() -> SqliteStore {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
}

/// Runs `sql` on the store's database, as another writer would.
fn change(store: &SqliteStore, sql: &str) {
    store.database().execute_batch(sql).expect("changed");
}

#[test]
fn given_the_counter_s_row_deleted_when_an_event_is_appended_then_it_is_refused_as_no_counter() {
    let store = store_of_one();
    change(&store, "DELETE FROM sequence_counter");

    let refused = store.add_event_now(quote("quote-2", "swift"));

    assert_eq!(refused, Err(Error::Unusable(UnusableDatabase::NoCounter)));
    assert_eq!(stored_ids(&store), ["quote-1"]);
    change(
        &store,
        "INSERT INTO sequence_counter (only, last_seq, seed) VALUES (1, 1, NULL)",
    );
    assert_eq!(store.add_event_now(quote("quote-2", "swift")), Ok(seq(2)));
}

#[test]
fn given_a_counter_the_store_did_not_write_when_an_event_is_appended_then_it_is_refused() {
    let cases = [
        (
            "UPDATE sequence_counter SET last_seq = -1",
            UnusableDatabase::CounterBelowZero { last: -1 },
        ),
        (
            "UPDATE sequence_counter SET seed = 0",
            UnusableDatabase::SeedBelowOne { seed: 0 },
        ),
        (
            "UPDATE sequence_counter SET seed = 2",
            UnusableDatabase::CounterBelowSeed { last: 1, seed: 2 },
        ),
    ];
    for (sql, reason) in cases {
        let store = store_of_one();
        change(&store, sql);

        let refused = store.add_event_now(quote("quote-2", "swift"));

        assert_eq!(refused, Err(Error::Unusable(reason)), "{sql}");
        assert_eq!(stored_ids(&store), ["quote-1"], "{sql}");
    }
}

/// Asserts that a poll yielded [`UnusableDatabase::NoCounter`].
fn assert_no_counter(polled: &Poll<Option<Result<gotoes::StreamEvent, Error>>>) {
    let no_counter = Error::Unusable(UnusableDatabase::NoCounter);
    assert!(
        matches!(polled, Poll::Ready(Some(Err(error))) if *error == no_counter),
        "{polled:?}"
    );
}

#[test]
fn given_the_counter_s_row_deleted_when_queried_then_the_query_is_tried_again_at_each_poll() {
    let store = store_of_one();
    change(&store, "DELETE FROM sequence_counter");

    let mut stream =
        ready_now(store.query_events(vec![Filter::default()], QueryOptions::default()));

    for _ in 0..2 {
        assert_no_counter(&ready(&mut stream));
    }
    assert!(format!("{stream:?}").contains("unresolved"), "{stream:?}");
    change(
        &store,
        "INSERT INTO sequence_counter (only, last_seq, seed) VALUES (1, 1, NULL)",
    );
    let first = ready(&mut stream);
    assert!(
        matches!(&first, Poll::Ready(Some(Ok(event))) if event.event.metadata.id == "quote-1"),
        "{first:?}"
    );
}
