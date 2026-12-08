//! The store's statements of a read, each on one connection from the
//! source: an event by its sequence, the visible sequences above a
//! position, a batch of matching events, the latest-of-schema boundaries,
//! a `LatestN` read's start, the sequence bounds and the wait for a
//! sequence. Go: `store.go`, `contiguity.go`, `ordered_reader.go`,
//! `latest_schema.go`, `at_least_sequence.go` and `wait_for_sequence.go`
//! at commit d9c89c7, on the store's one endpoint.

use std::time::{Duration, Instant};

use gotoes::{Clock, Event, Filter, Seq};
use tokio_postgres::types::Type;

use super::Store;
use crate::error::read::ReadFailure;
use crate::event_row::event_of_row;
use crate::filter_sql::QueryArgs;
use crate::query_sql::{ReadQuery, boundary_query, latest_n_start_query};
use crate::read_sql::{
    event_by_seq_query, sequence_bounds_query, sequence_exists_query, visible_sequences_query,
};
use crate::reader_problem::Timestamp;
use crate::send::query_typed;
use crate::{ConnectionSource, Error, ReadError};

/// How long `wait_for_sequence` waits. Go: `waitForSequenceDeadline`,
/// chosen, not measured: a sequence an append returned is visible on the
/// primary at once.
pub(crate) const WAIT_FOR_SEQUENCE_DEADLINE: Duration = Duration::from_secs(5);

/// How often `wait_for_sequence` looks. Go: its 10 ms ticker.
const WAIT_FOR_SEQUENCE_POLL: Duration = Duration::from_millis(10);

/// The wait from `now` to the next look, and that look's mark: the first
/// mark after `last`, one [`WAIT_FOR_SEQUENCE_POLL`] apart from the start;
/// when `now` is past it, no wait, and the mark is the last one passed, so
/// that marks missed while a look ran are dropped. Go's ticker, which
/// keeps one tick for a late receiver and drops the rest.
fn next_look(last: Instant, now: Instant) -> (Duration, Instant) {
    let mark = last + WAIT_FOR_SEQUENCE_POLL;
    if let Some(wait) = mark.checked_duration_since(now) {
        return (wait, mark);
    }
    let behind = now.duration_since(mark).as_nanos() / WAIT_FOR_SEQUENCE_POLL.as_nanos();
    let skipped = u32::try_from(behind).unwrap_or(u32::MAX);
    (
        Duration::ZERO,
        mark + WAIT_FOR_SEQUENCE_POLL.saturating_mul(skipped),
    )
}

/// `seq` as Go's `int64` argument: its decimal digits, as `int8`.
fn seq_args(seq: i64) -> QueryArgs {
    let mut args = QueryArgs::default();
    args.add_typed(seq.to_string(), Type::INT8);
    args
}

impl<S, C: Clock> Store<S, C> {
    /// Both readings of the store's clock: for the persisted watermark's
    /// methods, and the time of what the store's health records.
    pub(crate) fn timestamp(&self) -> Timestamp {
        Timestamp {
            wall: self.parts.clock.now(),
            monotonic: self.parts.clock.instant(),
        }
    }
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// Runs `sql` with `args` on one connection from the source; a
    /// failure, of the statement or of the source, is written
    /// `context: cause`, as Go writes the statement's, whose `database/sql`
    /// takes the connection inside the statement.
    pub(super) async fn rows_in(
        &self,
        context: impl Into<String>,
        sql: &str,
        args: &QueryArgs,
    ) -> Result<Vec<tokio_postgres::Row>, ReadError> {
        let context = context.into();
        let connection = match self.parts.source.connection().await {
            Ok(connection) => connection,
            Err(error) => return Err(ReadError::connection(context, error)),
        };
        query_typed(S::client(&connection), sql, args)
            .await
            .map_err(|source| ReadError::statement(context, source))
    }

    /// The visible event at `seq`. Go: `GetEventBySeq`.
    pub(crate) async fn read_event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        let context = "get event by sequence";
        let rows = self
            .rows_in(
                context,
                &event_by_seq_query(&self.parts.table_name),
                &seq_args(seq.get()),
            )
            .await?;
        let Some(row) = rows.first() else {
            return Err(Error::EventNotFound(gotoes::EventNotFound::new(seq)));
        };
        event_of_row(row).map_err(|source| Error::Read(ReadError::scan(context, source)))
    }

    /// The committed sequences above `from`, of every row, one page. Go:
    /// `visibleSequencesAbove`.
    pub(crate) async fn visible_sequences_above(&self, from: i64) -> Result<Vec<i64>, ReadError> {
        let sql = visible_sequences_query(&self.parts.table_name);
        let rows = self
            .rows_in(
                format!("read sequences above {from}"),
                &sql,
                &seq_args(from),
            )
            .await?;
        rows.iter()
            .map(|row| row.try_get::<_, i64>(0))
            .collect::<Result<_, _>>()
            .map_err(|source| ReadError::scan(format!("scan sequence above {from}"), source.into()))
    }

    /// The matching events of `query`, at most `batch_size`, in sequence
    /// order. A row that does not read as an event ends the list there, and
    /// its error is returned beside the events before it. Go: the query of
    /// `readMatching`, whose failure is the driver's error as it is.
    pub(crate) async fn read_matching(
        &self,
        query: &ReadQuery<'_>,
        batch_size: usize,
    ) -> Result<(Vec<Event>, Option<ReadError>), ReadError> {
        let (sql, args) = query.batched(&self.parts.table_name, batch_size);
        let rows = self.rows_in("", &sql, &args).await?;
        let mut events = Vec::with_capacity(rows.len());
        for row in &rows {
            match event_of_row(row) {
                Ok(event) => events.push(event),
                Err(source) => return Ok((events, Some(ReadError::scan("", source)))),
            }
        }
        Ok((events, None))
    }

    /// Each branch's latest event of `schema_type` at or below `to_seq`:
    /// one query per filter, or one for no filters. Go:
    /// `resolveLatestSchemaBoundaries`.
    pub(crate) async fn latest_schema_boundaries(
        &self,
        filters: &[Filter],
        schema_type: &str,
        to_seq: Option<Seq>,
    ) -> Result<Vec<Option<Seq>>, ReadError> {
        let every_event = [Filter::default()];
        let branches = if filters.is_empty() {
            &every_event[..]
        } else {
            filters
        };
        let mut boundaries = Vec::with_capacity(branches.len());
        for (index, branch) in branches.iter().enumerate() {
            let context = format!("resolve latest schema boundary for branch {index}");
            let (sql, args) = boundary_query(&self.parts.table_name, branch, schema_type, to_seq);
            let rows = self.rows_in(context.clone(), &sql, &args).await?;
            boundaries.push(first_seq(&context, &rows)?);
        }
        Ok(boundaries)
    }
}

/// The sequence in the first column of the first row, if there is a row.
fn first_seq(context: &str, rows: &[tokio_postgres::Row]) -> Result<Option<Seq>, ReadError> {
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let seq = row
        .try_get::<_, i64>(0)
        .map_err(|source| ReadError::scan(context, source.into()))?;
    Seq::try_from(seq)
        .map(Some)
        .map_err(|source| ReadError::scan(context, source.into()))
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The position before the first event of a `LatestN` read's window,
    /// or 0 when nothing matches. Go: `startBeforeLatestN`.
    pub(crate) async fn start_before_latest_n(
        &self,
        query: &ReadQuery<'_>,
    ) -> Result<i64, ReadError> {
        let context = "resolve LatestN start";
        let (read, args) = query.select(&self.parts.table_name);
        let rows = self
            .rows_in(context, &latest_n_start_query(&read), &args)
            .await?;
        Ok(first_seq(context, &rows)?.map_or(0, |first| first.get() - 1))
    }

    /// The highest sequence the table has assigned: its highest row, or the
    /// identity sequence's last value when higher; `None` for none. Go:
    /// `readSequenceBounds`, its `assigned`.
    pub(crate) async fn highest_assigned(&self) -> Result<Option<Seq>, ReadError> {
        let sequence_name = self.identity_sequence_name().await?;
        let mut args = QueryArgs::default();
        args.add(&sequence_name);
        let context =
            format!("read the highest sequence assigned on primary, from sequence {sequence_name}");
        let sql = sequence_bounds_query(&self.parts.table_name);
        let rows = self.rows_in(context.clone(), &sql, &args).await?;
        let assigned = rows
            .first()
            .map(|row| row.try_get::<_, i64>(1))
            .transpose()
            .map_err(|source| ReadError::scan(context, source.into()))?;
        Ok(assigned.and_then(|assigned| Seq::try_from(assigned).ok()))
    }

    /// The identity sequence's name, through the store's catalogue cache.
    async fn identity_sequence_name(&self) -> Result<String, ReadError> {
        let connection = self.parts.source.connection().await.map_err(|error| {
            let context = format!(
                "look up the sequence of {}.seq on primary",
                self.parts.table_name
            );
            ReadError::connection(context, error)
        })?;
        let catalogue = &self.parts.shared.catalogue;
        catalogue
            .identity_sequence_name(S::client(&connection), &self.parts.table_name)
            .await
            .map_err(|error| ReadError::new(ReadFailure::Catalogue(error)))
    }

    /// Waits until `seq` has a row, looking at each 10 ms mark from the start
    /// (founder decision 61), for at most
    /// [`WAIT_FOR_SEQUENCE_DEADLINE`] on the store's clock. Go:
    /// `WaitForSequence` on the store's one endpoint.
    pub(crate) async fn wait_until_visible(&self, seq: Seq) -> Result<(), ReadError> {
        let clock = &self.parts.clock;
        let start = clock.instant();
        let deadline = start + WAIT_FOR_SEQUENCE_DEADLINE;
        let sql = sequence_exists_query(&self.parts.table_name);
        let mut mark = start;
        loop {
            let (wait, next) = next_look(mark, clock.instant());
            mark = next;
            if !wait.is_zero() {
                clock.sleep(wait).await;
            }
            let context = "failed to check sequence visibility: on primary";
            let rows = self.rows_in(context, &sql, &seq_args(seq.get())).await?;
            let exists = rows
                .first()
                .map(|row| row.try_get::<_, bool>(0))
                .transpose()
                .map_err(|source| ReadError::scan(context, source.into()))?;
            if exists == Some(true) {
                return Ok(());
            }
            if clock.instant() > deadline {
                return Err(ReadError::new(ReadFailure::Timeout { seq }));
            }
        }
    }
}

#[cfg(test)]
mod tests;
