//! The reads of stored events: each runs the statements of its shape
//! (`select`) and hands their rows back decoded, merged into one order,
//! through an iterator read lazily.

use gotoes::query_rules::Selection;
use gotoes::{Event, Filter, QueryOptions, Seq, Start};
use time::OffsetDateTime;

use super::EVENTS;
use super::merge::Merged;
use super::row::{self, COLUMNS};
use super::select::{Order, SchemaTypes, statements};
use crate::Error;
use crate::common::database::{Columns, Database, Value};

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

/// The query of the earliest expiry among the stored events, over the
/// expiry index: what the Durable Object store sets its alarm from.
pub(crate) const EARLIEST_EXPIRY: &str = concat!(
    "SELECT expires_seconds, expires_nanos FROM ",
    table!(events),
    " WHERE expires_seconds IS NOT NULL ORDER BY expires_seconds, expires_nanos LIMIT 1"
);

/// The query of the earliest expiry before a time, over the expiry index:
/// what the `SQLite` store measures a failed erasure run's overdue age
/// from. Go: the `min(erasure_expires_at)` of `erasureOverdue`.
const EARLIEST_EXPIRY_BEFORE: &str = concat!(
    "SELECT expires_seconds, expires_nanos FROM ",
    table!(events),
    " WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2)
     ORDER BY expires_seconds, expires_nanos LIMIT 1"
);

const BY_SEQ: &str = "WHERE seq = ?1";
const DUE: &str = "WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2) ORDER BY seq";

/// Whether a read with `selection` at `now` keeps a row read back: an
/// event `selection` accepts, or a row that failed, which is kept so that
/// the caller yields its error.
pub(crate) fn accepted(
    selection: &Selection,
    now: OffsetDateTime,
) -> impl Fn(&Result<Event, Error>) -> bool + '_ {
    move |event| {
        event
            .as_ref()
            .map_or(true, |event| selection.accepts(&event.metadata, now))
    }
}

/// The stored event with sequence `seq`.
pub(crate) fn event<D: Database + ?Sized>(database: &D, seq: Seq) -> Result<Option<Event>, Error> {
    let rows = database.query(
        &format!("SELECT {COLUMNS} FROM {EVENTS} {BY_SEQ}"),
        &[Value::Integer(seq.get())],
    )?;
    rows.into_iter()
        .next()
        .map(|row| row::read(row).and_then(row::decode))
        .transpose()
}

/// `read` called with the rows of `candidates` in sequence order, the
/// first `limit` of each filter's when there is a limit.
pub(crate) fn oldest<D: Database + ?Sized, T>(
    database: &D,
    candidates: &Candidates<'_>,
    limit: Option<u32>,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let statements = statements(candidates, SchemaTypes::Filter, Order::Oldest, limit);
    run(database, &statements, Order::Oldest, read)
}

/// `read` called with the newest `limit` rows of each filter of
/// `candidates`, newest first: the rows among which the newest `limit` the
/// filter list selects are.
pub(crate) fn newest<D: Database + ?Sized, T>(
    database: &D,
    candidates: &Candidates<'_>,
    limit: u32,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let statements = statements(candidates, SchemaTypes::Filter, Order::Newest, Some(limit));
    run(database, &statements, Order::Newest, read)
}

/// `read` called with, for each filter of `candidates`, the newest row of
/// `schema_type` the filter accepts with its schema types left out,
/// newest first: the first is the boundary of a read from the latest
/// event of `schema_type` (founder decision 103).
pub(crate) fn boundary<D: Database + ?Sized, T>(
    database: &D,
    candidates: &Candidates<'_>,
    schema_type: &str,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let only = SchemaTypes::Only(schema_type);
    let statements = statements(candidates, only, Order::Newest, Some(1));
    run(database, &statements, Order::Newest, read)
}

/// `read` called with the stored events whose expiry is before `before`,
/// in sequence order.
pub(crate) fn due<D: Database + ?Sized, T>(
    database: &D,
    before: OffsetDateTime,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let (seconds, nanos, _) = row::time(before);
    let statement = super::select::Statement {
        text: format!("SELECT {COLUMNS} FROM {EVENTS} {DUE}"),
        parameters: vec![Value::Integer(seconds), Value::Integer(nanos)],
    };
    run(database, &[statement], Order::Oldest, read)
}

/// The earliest expiry among the stored events, or among those whose
/// expiry is before `before` when it is given; `None` when there is none.
/// It is decoded as every stored time is ([`row::at`]), at the offset 0:
/// the callers need its instant only. A stored expiry that is not a time
/// is a [`Error::Storage`] whose detail says so; a failed query is the
/// query's error.
pub(crate) fn earliest_expiry<D: Database + ?Sized>(
    database: &D,
    before: Option<OffsetDateTime>,
) -> Result<Option<OffsetDateTime>, Error> {
    let answer = match before {
        None => database.query(EARLIEST_EXPIRY, &[])?,
        Some(before) => {
            let (seconds, nanos, _) = row::time(before);
            let parameters = [Value::Integer(seconds), Value::Integer(nanos)];
            database.query(EARLIEST_EXPIRY_BEFORE, &parameters)?
        }
    };
    let Some(earliest) = answer.into_iter().next() else {
        return Ok(None);
    };
    let mut columns = Columns::new(earliest);
    let expires = (columns.integer()?, columns.integer()?, 0);
    row::at(expires).map(Some).map_err(|error| match error {
        Error::Storage { detail } => Error::Storage {
            detail: format!("the earliest expiry is not a time: {detail}"),
        },
        other => other,
    })
}

/// `read` called with the rows of `statements`, each in `order`, merged.
/// Each statement's rows are read whole; each row is decoded as the merge
/// reaches it, so a row that cannot be decoded is yielded in its place.
fn run<D: Database + ?Sized, T>(
    database: &D,
    statements: &[super::select::Statement],
    order: Order,
    read: impl FnOnce(Events<'_>) -> T,
) -> Result<T, Error> {
    let mut rows = Vec::with_capacity(statements.len());
    for statement in statements {
        let answer = database.query(&statement.text, &statement.parameters)?;
        rows.push(
            answer
                .into_iter()
                .map(|row| row::read(row).and_then(row::decode)),
        );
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
