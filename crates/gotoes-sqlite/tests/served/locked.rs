//! An append through the server on this store while a second connection
//! holds the file's write lock (slice SQ5): the store waits for the lock
//! up to its busy timeout of 1 s (founder decision 115 (a)), then the
//! route answers 500 `internal`, `sqlite: database is locked`; once the
//! lock is released, the next append is stored. Slice SQ4 read its own
//! test's sleeps, which the held runtime delayed, as a refusal within
//! 100 ms to 200 ms (`TIDY.md`, "2027-01-02, slice SQ4", point (d)); here
//! the wait is measured with the standard clock, which no runtime holds.
//! No Go test: Go has no `SQLite` store.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gotoes::{EventParams, EventStore, Payload};
use gotoes_protocol::ErrorKind;
use gotoes_server::Server;
use gotoes_sqlite::SqliteStore;
use serde::Serialize;

use crate::serve::client_of;
use crate::serve::loopback::{bind_loopback, serve_on};
use crate::temp_path::TempPath;

/// The shortest wait a busy timeout of 1 s gives: `SQLite`'s busy handler
/// sleeps in steps of up to 100 ms, so it may give up one step early (as
/// the crate's `open/tests/lock_tests.rs` has it).
const SHORTEST_WAIT: Duration = Duration::from_millis(900);

/// rusqlite's own busy timeout, 5 s, which the store's wait is shorter
/// than (as the crate's `open/tests/lock_tests.rs` has it); within
/// nextest's 10 s.
const RUSQLITE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
struct Quote {
    carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(carrier: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier }).with_namespace("quotes")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_another_connections_write_lock_when_appended_through_the_server_then_refused_after_the_busy_timeout()
 {
    let path = TempPath::new("served-locked");
    let store = Arc::new(SqliteStore::open(&path.0).expect("the database file opens"));
    let (listener, address) = bind_loopback().await;
    serve_on(Server::new(Arc::clone(&store)).into_router(), listener);
    let client = client_of(address);
    client.add_event(quote("north")).await.expect("appended");
    let locking = rusqlite::Connection::open(&path.0).expect("a second connection");
    locking
        .execute_batch("BEGIN IMMEDIATE")
        .expect("the write lock");
    let started = Instant::now();

    let refused = tokio::time::timeout(RUSQLITE_TIMEOUT, client.add_event(quote("west")))
        .await
        .expect("answered within rusqlite's own timeout");

    let waited = started.elapsed();
    let Err(gotoes_client::Error::Refused(refusal)) = refused else {
        panic!("the append was not refused: {refused:?}");
    };
    assert_eq!(refusal.status().as_u16(), 500);
    assert_eq!(refusal.body().kind, ErrorKind::Internal);
    assert_eq!(refusal.body().message, "sqlite: database is locked");
    assert!(waited >= SHORTEST_WAIT, "the append waited {waited:?}");
    assert!(waited < RUSQLITE_TIMEOUT, "the append waited {waited:?}");
    locking
        .execute_batch("ROLLBACK")
        .expect("the lock is released");
    let seq = client.add_event(quote("west")).await.expect("appended");
    assert_eq!(seq.get(), 2);
}
