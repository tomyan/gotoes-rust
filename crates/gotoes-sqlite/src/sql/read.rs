//! The reads of stored events: each runs a constant statement of the
//! parent module and hands its rows back decoded, through an iterator.

use gotoes::{Event, EventMetadata, Seq};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::value::RawValue;

use super::{BY_SEQ, EXPIRING, NEWEST_FIRST, OLDEST_AFTER, storage};
use crate::Error;

/// The stored event with sequence `seq`.
pub(crate) fn event(connection: &Connection, seq: Seq) -> Result<Option<Event>, Error> {
    let row: Option<(String, String)> = connection
        .query_row(BY_SEQ, params![seq.get()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()
        .map_err(storage)?;
    row.map(|(metadata, data)| decode(&metadata, data))
        .transpose()
}

/// `read` called with the stored events newest first, read lazily.
pub(crate) fn newest_first<T>(
    connection: &Connection,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    rows(connection, NEWEST_FIRST, &[], read)
}

/// `read` called with the stored events after `after` (every event for
/// `None`), in sequence order, read lazily.
pub(crate) fn oldest_after<T>(
    connection: &Connection,
    after: Option<Seq>,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    rows(
        connection,
        OLDEST_AFTER,
        &[&after.map_or(0, Seq::get)],
        read,
    )
}

/// `read` called with the stored events that have an expiry, in sequence
/// order, read lazily.
pub(crate) fn expiring<T>(
    connection: &Connection,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    rows(connection, EXPIRING, &[], read)
}

/// `read` called with the events the rows of `sql` hold.
fn rows<T>(
    connection: &Connection,
    sql: &str,
    parameters: &[&dyn rusqlite::ToSql],
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let mut statement = connection.prepare(sql).map_err(storage)?;
    let rows = statement
        .query_map(parameters, |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(storage)?;
    let mut events = rows.map(|row| {
        row.map_err(storage)
            .and_then(|(metadata, data)| decode(&metadata, data))
    });
    Ok(read(Events { rows: &mut events }))
}

/// Stored events read lazily from a statement's rows, each an event or the
/// failure to read or decode its row.
pub(crate) struct Events<'r> {
    rows: &'r mut dyn Iterator<Item = Result<Event, Error>>,
}

impl Iterator for Events<'_> {
    type Item = Result<Event, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        self.rows.next()
    }
}

/// The event a row holds: its metadata and its payload as JSON text.
fn decode(metadata: &str, data: String) -> Result<Event, Error> {
    let metadata: EventMetadata = serde_json::from_str(metadata).map_err(storage)?;
    let data = RawValue::from_string(data).map_err(storage)?;
    Ok(Event { metadata, data })
}
