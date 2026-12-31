//! Every SQL statement the store runs, and the conversion of a row to an
//! [`Event`]. Nothing else in the library code names a table or a column;
//! the tests do. Each statement's text is a constant for its shape, with
//! bound parameters, and rows are handed back through an iterator, so that
//! a Durable Object adapter can run the same statements through
//! `SqlStorage::exec`, which has neither prepared statements nor `BEGIN`
//! (`docs/research/2026-12-26-sqlite-store.md` on the branch
//! `spike-sqlite`, "Where rusqlite and the Durable Object `SqlStorage` API
//! differ").
//!
//! The events are in one table whose `seq` is the row id, each field of
//! the metadata in columns of its own (`row`), so that it reads back
//! exactly as appended. The highest
//! sequence given is kept in a one-row table, `sequence_counter`, read and
//! moved in the transaction that inserts the events it numbers, so that
//! sequences are given in order with no gap, and erasing the newest event
//! does not give its sequence again, as `max(seq) + 1` would. The row also
//! keeps the seed the database was created with (founder decision 97).
//!
//! A read selects its rows in SQL (`select`): the filters, the bounds of
//! its sequences and creation times, and the expiry check are conditions
//! of its statements, written as the rules of `gotoes::query_rules` are,
//! which the callers apply again to the rows returned.

use std::fmt::Display;

use gotoes::{EraseScope, Event, EventKey, Seq};
use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;

mod merge;
mod read;
mod row;
mod select;

#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod select_tests;

pub(crate) use read::{Candidates, Conditions, boundary, due, event, newest, oldest};

/// The tables, each created when it is missing. A time is three integers:
/// seconds since 1970-01-01 00:00 UTC, the nanoseconds of the second, and
/// the offset from UTC in seconds, each well inside 2^53 for every time
/// `time::OffsetDateTime` holds. `erasure` is 1 when the metadata has an
/// erasure, with or without a time.
const CREATE_TABLES: &str = "
CREATE TABLE IF NOT EXISTS events (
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
);
CREATE TABLE IF NOT EXISTS sequence_counter (
    only     INTEGER PRIMARY KEY CHECK (only = 1),
    last_seq INTEGER NOT NULL,
    seed     INTEGER
);
";

/// The indexes, each created when it is missing. Each ends with the row
/// id, `seq`, so a read of one aggregate ID or one schema type finds its
/// rows in sequence order; `select` says which a statement uses. The
/// expiry index serves the erasure of expired events.
const CREATE_INDEXES: &str = "
CREATE INDEX IF NOT EXISTS events_by_aggregate_id ON events (aggregate_id);
CREATE INDEX IF NOT EXISTS events_by_schema_type ON events (schema_type);
CREATE INDEX IF NOT EXISTS events_by_expiry ON events (expires_seconds, expires_nanos)
    WHERE expires_seconds IS NOT NULL;
";

/// A read of every column the store uses of the events table, which fails
/// to prepare when one is missing.
const EVENT_COLUMNS: &str = "SELECT seq, owner, namespace, aggregate_type, aggregate_id, id, \
     schema_type, created_seconds, created_nanos, created_offset, erasure, expires_seconds, \
     expires_nanos, expires_offset, actor, agent, data FROM events LIMIT 0";

/// The counter's row: the highest sequence given and the seed.
const COUNTER: &str = "SELECT last_seq, seed FROM sequence_counter WHERE only = 1";

const BY_KEY: &str = "SELECT schema_type, data, seq FROM events
     WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3 AND aggregate_id = ?4 AND id = ?5";
const INSERT: &str = "INSERT INTO events (seq, owner, namespace, aggregate_type, aggregate_id, \
     id, schema_type, created_seconds, created_nanos, created_offset, erasure, expires_seconds, \
     expires_nanos, expires_offset, actor, agent, data) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)";
const INSERT_COUNTER: &str =
    "INSERT INTO sequence_counter (only, last_seq, seed) VALUES (1, ?1, ?2)";
const MOVE_COUNTER: &str = "UPDATE sequence_counter SET last_seq = ?1 WHERE only = 1";
const HOLDS_EVENTS: &str = "SELECT EXISTS (SELECT 1 FROM events)";
const DELETE_AGGREGATE: &str = "DELETE FROM events
     WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3 AND aggregate_id = ?4";
const DELETE_SEQ: &str = "DELETE FROM events WHERE seq = ?1";

/// The counter's row as stored: the highest sequence given, 0 before the
/// first, and the seed, `None` for a database created without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counter {
    pub(crate) last: i64,
    pub(crate) seed: Option<i64>,
}

/// A failure of `SQLite`, or of a row read back, as the store's error.
pub(crate) fn storage(error: impl Display) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}

/// Creates the tables where they are missing, checks that each has every
/// column the store uses, and creates the indexes where they are missing.
pub(crate) fn create_tables(connection: &Connection) -> Result<(), Error> {
    connection.execute_batch(CREATE_TABLES).map_err(storage)?;
    connection.prepare(EVENT_COLUMNS).map_err(storage)?;
    connection.prepare(COUNTER).map_err(storage)?;
    connection.execute_batch(CREATE_INDEXES).map_err(storage)?;
    Ok(())
}

/// The counter's row, or `None` when the database has none.
/// A counter whose highest sequence is below 0, whose seed is below 1, or
/// whose highest sequence is below its seed is one the store did not
/// write, and is refused: the store writes the seed as the highest
/// sequence and only moves the highest sequence up.
pub(crate) fn counter(connection: &Connection) -> Result<Option<Counter>, Error> {
    let counter = connection
        .query_row(COUNTER, [], |row| {
            Ok(Counter {
                last: row.get(0)?,
                seed: row.get(1)?,
            })
        })
        .optional()
        .map_err(storage)?;
    match counter {
        Some(Counter { last, .. }) if last < 0 => Err(storage(format!(
            "the sequence counter holds {last}, below 0"
        ))),
        Some(Counter {
            seed: Some(seed), ..
        }) if seed < 1 => Err(storage(format!(
            "the sequence counter's seed is {seed}, below 1"
        ))),
        Some(Counter {
            last,
            seed: Some(seed),
        }) if seed > last => Err(storage(format!(
            "the sequence counter holds {last}, below its seed {seed}"
        ))),
        counter => Ok(counter),
    }
}

/// Writes the counter's row of a new database: `seed` given, or 0.
pub(crate) fn insert_counter(connection: &Connection, seed: Option<Seq>) -> Result<(), Error> {
    connection
        .execute(
            INSERT_COUNTER,
            params![seed.map_or(0, Seq::get), seed.map(Seq::get)],
        )
        .map_err(storage)?;
    Ok(())
}

/// Whether the events table holds a row.
pub(crate) fn holds_events(connection: &Connection) -> Result<bool, Error> {
    connection
        .query_row(HOLDS_EVENTS, [], |row| row.get(0))
        .map_err(storage)
}

/// The highest sequence given, erased events and the seed included; `None`
/// before the first, in a database created without a seed. The counter
/// holds the highest, not the next, so that `i64::MAX` can be given and
/// then refused as exhausted.
pub(crate) fn highest(connection: &Connection) -> Result<Option<Seq>, Error> {
    let counter = counter(connection)?.ok_or_else(|| storage("the sequence counter is missing"))?;
    Ok(Seq::try_from(counter.last).ok())
}

/// The stored event with `key`: its schema type, data and sequence.
pub(crate) fn stored_by_key(
    connection: &Connection,
    key: &EventKey,
) -> Result<Option<(String, String, i64)>, Error> {
    let keys = params![
        key.owner,
        key.namespace,
        key.aggregate_type,
        key.aggregate_id,
        key.id
    ];
    connection
        .query_row(BY_KEY, keys, |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
        .map_err(storage)
}

/// Inserts `events` and moves the counter to the last of them. The caller
/// holds a transaction, so the rows and the counter are committed together
/// or not at all.
pub(crate) fn insert(connection: &Connection, events: &[Event]) -> Result<(), Error> {
    for event in events {
        let row = row::Written::of(event);
        connection
            .execute(INSERT, row.parameters().as_slice())
            .map_err(storage)?;
    }
    if let Some(last) = events.last() {
        let last = params![last.metadata.seq.get()];
        connection.execute(MOVE_COUNTER, last).map_err(storage)?;
    }
    Ok(())
}

/// Deletes every event of exactly the aggregate `scope` names and returns
/// how many.
pub(crate) fn delete_aggregate(connection: &Connection, scope: &EraseScope) -> Result<u64, Error> {
    let aggregate = params![
        scope.owner(),
        scope.namespace(),
        scope.aggregate_type(),
        scope.aggregate_id()
    ];
    let deleted = connection
        .execute(DELETE_AGGREGATE, aggregate)
        .map_err(storage)?;
    Ok(u64::try_from(deleted).unwrap_or(u64::MAX))
}

/// Deletes the event with sequence `seq`.
pub(crate) fn delete(connection: &Connection, seq: Seq) -> Result<(), Error> {
    connection
        .execute(DELETE_SEQ, params![seq.get()])
        .map_err(storage)?;
    Ok(())
}
