//! Another connection's write lock: the store does not wait for it, as the
//! `SqliteStore` row in `MAPPING.md` says, until slice SQ3 sets a busy
//! timeout. Not in Go, which has no `SQLite` store.

use rusqlite::Connection;

use super::TempPath;
use crate::fixture_tests::{Blocking, quote, seq};
use crate::{Error, OpenError, SqliteStore};

#[test]
fn given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once() {
    let path = TempPath::new("locked");
    let store = SqliteStore::open(&path.0).expect("a new file");
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let started = std::time::Instant::now();

    let added = store.add_event_now(quote("quote-1", "acme"));

    assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
    // rusqlite's own busy timeout is 5 s; a refusal within 1 s is one that
    // did not wait for it.
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "the append waited {:?}",
        started.elapsed()
    );
    other.execute_batch("ROLLBACK").expect("released");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

#[test]
fn given_another_connection_holding_the_write_lock_when_opened_then_storage_at_once() {
    let path = TempPath::new("locked-open");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let started = std::time::Instant::now();

    let refused = SqliteStore::open(&path.0);

    assert!(
        matches!(refused, Err(OpenError::Storage { .. })),
        "{refused:?}"
    );
    // rusqlite's own busy timeout is 5 s; a refusal within 1 s is one that
    // did not wait for it.
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "the open waited {:?}",
        started.elapsed()
    );
    other.execute_batch("ROLLBACK").expect("released");
    assert!(SqliteStore::open(&path.0).is_ok());
}

#[test]
fn given_an_opened_store_then_its_connection_does_not_wait_for_a_lock() {
    let path = TempPath::new("busy");
    for store in [
        SqliteStore::open_in_memory().expect("a store"),
        SqliteStore::open(&path.0).expect("a file"),
    ] {
        let timeout: i64 = store
            .database()
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .expect("the timeout");

        assert_eq!(timeout, 0);
    }
}
