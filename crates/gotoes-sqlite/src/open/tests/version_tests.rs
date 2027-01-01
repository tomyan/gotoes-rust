//! The schema version an open writes and checks (`MAPPING.md`, Area O,
//! "Schema version"): version 1 written to a new database and to one made
//! before the version was kept, and every other version refused with
//! nothing changed. Not in Go, which has no `SQLite` store.

use rusqlite::{Connection, OptionalExtension};

use super::temp_path::TempPath;
use crate::fixture_tests::{Blocking, quote, seq};
use crate::{OpenError, OpenOptions, SqliteStore, UnusableDatabase};

/// The version row of the file at `path`, `None` when it has none or the
/// table is missing.
fn stored_version(path: &TempPath) -> Option<i64> {
    let raw = Connection::open(&path.0).expect("the file");
    let table: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .expect("a count");
    if table == 0 {
        return None;
    }
    raw.query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .optional()
        .expect("a version")
}

/// A file holding one event, whose version row is changed by `change`.
fn changed(name: &str, change: &str) -> TempPath {
    let path = TempPath::new(name);
    let store = SqliteStore::open(&path.0).expect("a new file");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    drop(store);
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch(change).expect("changed");
    path
}

#[test]
fn given_a_new_file_when_opened_then_version_1_is_written() {
    let path = TempPath::new("version-new");

    drop(SqliteStore::open(&path.0).expect("a new file"));

    assert_eq!(stored_version(&path), Some(1));
}

#[test]
fn given_a_file_made_before_the_version_was_kept_when_opened_then_it_is_version_1() {
    let path = changed("version-none", "DROP TABLE schema_version");

    let store = SqliteStore::open(&path.0).expect("the file again");

    assert_eq!(stored_version(&path), Some(1));
    assert_eq!(store.add_event_now(quote("quote-2", "swift")), Ok(seq(2)));
}

#[test]
fn given_a_file_of_version_1_when_opened_again_then_it_is_taken() {
    let path = changed("version-1", "SELECT 1");

    let store = SqliteStore::open(&path.0).expect("the file again");

    assert_eq!(stored_version(&path), Some(1));
    assert_eq!(store.add_event_now(quote("quote-2", "swift")), Ok(seq(2)));
}

/// The versions an open refuses, the change that writes each, and the
/// refusal.
fn refused_versions() -> [(&'static str, OpenError); 5] {
    let unknown = |found| OpenError::Unusable(UnusableDatabase::UnknownSchemaVersion { found });
    [
        ("UPDATE schema_version SET version = 2", unknown(2)),
        (
            "UPDATE schema_version SET version = 9223372036854775807",
            unknown(i64::MAX),
        ),
        ("UPDATE schema_version SET version = 0", unknown(0)),
        ("UPDATE schema_version SET version = -1", unknown(-1)),
        (
            "UPDATE schema_version SET version = 'one'",
            OpenError::Storage {
                detail: "Invalid column type Text at index: 0, name: version".to_owned(),
            },
        ),
    ]
}

#[test]
fn given_a_version_other_than_1_when_opened_then_it_is_refused() {
    for (change, refusal) in refused_versions() {
        let path = changed("version-refused", change);

        let refused = SqliteStore::open(&path.0);

        assert_eq!(refused.err(), Some(refusal), "{change}");
    }
}

// The version is read before the tables' columns are checked, so that a
// database of a later version whose tables differ is refused for its
// version (slice DO2's cold review, finding 2).
#[test]
fn given_a_later_version_whose_tables_lack_a_column_when_opened_then_its_version_is_refused() {
    let path = changed(
        "version-columns",
        "UPDATE schema_version SET version = 2; ALTER TABLE events DROP COLUMN expires_offset",
    );

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Unusable(
            UnusableDatabase::UnknownSchemaVersion { found: 2 }
        ))
    );
}

// The tables' columns are checked before the counter, so that a database
// whose tables lack a column is refused for that column, not for its
// counter (slice DO2's adversary review, round 2, N8b).
#[test]
fn given_no_counter_and_a_missing_column_when_opened_then_the_column_is_refused() {
    let path = changed(
        "version-counter",
        "DELETE FROM sequence_counter; ALTER TABLE events DROP COLUMN expires_offset",
    );

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Unusable(UnusableDatabase::MissingColumn {
            table: "events",
            column: "expires_offset"
        }))
    );
}

#[test]
fn given_a_refused_version_when_opened_then_nothing_is_changed() {
    let path = changed(
        "version-unchanged",
        "UPDATE schema_version SET version = 2; DROP TABLE sequence_counter; \
         DROP INDEX events_by_expiry",
    );

    let refused = SqliteStore::open(&path.0);

    assert!(refused.is_err());
    let raw = Connection::open(&path.0).expect("the file");
    let made: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE name IN ('sequence_counter', 'events_by_expiry')",
            [],
            |row| row.get(0),
        )
        .expect("a count");
    assert_eq!(made, 0, "the refused open made a table or an index");
    assert_eq!(stored_version(&path), Some(2));
}

#[test]
fn given_a_seed_refused_on_a_file_without_a_version_then_no_version_is_written() {
    let path = changed("version-seed", "DROP TABLE schema_version");

    let refused = OpenOptions::new().seeded_after(seq(3)).open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::SeedMismatch {
            seed: seq(3),
            stored: None
        })
    );
    assert_eq!(stored_version(&path), None);
}
