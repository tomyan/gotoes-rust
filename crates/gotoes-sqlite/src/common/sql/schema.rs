//! The schema: the tables and indexes, the schema version, and the
//! sequence counter, as an open makes and checks them.

use gotoes::Seq;

use super::{one_row, storage};
use crate::common::database::{Columns, Database, Value};
use crate::{Error, UnusableDatabase};

/// The schema version this code writes and reads. Version 1 is the schema
/// of slice SQ2: the tables below. A database whose tables exist and that
/// has no version row was made by a store of version 1 before the row was
/// kept, and is given it.
pub(crate) const SCHEMA_VERSION: i64 = 1;

/// The tables, each created when it is missing, one statement each. A time
/// is three integers: seconds since 1970-01-01 00:00 UTC, the nanoseconds
/// of the second, and the offset from UTC in seconds, each well inside
/// 2^53 for every time `time::OffsetDateTime` holds. `erasure` is 1 when the
/// metadata has an erasure, with or without a time.
const CREATE_TABLES: [&str; 3] = [
    concat!(
        "CREATE TABLE IF NOT EXISTS ",
        table!(events),
        " (
    seq             INTEGER PRIMARY KEY,
    owner           TEXT NOT NULL,
    namespace       TEXT NOT NULL,
    aggregate_type  TEXT NOT NULL,
    aggregate_id    TEXT NOT NULL,
    id              TEXT NOT NULL,
    schema_type     TEXT NOT NULL,
    created_seconds INTEGER NOT NULL,
    created_nanos   INTEGER NOT NULL,
    created_offset  INTEGER NOT NULL,
    erasure         INTEGER NOT NULL,
    expires_seconds INTEGER,
    expires_nanos   INTEGER,
    expires_offset  INTEGER,
    actor           TEXT NOT NULL,
    agent           TEXT,
    data            TEXT NOT NULL,
    UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)
)"
    ),
    concat!(
        "CREATE TABLE IF NOT EXISTS ",
        table!(sequence_counter),
        " (
    only     INTEGER PRIMARY KEY CHECK (only = 1),
    last_seq INTEGER NOT NULL,
    seed     INTEGER
)"
    ),
    concat!(
        "CREATE TABLE IF NOT EXISTS ",
        table!(schema_version),
        " (
    only    INTEGER PRIMARY KEY CHECK (only = 1),
    version INTEGER NOT NULL
)"
    ),
];

/// The indexes, each created when it is missing. Each ends with the row
/// id, `seq`, so a read of one aggregate ID or one schema type finds its
/// rows in sequence order; `select` says which a statement uses. The
/// expiry index serves the erasure of expired events.
const CREATE_INDEXES: [&str; 3] = [
    concat!(
        "CREATE INDEX IF NOT EXISTS ",
        table!(events_by_aggregate_id),
        " ON ",
        table!(events),
        " (aggregate_id)"
    ),
    concat!(
        "CREATE INDEX IF NOT EXISTS ",
        table!(events_by_schema_type),
        " ON ",
        table!(events),
        " (schema_type)"
    ),
    concat!(
        "CREATE INDEX IF NOT EXISTS ",
        table!(events_by_expiry),
        " ON ",
        table!(events),
        " (expires_seconds, expires_nanos)
    WHERE expires_seconds IS NOT NULL"
    ),
];

/// The columns of each of the store's tables, as `PRAGMA table_info`
/// lists them: one row per column, its position and then its name.
const EVENTS_INFO: &str = concat!("PRAGMA table_info(", table!(events), ")");
const COUNTER_INFO: &str = concat!("PRAGMA table_info(", table!(sequence_counter), ")");
const VERSION_INFO: &str = concat!("PRAGMA table_info(", table!(schema_version), ")");

/// The columns the store uses of the counter and version tables, in the
/// order the tables are created with.
const COUNTER_COLUMNS: [&str; 3] = ["only", "last_seq", "seed"];
const VERSION_COLUMNS: [&str; 2] = ["only", "version"];

/// The counter's row: the highest sequence given and the seed.
const COUNTER: &str = concat!(
    "SELECT last_seq, seed FROM ",
    table!(sequence_counter),
    " WHERE only = 1"
);

const VERSION: &str = concat!(
    "SELECT version FROM ",
    table!(schema_version),
    " WHERE only = 1"
);
const INSERT_VERSION: &str = concat!(
    "INSERT INTO ",
    table!(schema_version),
    " (only, version) VALUES (1, ?1)"
);
const INSERT_COUNTER: &str = concat!(
    "INSERT INTO ",
    table!(sequence_counter),
    " (only, last_seq, seed) VALUES (1, ?1, ?2)"
);
const HOLDS_EVENTS: &str = concat!("SELECT EXISTS (SELECT 1 FROM ", table!(events), ")");

/// The counter's row as stored: the highest sequence given, 0 before the
/// first, and the seed, `None` for a database created without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counter {
    pub(crate) last: i64,
    pub(crate) seed: Option<i64>,
}

/// Creates the tables where they are missing.
pub(crate) fn create_tables<D: Database + ?Sized>(database: &D) -> Result<(), Error> {
    for table in CREATE_TABLES {
        database.execute(table, &[])?;
    }
    Ok(())
}

/// Checks that the version table has every column the store uses. The
/// open runs it before it reads the version.
pub(crate) fn check_version_table<D: Database + ?Sized>(database: &D) -> Result<(), Error> {
    check_columns(
        database,
        VERSION_INFO,
        table!(schema_version),
        VERSION_COLUMNS,
    )
}

/// Checks that the events and counter tables have every column the store
/// uses, and creates the indexes where they are missing. The open runs it
/// after the schema version is checked, so that a database of a later
/// version is refused for its version, not for a column it lacks.
pub(crate) fn check_tables<D: Database + ?Sized>(database: &D) -> Result<(), Error> {
    let events = event_columns!().split(',').map(str::trim);
    check_columns(database, EVENTS_INFO, table!(events), events)?;
    check_columns(
        database,
        COUNTER_INFO,
        table!(sequence_counter),
        COUNTER_COLUMNS,
    )?;
    for index in CREATE_INDEXES {
        database.execute(index, &[])?;
    }
    Ok(())
}

/// [`UnusableDatabase::MissingColumn`] for the first of `columns` that
/// `table_info`, the table's `PRAGMA table_info`, does not list. A
/// column's name is matched without regard to ASCII case, as `SQLite`
/// matches it; other columns beside are taken.
fn check_columns<D: Database + ?Sized>(
    database: &D,
    table_info: &str,
    table: &'static str,
    columns: impl IntoIterator<Item = &'static str>,
) -> Result<(), Error> {
    let mut listed = Vec::new();
    for row in database.query(table_info, &[])? {
        let mut row = Columns::new(row);
        row.integer()?;
        listed.push(row.text()?);
    }
    let missing = columns
        .into_iter()
        .find(|column| !listed.iter().any(|name| name.eq_ignore_ascii_case(column)));
    match missing {
        Some(column) => Err(Error::Unusable(UnusableDatabase::MissingColumn {
            table,
            column,
        })),
        None => Ok(()),
    }
}

/// The schema version the database records, or `None` when it has no row.
pub(crate) fn version<D: Database + ?Sized>(database: &D) -> Result<Option<i64>, Error> {
    one_row(database, VERSION, &[])?
        .map(|mut row| row.integer())
        .transpose()
}

/// Records [`SCHEMA_VERSION`] as the database's version.
pub(crate) fn insert_version<D: Database + ?Sized>(database: &D) -> Result<(), Error> {
    database.execute(INSERT_VERSION, &[Value::Integer(SCHEMA_VERSION)])
}

/// The counter's row, or `None` when the database has none.
///
/// A counter whose highest sequence is below 0, whose seed is below 1, or
/// whose highest sequence is below its seed is one the store did not
/// write, and is refused as [`Error::Unusable`]: the store writes the seed as the highest
/// sequence and only moves the highest sequence up.
pub(crate) fn counter<D: Database + ?Sized>(database: &D) -> Result<Option<Counter>, Error> {
    let counter = match one_row(database, COUNTER, &[])? {
        Some(mut row) => Some(Counter {
            last: row.integer()?,
            seed: row.optional_integer()?,
        }),
        None => None,
    };
    match counter {
        Some(Counter { last, .. }) if last < 0 => {
            Err(Error::Unusable(UnusableDatabase::CounterBelowZero { last }))
        }
        Some(Counter {
            seed: Some(seed), ..
        }) if seed < 1 => Err(Error::Unusable(UnusableDatabase::SeedBelowOne { seed })),
        Some(Counter {
            last,
            seed: Some(seed),
        }) if seed > last => Err(Error::Unusable(UnusableDatabase::CounterBelowSeed {
            last,
            seed,
        })),
        counter => Ok(counter),
    }
}

/// Writes the counter's row of a new database: `seed` given, or 0.
pub(crate) fn insert_counter<D: Database + ?Sized>(
    database: &D,
    seed: Option<Seq>,
) -> Result<(), Error> {
    let last = Value::Integer(seed.map_or(0, Seq::get));
    let seed = seed.map_or(Value::Null, |seed| Value::Integer(seed.get()));
    database.execute(INSERT_COUNTER, &[last, seed])
}

/// Whether the events table holds a row.
pub(crate) fn holds_events<D: Database + ?Sized>(database: &D) -> Result<bool, Error> {
    one_row(database, HOLDS_EVENTS, &[])?
        .ok_or_else(|| storage("EXISTS gave no row"))?
        .boolean()
}

/// The highest sequence given, erased events and the seed included; `None`
/// before the first, in a database created without a seed. The counter
/// holds the highest, not the next, so that the store's last sequence can
/// be given and then refused as exhausted.
pub(crate) fn highest<D: Database + ?Sized>(database: &D) -> Result<Option<Seq>, Error> {
    let counter = counter(database)?.ok_or(Error::Unusable(UnusableDatabase::NoCounter))?;
    Ok(Seq::try_from(counter.last).ok())
}
