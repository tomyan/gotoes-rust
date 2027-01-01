//! Every SQL statement the store runs, and the conversion of a row to an
//! [`Event`]. Nothing else in the library code names a table or a column,
//! apart from the Durable Object store's query of the earliest expiry
//! (`EARLIEST_EXPIRY` in `gotoes-durableobject/src/store.rs`), which the
//! `SQLite` store does not run and so cannot be here; the tests do. Each
//! statement's text is a constant for its shape, with bound parameters,
//! run on a [`Database`], so that the `SQLite` store and the Durable Object
//! store run the same statements.
//!
//! The events are in one table whose `seq` is the row id, each field of
//! the metadata in columns of its own (`row`), so that it reads back
//! exactly as appended. The highest sequence given is kept in a one-row
//! table, `sequence_counter`, read and moved in the transaction that
//! inserts the events it numbers, so that sequences are given in order
//! with no gap, and erasing the newest event does not give its sequence
//! again, as `max(seq) + 1` would. The row also keeps the seed the
//! database was created with (founder decision 97).
//!
//! A read selects its rows in SQL (`select`): the filters, the bounds of
//! its sequences and creation times, and the expiry check are conditions
//! of its statements, written as the rules of `gotoes::query_rules` are,
//! which the callers apply again to the rows returned.

use std::fmt::Display;

use gotoes::{EraseScope, Event, EventKey, Seq};

use super::database::{Columns, Database, Value};
use crate::Error;

mod merge;
pub(crate) mod read;
pub(crate) mod row;
mod schema;
pub(crate) mod select;

pub(crate) use read::{Candidates, Conditions, accepted, boundary, due, event, newest, oldest};
pub(crate) use schema::{
    SCHEMA_VERSION, check_tables, check_version_table, counter, create_tables, highest,
    holds_events, insert_counter, insert_version, version,
};

const BY_KEY: &str = concat!(
    "SELECT schema_type, data, seq FROM ",
    table!(events),
    "
     WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3 AND aggregate_id = ?4 AND id = ?5"
);
const INSERT: &str = concat!(
    "INSERT INTO ",
    table!(events),
    " (",
    event_columns!(),
    ") ",
    "VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
);
const MOVE_COUNTER: &str = concat!(
    "UPDATE ",
    table!(sequence_counter),
    " SET last_seq = ?1 WHERE only = 1"
);
const DELETE_AGGREGATE: &str = concat!(
    "DELETE FROM ",
    table!(events),
    "
     WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3 AND aggregate_id = ?4
     RETURNING seq"
);
const DELETE_SEQ: &str = concat!("DELETE FROM ", table!(events), " WHERE seq = ?1");

/// The events table's name, for the reads built at run time.
pub(crate) const EVENTS: &str = table!(events);

/// A failure of the database, or of a row read back, as the store's error.
pub(crate) fn storage(error: impl Display) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}

/// The only row of `sql`'s answer, or `None` when it has none.
pub(super) fn one_row<D: Database + ?Sized>(
    database: &D,
    sql: &str,
    parameters: &[Value],
) -> Result<Option<Columns>, Error> {
    Ok(database
        .query(sql, parameters)?
        .into_iter()
        .next()
        .map(Columns::new))
}

/// The stored event with `key`: its schema type, data and sequence.
pub(crate) fn stored_by_key<D: Database + ?Sized>(
    database: &D,
    key: &EventKey,
) -> Result<Option<(String, String, i64)>, Error> {
    let keys = [
        Value::from(key.owner.as_str()),
        Value::from(key.namespace.as_str()),
        Value::from(key.aggregate_type.as_str()),
        Value::from(key.aggregate_id.as_str()),
        Value::from(key.id.as_str()),
    ];
    match one_row(database, BY_KEY, &keys)? {
        Some(mut row) => Ok(Some((row.text()?, row.text()?, row.integer()?))),
        None => Ok(None),
    }
}

/// Inserts `events` and moves the counter to the last of them. The caller
/// holds a transaction, so the rows and the counter are committed together
/// or not at all.
pub(crate) fn insert<D: Database + ?Sized>(database: &D, events: &[Event]) -> Result<(), Error> {
    for event in events {
        database.execute(INSERT, &row::written(event))?;
    }
    if let Some(last) = events.last() {
        let last = [Value::Integer(last.metadata.seq.get())];
        database.execute(MOVE_COUNTER, &last)?;
    }
    Ok(())
}

/// Deletes every event of exactly the aggregate `scope` names and returns
/// how many.
pub(crate) fn delete_aggregate<D: Database + ?Sized>(
    database: &D,
    scope: &EraseScope,
) -> Result<u64, Error> {
    let aggregate = [
        Value::from(scope.owner()),
        Value::from(scope.namespace()),
        Value::from(scope.aggregate_type()),
        Value::from(scope.aggregate_id()),
    ];
    let deleted = database.query(DELETE_AGGREGATE, &aggregate)?;
    Ok(u64::try_from(deleted.len()).unwrap_or(u64::MAX))
}

/// Deletes the event with sequence `seq`.
pub(crate) fn delete<D: Database + ?Sized>(database: &D, seq: Seq) -> Result<(), Error> {
    database.execute(DELETE_SEQ, &[Value::Integer(seq.get())])
}
