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

/// When the other connection releases its lock in the tests that release
/// it after the busy timeout: half a timeout after it, and half a timeout
/// before a second wait of 1 s would end (slice SQ5's test adversary,
/// round 1: an append that began its transaction again after `SQLITE_BUSY`
/// waited 2 s and was stored).
const RELEASED_AFTER_TIMEOUT: Duration = Duration::from_millis(1500);

/// `other`, holding the file's write lock, released on a thread of its own
/// after [`RELEASED_AFTER_TIMEOUT`].
fn released_late(other: Connection) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        std::thread::sleep(RELEASED_AFTER_TIMEOUT);
        other.execute_batch("ROLLBACK").expect("released");
    })
}

// The store waits 1 s once, not again: a lock released after the busy
// timeout, and before a second one would end, leaves the append refused.
#[test]
fn given_another_connection_releasing_its_lock_after_the_timeout_when_appended_then_storage() {
    let path = TempPath::new("released-late");
    let store = SqliteStore::open(&path.0).expect("a new file");
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let release = released_late(other);

    let added = store.add_event_now(quote("quote-1", "acme"));

    release.join().expect("the other connection");
    assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

// As above, for an open of the file.
#[test]
fn given_another_connection_releasing_its_lock_after_the_timeout_when_opened_then_storage() {
    let path = TempPath::new("released-late-open");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let other = Connection::open(&path.0).expect("the file");
    other.execute_batch("BEGIN IMMEDIATE").expect("the lock");
    let release = released_late(other);

    let refused = SqliteStore::open(&path.0);

    release.join().expect("the other connection");
    assert!(
        matches!(refused, Err(OpenError::Storage { .. })),
        "{refused:?}"
    );
    assert!(SqliteStore::open(&path.0).is_ok());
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
    assert_eq!(super::super::wal::journal_mode_taken("wal"), Ok(()));
    assert_eq!(super::super::wal::journal_mode_taken("WAL"), Ok(()));
    for mode in ["delete", "memory", "truncate", "off", ""] {
        assert_eq!(
            super::super::wal::journal_mode_taken(mode),
            Err(OpenError::Storage {
                detail: format!("the journal mode is {mode}, not wal")
            }),
            "{mode}"
        );
    }
}

/// The journal mode of the file at `path`, read on a connection of its own.
fn journal_mode(path: &TempPath) -> String {
    Connection::open(&path.0)
        .expect("the file")
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("the journal mode")
}

// A refused open changes nothing in the file: WAL mode, which `SQLite`
// writes into the file at once and no rollback undoes, is set only once
// the database is accepted (slice SQ3's cold review, finding 1).
#[test]
fn given_a_refused_open_then_the_file_keeps_its_journal_mode() {
    let refusals = [
        "CREATE TABLE schema_version (only INTEGER PRIMARY KEY, version INTEGER); \
         INSERT INTO schema_version VALUES (1, 2)",
        "CREATE TABLE sequence_counter (only INTEGER PRIMARY KEY, last_seq INTEGER)",
        "CREATE TABLE sequence_counter (only INTEGER PRIMARY KEY, last_seq INTEGER, seed INTEGER); \
         INSERT INTO sequence_counter VALUES (1, 7, 7)",
    ];
    for tables in refusals {
        let path = TempPath::new("refused-journal");
        Connection::open(&path.0)
            .expect("the file")
            .execute_batch(tables)
            .expect("created");

        let refused = crate::OpenOptions::new().seeded_after(seq(3)).open(&path.0);

        assert!(refused.is_err(), "{tables}");
        assert_eq!(journal_mode(&path), "delete", "{tables}");
    }
}

// `SQLite` answers `PRAGMA journal_mode = WAL` with the mode it keeps and
// raises no error when it cannot change it: a database in memory, named
// as a path, keeps `memory`, and the open refuses it.
#[test]
fn given_a_path_that_names_a_database_in_memory_when_opened_then_the_journal_mode_is_refused() {
    let refused = SqliteStore::open(":memory:");

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the journal mode is memory, not wal".to_owned()
        })
    );
}
