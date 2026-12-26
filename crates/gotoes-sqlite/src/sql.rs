//! Every SQL statement the store runs, and the conversion of a row to an
//! [`Event`]. Nothing else in the crate names a table or a column, so that
//! a Durable Object adapter could run the same statements through
//! `SqlStorage::exec` (`docs/research/2026-12-26-sqlite-store.md`).
//!
//! The events are in one table whose `seq` is the row id. The highest
//! sequence given is kept in a one-row table, `sequence_counter`, read and
//! updated in the transaction that inserts the events it numbers: the
//! sequences are given in order with no gap, and erasing the newest event
//! does not give its sequence again, as `max(seq) + 1` would.

use gotoes::{EraseScope, Event, EventKey, EventMetadata, Seq};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::value::RawValue;

use crate::Error;

/// The tables and the counter's one row. Each statement is idempotent, so
/// opening a database the store wrote before keeps its events.
const SCHEMA: &str = "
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
    last_seq INTEGER NOT NULL
);
INSERT OR IGNORE INTO sequence_counter (only, last_seq) VALUES (1, 0);
";

/// The columns an event is read from, in the order [`event_of`] reads.
const EVENT_COLUMNS: &str = "metadata, data";

/// Creates the tables and the counter's row where they are missing.
pub(crate) fn create_schema(connection: &Connection) -> Result<(), Error> {
    connection.execute_batch(SCHEMA)?;
    Ok(())
}

/// The highest sequence given, erased events included; `None` before the
/// first append. The counter holds the highest, not the next, so that
/// `i64::MAX` can be given and then refused as exhausted.
pub(crate) fn highest(connection: &Connection) -> Result<Option<Seq>, Error> {
    let last: i64 = connection.query_row(
        "SELECT last_seq FROM sequence_counter WHERE only = 1",
        [],
        |row| row.get(0),
    )?;
    Ok(Seq::try_from(last).ok())
}

/// The stored event with `key`: its schema type, data and sequence.
pub(crate) fn stored_by_key(
    connection: &Connection,
    key: &EventKey,
) -> Result<Option<(String, String, Seq)>, Error> {
    let row = connection
        .query_row(
            "SELECT schema_type, data, seq FROM events
             WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3
               AND aggregate_id = ?4 AND id = ?5",
            params![
                key.owner,
                key.namespace,
                key.aggregate_type,
                key.aggregate_id,
                key.id
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    Ok(row.and_then(|(schema_type, data, seq)| {
        Seq::try_from(seq).ok().map(|seq| (schema_type, data, seq))
    }))
}

/// Inserts `events`, whose sequences run on from the counter, and moves
/// the counter past the last of them. The caller holds a transaction, so
/// the rows and the counter are committed together or not at all.
pub(crate) fn insert(connection: &Connection, events: &[Event]) -> Result<(), Error> {
    let mut statement = connection.prepare_cached(
        "INSERT INTO events (seq, owner, namespace, aggregate_type, aggregate_id, id,
                             schema_type, has_expiry, metadata, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    for event in events {
        let metadata = &event.metadata;
        let encoded = serde_json::to_string(metadata).map_err(|error| storage(&error))?;
        let has_expiry = metadata
            .erasure
            .as_ref()
            .is_some_and(|erasure| erasure.expires_at.is_some());
        statement.execute(params![
            metadata.seq.get(),
            metadata.owner,
            metadata.namespace,
            metadata.aggregate_type,
            metadata.aggregate_id,
            metadata.id,
            metadata.schema_type,
            has_expiry,
            encoded,
            event.data.get(),
        ])?;
    }
    if let Some(last) = events.last() {
        connection.execute(
            "UPDATE sequence_counter SET last_seq = ?1 WHERE only = 1",
            params![last.metadata.seq.get()],
        )?;
    }
    Ok(())
}

/// The stored event with sequence `seq`.
pub(crate) fn event(connection: &Connection, seq: Seq) -> Result<Option<Event>, Error> {
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events WHERE seq = ?1");
    let row = connection
        .query_row(&sql, params![seq.get()], |row| Ok(event_of(row)))
        .optional()?;
    row.transpose()
}

/// Every stored event, in sequence order.
pub(crate) fn all_events(connection: &Connection) -> Result<Vec<Event>, Error> {
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events ORDER BY seq");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query([])?;
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        events.push(event_of(row)?);
    }
    Ok(events)
}

/// The stored events from the `wanted`-th latest that `accepts` takes, in
/// sequence order: the rows are read from the newest back, and the read
/// stops at that event, or at the oldest row when fewer are taken.
pub(crate) fn latest_selected(
    connection: &Connection,
    accepts: impl Fn(&Event) -> bool,
    wanted: usize,
) -> Result<Vec<Event>, Error> {
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events ORDER BY seq DESC");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query([])?;
    let mut events = Vec::new();
    let mut taken = 0;
    while let Some(row) = rows.next()? {
        let event = event_of(row)?;
        let accepted = accepts(&event);
        events.push(event);
        if accepted {
            taken += 1;
            if taken == wanted {
                break;
            }
        }
    }
    events.reverse();
    Ok(events)
}

/// The first stored event after `after` that `accepts` takes, reading the
/// rows in sequence order and stopping at it.
pub(crate) fn first_after(
    connection: &Connection,
    after: Option<Seq>,
    accepts: impl Fn(&Event) -> bool,
) -> Result<Option<Event>, Error> {
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events WHERE seq > ?1 ORDER BY seq");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query(params![after.map_or(0, Seq::get)])?;
    while let Some(row) = rows.next()? {
        let event = event_of(row)?;
        if accepts(&event) {
            return Ok(Some(event));
        }
    }
    Ok(None)
}

/// Deletes every event of exactly the aggregate `scope` names and returns
/// how many.
pub(crate) fn delete_aggregate(connection: &Connection, scope: &EraseScope) -> Result<u64, Error> {
    let deleted = connection.execute(
        "DELETE FROM events
         WHERE owner = ?1 AND namespace = ?2 AND aggregate_type = ?3 AND aggregate_id = ?4",
        params![
            scope.owner(),
            scope.namespace(),
            scope.aggregate_type(),
            scope.aggregate_id()
        ],
    )?;
    Ok(u64::try_from(deleted).unwrap_or(u64::MAX))
}

/// Deletes every event with an expiry that `erased` takes, in one
/// transaction, and returns how many.
pub(crate) fn delete_expiring(
    connection: &mut Connection,
    erased: impl Fn(&Event) -> bool,
) -> Result<u64, Error> {
    let transaction = connection.transaction()?;
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events WHERE has_expiry = 1 ORDER BY seq");
    let mut doomed = Vec::new();
    {
        let mut statement = transaction.prepare_cached(&sql)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let event = event_of(row)?;
            if erased(&event) {
                doomed.push(event.metadata.seq.get());
            }
        }
        let mut delete = transaction.prepare_cached("DELETE FROM events WHERE seq = ?1")?;
        for seq in &doomed {
            delete.execute(params![seq])?;
        }
    }
    transaction.commit()?;
    Ok(u64::try_from(doomed.len()).unwrap_or(u64::MAX))
}

/// The event a row of [`EVENT_COLUMNS`] holds.
fn event_of(row: &Row<'_>) -> Result<Event, Error> {
    let metadata: String = row.get(0)?;
    let data: String = row.get(1)?;
    let metadata: EventMetadata =
        serde_json::from_str(&metadata).map_err(|error| storage(&error))?;
    let data = RawValue::from_string(data).map_err(|error| storage(&error))?;
    Ok(Event { metadata, data })
}

/// A failure to encode or decode a row, as a storage error.
fn storage(error: &serde_json::Error) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}
