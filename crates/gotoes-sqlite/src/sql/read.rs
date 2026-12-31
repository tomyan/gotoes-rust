//! The reads of stored events: each runs the statements of its shape
//! (`select`) and hands their rows back decoded, merged into one order,
//! through an iterator read lazily.

use gotoes::{Event, Filter, QueryOptions, Seq, Start};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use time::OffsetDateTime;

use super::merge::Merged;
use super::row::{self, COLUMNS};
use super::select::{Order, SchemaTypes, statements};
use super::storage;
use crate::Error;

/// What a query selects that a statement can say, apart from its start's
/// lower bound and the time: its filters, its `to_seq`, and the time a
/// `Time` start creates its events from.
#[derive(Debug, Clone)]
pub(crate) struct Conditions {
    pub(crate) filters: Vec<Filter>,
    pub(crate) to_seq: Option<Seq>,
    pub(crate) created_from: Option<OffsetDateTime>,
}

impl Conditions {
    /// The conditions of `filters` and `options`, whose time start is
    /// resolved.
    pub(crate) fn new(filters: Vec<Filter>, options: &QueryOptions) -> Self {
        let created_from = match options.start {
            Start::Time(from) => Some(from),
            _ => None,
        };
        Self {
            filters,
            to_seq: options.to_seq,
            created_from,
        }
    }
}

impl From<Vec<Filter>> for Conditions {
    /// The conditions of `filters` alone: what a snapshot reads.
    fn from(filters: Vec<Filter>) -> Self {
        Self {
            filters,
            to_seq: None,
            created_from: None,
        }
    }
}

/// The rows one read selects: those its conditions accept, after `after`
/// (every sequence for `None`), not expired at `now`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidates<'c> {
    pub(crate) conditions: &'c Conditions,
    pub(crate) after: Option<Seq>,
    pub(crate) now: OffsetDateTime,
}

const BY_SEQ: &str = "WHERE seq = ?1";
const DUE: &str = "WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2) ORDER BY seq";

/// The stored event with sequence `seq`.
pub(crate) fn event(connection: &Connection, seq: Seq) -> Result<Option<Event>, Error> {
    let stored = connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM events {BY_SEQ}"),
            params![seq.get()],
            row::read,
        )
        .optional()
        .map_err(storage)?;
    stored.map(row::decode).transpose()
}

/// `read` called with the rows of `candidates` in sequence order, the
/// first `limit` of each filter's when there is a limit.
pub(crate) fn oldest<T>(
    connection: &Connection,
    candidates: &Candidates<'_>,
    limit: Option<u32>,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let statements = statements(candidates, SchemaTypes::Filter, Order::Oldest, limit);
    run(connection, &statements, Order::Oldest, read)
}

/// `read` called with the newest `limit` rows of each filter of
/// `candidates`, newest first: the rows among which the newest `limit` the
/// filter list selects are.
pub(crate) fn newest<T>(
    connection: &Connection,
    candidates: &Candidates<'_>,
    limit: u32,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let statements = statements(candidates, SchemaTypes::Filter, Order::Newest, Some(limit));
    run(connection, &statements, Order::Newest, read)
}

/// `read` called with, for each filter of `candidates`, the newest row of
/// `schema_type` the filter accepts with its schema types left out,
/// newest first: the first is the boundary of a read from the latest
/// event of `schema_type` (founder decision 103).
pub(crate) fn boundary<T>(
    connection: &Connection,
    candidates: &Candidates<'_>,
    schema_type: &str,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let only = SchemaTypes::Only(schema_type);
    let statements = statements(candidates, only, Order::Newest, Some(1));
    run(connection, &statements, Order::Newest, read)
}

/// `read` called with the stored events whose expiry is before `before`,
/// in sequence order.
pub(crate) fn due<T>(
    connection: &Connection,
    before: OffsetDateTime,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let (seconds, nanos, _) = row::time(before);
    let statement = super::select::Statement {
        text: format!("SELECT {COLUMNS} FROM events {DUE}"),
        parameters: vec![seconds.into(), nanos.into()],
    };
    run(connection, &[statement], Order::Oldest, read)
}

/// `read` called with the rows of `statements`, each in `order`, merged.
///
/// Each statement is taken from rusqlite's cache of prepared statements on
/// the connection, so that a live read's poll does not parse its statement
/// again. Nothing depends on the cache: a statement that is not in it is
/// prepared, and the text and parameters are the same either way.
fn run<T>(
    connection: &Connection,
    statements: &[super::select::Statement],
    order: Order,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let mut prepared = statements
        .iter()
        .map(|statement| connection.prepare_cached(&statement.text))
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage)?;
    let mut rows = Vec::with_capacity(prepared.len());
    for (statement, built) in prepared.iter_mut().zip(statements) {
        let mapped = statement
            .query_map(params_from_iter(&built.parameters), row::read)
            .map_err(storage)?;
        rows.push(mapped.map(|stored| stored.map_err(storage).and_then(row::decode)));
    }
    let mut merged = Merged::new(rows, order);
    Ok(read(Events { rows: &mut merged }))
}

/// Stored events read lazily from a read's rows, each an event or the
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
