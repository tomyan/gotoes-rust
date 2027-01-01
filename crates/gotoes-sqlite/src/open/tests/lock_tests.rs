//! A file in WAL mode with a busy timeout of 1 s (slice SQ3; the
//! `SqliteStore` row in `MAPPING.md`): another connection's lock is waited
//! for up to the timeout, then the statement fails; a database in memory
//! waits for none. Not in Go, which has no `SQLite` store.

use std::time::{Duration, Instant};

use rusqlite::Connection;

use super::TempPath;
use crate::fixture_tests::{Blocking, quote, seq};
use crate::{Error, OpenError, SqliteStore};

/// rusqlite's own busy timeout, which a wait shorter than this is not.
const RUSQLITE_TIMEOUT: Duration = Duration::from_secs(5);

/// The shortest wait a busy timeout of 1 s gives: `SQLite`'s busy handler
/// sleeps in steps of up to 100 ms, so it may give up one step early.
const SHORTEST_WAIT: Duration = Duration::from_millis(900);

/// A setting of the store's connection, read with `PRAGMA`.
fn pragma<T: rusqlite::types::FromSql>(store: &SqliteStore, name: &str) -> T {
    store
        .database()
        .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .expect("the setting")
}

#[test]
fn given_a_file_then_its_connection_waits_1_s_for_a_lock_and_one_in_memory_waits_for_none() {
    let path = TempPath::new("busy");
    let file = SqliteStore::open(&path.0).expect("a file");
    let memory = SqliteStore::open_in_memory().expect("a store");

    assert_eq!(pragma::<i64>(&file, "busy_timeout"), 1000);
    assert_eq!(pragma::<i64>(&memory, "busy_timeout"), 0);
}

#[test]
fn given_a_file_then_it_is_in_wal_mode_and_stays_so_when_opened_again() {
    let path = TempPath::new("wal");
    let store = SqliteStore::open(&path.0).expect("a file");
    assert_eq!(pragma::<String>(&store, "journal_mode"), "wal");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
    drop(store);

    let mode: String = Connection::open(&path.0)
        .expect("the file")
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("the mode");
    let reopened = SqliteStore::open(&path.0).expect("the file again");

    assert_eq!(mode, "wal");
    assert_eq!(pragma::<String>(&reopened, "journal_mode"), "wal");
    assert_eq!(
        reopened.add_event_now(quote("quote-2", "swift")),
        Ok(seq(2))
    );
}

#[test]
fn given_a_database_in_memory_then_it_keeps_sqlites_journal() {
    let store = SqliteStore::open_in_memory().expect("a store");

    assert_eq!(pragma::<String>(&store, "journal_mode"), "memory");
}

#[test]
fn given_another_connection_releasing_its_lock_within_the_timeout_when_appended_then_it_waits_and_stores()
 {
    let path = TempPath::new("released");
    let store = SqliteStore::open(&path.0).expect("a new file");
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        other.execute_batch("ROLLBACK").expect("released");
    });
    let started = Instant::now();

    let added = store.add_event_now(quote("quote-1", "acme"));

    let waited = started.elapsed();
    release.join().expect("the other connection");
    assert_eq!(added, Ok(seq(1)));
    assert!(
        waited >= Duration::from_millis(150),
        "the append waited {waited:?}"
    );
}

#[test]
fn given_another_connection_holding_the_write_lock_when_appended_then_storage_after_the_timeout() {
    let path = TempPath::new("locked");
    let store = SqliteStore::open(&path.0).expect("a new file");
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let started = Instant::now();

    let added = store.add_event_now(quote("quote-1", "acme"));

    let waited = started.elapsed();
    assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
    assert!(waited >= SHORTEST_WAIT, "the append waited {waited:?}");
    assert!(waited < RUSQLITE_TIMEOUT, "the append waited {waited:?}");
    other.execute_batch("ROLLBACK").expect("released");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

#[test]
fn given_another_connection_holding_the_write_lock_when_opened_then_storage_after_the_timeout() {
    let path = TempPath::new("locked-open");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let started = Instant::now();

    let refused = SqliteStore::open(&path.0);

    let waited = started.elapsed();
    assert!(
        matches!(refused, Err(OpenError::Storage { .. })),
        "{refused:?}"
    );
    assert!(waited >= SHORTEST_WAIT, "the open waited {waited:?}");
    assert!(waited < RUSQLITE_TIMEOUT, "the open waited {waited:?}");
    other.execute_batch("ROLLBACK").expect("released");
    assert!(SqliteStore::open(&path.0).is_ok());
}

#[test]
fn given_sqlites_answer_to_the_journal_mode_then_only_wal_is_taken() {
    assert_eq!(super::super::journal_mode_taken("wal"), Ok(()));
    assert_eq!(super::super::journal_mode_taken("WAL"), Ok(()));
    for mode in ["delete", "memory", "truncate", "off", ""] {
        assert_eq!(
            super::super::journal_mode_taken(mode),
            Err(OpenError::Storage {
                detail: format!("the journal mode is {mode}, not wal")
            }),
            "{mode}"
        );
    }
}
