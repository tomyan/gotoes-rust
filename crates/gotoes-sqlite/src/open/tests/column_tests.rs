//! The open's check of the tables' columns, read with `PRAGMA table_info`
//! (slice SQ3; `MAPPING.md`, Area Q, the `seeded_after` and
//! `UnusableDatabase` rows). Not in Go, which has no `SQLite` store.

use rusqlite::Connection;

use super::temp_path::TempPath;
use crate::fixture_tests::{Blocking, quote, seq};
use crate::{OpenError, SqliteStore, UnusableDatabase};

/// The tables of slice SQ1's store, as its `sql.rs` created them (commit
/// 602ce287): the metadata as JSON, with none of its columns.
const SQ1_TABLES: &str = "
CREATE TABLE IF NOT EXISTS events (
    seq            INTEGER PRIMARY KEY,
    owner          TEXT NOT NULL,
    namespace      TEXT NOT NULL,
    aggregate_type TEXT NOT NULL,
    aggregate_id   TEXT NOT NULL,
    id             TEXT NOT NULL,
    schema_type    TEXT NOT NULL,
    has_expiry     INTEGER NOT NULL,
    metadata       TEXT NOT NULL,
    data           TEXT NOT NULL,
    UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)
);
CREATE TABLE IF NOT EXISTS sequence_counter (
    only     INTEGER PRIMARY KEY CHECK (only = 1),
    last_seq INTEGER NOT NULL,
    seed     INTEGER
);
INSERT INTO sequence_counter (only, last_seq, seed) VALUES (1, 1, NULL);
INSERT INTO events VALUES (1, '', 'quotes', 'delivery', 'delivery-1', 'quote-1',
    'quote_received_v1', 0, '{}', '{\"carrier\":\"acme\"}');
";

/// A file holding `sql`'s tables and rows.
fn file_of(name: &str, sql: &str) -> TempPath {
    let path = TempPath::new(name);
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch(sql).expect("created");
    path
}

#[test]
fn given_a_file_of_slice_sq1_s_store_when_opened_then_its_first_missing_column_is_named() {
    let path = file_of("sq1", SQ1_TABLES);

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Unusable(UnusableDatabase::MissingColumn {
            table: "events",
            column: "created_seconds"
        }))
    );
    let raw = Connection::open(&path.0).expect("the file");
    let versions: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .expect("a count");
    assert_eq!(versions, 0, "the refused open created the version table");
}

#[test]
fn given_a_version_table_without_a_column_when_opened_then_it_is_refused() {
    let cases = [
        ("CREATE TABLE schema_version (version INTEGER)", "only"),
        (
            "CREATE TABLE schema_version (only INTEGER PRIMARY KEY)",
            "version",
        ),
        ("CREATE TABLE schema_version (kept INTEGER)", "only"),
    ];
    for (table, missing) in cases {
        let path = file_of("version-column", table);

        let refused = SqliteStore::open(&path.0);

        assert_eq!(
            refused.err(),
            Some(OpenError::Unusable(UnusableDatabase::MissingColumn {
                table: "schema_version",
                column: missing
            })),
            "{table}"
        );
    }
}

#[test]
fn given_two_missing_columns_when_opened_then_the_first_in_the_store_s_order_is_named() {
    let path = file_of(
        "two-missing",
        "CREATE TABLE sequence_counter (seed INTEGER, only INTEGER PRIMARY KEY)",
    );

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Unusable(UnusableDatabase::MissingColumn {
            table: "sequence_counter",
            column: "last_seq"
        }))
    );
}

// SQLite matches a column's name without regard to ASCII case, so a
// column written in capitals is the store's column.
#[test]
fn given_columns_named_in_capitals_and_a_column_beside_when_opened_then_it_is_taken() {
    let path = file_of(
        "capitals",
        "CREATE TABLE sequence_counter (ONLY INTEGER PRIMARY KEY CHECK (ONLY = 1), \
         Last_Seq INTEGER NOT NULL, SEED INTEGER, carrier TEXT)",
    );

    let store = SqliteStore::open(&path.0).expect("the file is taken");

    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}
