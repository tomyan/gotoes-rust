//! Filling a missing sequence with a gap marker: a fill that waits for a
//! transaction holding the sequence, and one that does not. Go:
//! `postgresstore/gap_fill.go` at commit d9c89c7, on the store's one
//! endpoint, with the time and the marker's ULID from the caller.

use std::error::Error as StdError;
use std::fmt;

use gotoes::Seq;
use time::OffsetDateTime;
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;
use ulid::Ulid;

use crate::TableName;
use crate::driver_error::cause_text;
use crate::error_class::is_driver_write_refusal;
use crate::filter_sql::QueryArgs;
use crate::gap_marker::{new_gap_marker_row, no_wait_fill_message};
use crate::pq_text::pq_timestamp;
use crate::read_sql::fill_statement;
use crate::send::query_typed;
use crate::system::{EncodeError, GapMarker};

/// Who the store's fills name as the marker's finder. Go: the literal
/// `"reader"` `fillMissing` passes.
const READER: &str = "reader";

/// A fill that failed. Go: `gapFillError` for a statement that failed, and
/// the encoding error `newGapMarkerRow` returns as it is.
#[derive(Debug)]
pub(crate) enum GapFillError {
    /// The marker's payload did not encode.
    Encode(EncodeError),
    /// No random bits for the marker's id. Go's `ulid.Make` panics.
    Random { seq: Seq, cause: getrandom::Error },
    /// The server refused the fill, or the fill failed. Go: `gapFillError`.
    Statement {
        seq: Seq,
        source: tokio_postgres::Error,
    },
    /// The source gave no connection for the fill. Go: `gapFillError`
    /// around the connection's failure, which `database/sql` meets inside
    /// the fill's statement.
    Connection {
        seq: Seq,
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl GapFillError {
    /// The sequence of a fill the server refused as a write (a read-only
    /// connection, or a role without INSERT). Go: `refusedFill`.
    pub(crate) fn refused_seq(&self) -> Option<Seq> {
        let Self::Statement { seq, source } = self else {
            return None;
        };
        is_driver_write_refusal(source).then_some(*seq)
    }
}

impl fmt::Display for GapFillError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(error) => fmt::Display::fmt(error, formatter),
            Self::Random { seq, cause } => {
                write!(
                    formatter,
                    "fill gap at sequence {seq}: draw a ULID: {cause}"
                )
            }
            Self::Statement { seq, source } => write!(
                formatter,
                "fill gap at sequence {seq}: {}",
                cause_text(source)
            ),
            // A source's error writes its cause itself, as deadpool's does.
            Self::Connection { seq, source } => {
                write!(formatter, "fill gap at sequence {seq}: {source}")
            }
        }
    }
}

impl StdError for GapFillError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Encode(_) => None,
            Self::Random { cause, .. } => Some(cause),
            Self::Statement { source, .. } => Some(source),
            Self::Connection { source, .. } => Some(&**source),
        }
    }
}

/// A ULID at `now`'s millisecond with 80 random bits, so that each fill
/// has its own marker id. Go: `ulid.Make()`.
fn marker_ulid(seq: Seq, now: OffsetDateTime) -> Result<String, GapFillError> {
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random[6..]).map_err(|cause| GapFillError::Random { seq, cause })?;
    let millis = u64::try_from(now.unix_timestamp_nanos().div_euclid(1_000_000)).unwrap_or(0);
    Ok(Ulid::from_parts(millis, u128::from_be_bytes(random)).to_string())
}

/// Fills `seq` with a gap marker: waiting for a transaction that holds it
/// when `wait`, and otherwise reporting `false` at once when one does.
/// `true` means `seq` now has a committed row. Go: `fillMissing`.
pub(crate) async fn fill_missing(
    client: &Client,
    table_name: &TableName,
    seq: Seq,
    wait: bool,
    now: OffsetDateTime,
) -> Result<bool, GapFillError> {
    if wait {
        fill_gap(client, table_name, seq, now).await?;
        return Ok(true);
    }
    fill_gap_without_waiting(client, table_name, seq, now).await
}

/// Makes sure `seq` has a committed row. A transaction holding `seq` makes
/// the insert wait: on its commit the insert does nothing, on its rollback
/// the marker is inserted. The wait has no deadline of its own; dropping
/// the future ends it, as Go's context does. Go: `fillGap`.
pub(crate) async fn fill_gap(
    client: &Client,
    table_name: &TableName,
    seq: Seq,
    now: OffsetDateTime,
) -> Result<(), GapFillError> {
    let marker = new_gap_marker_row(seq, READER, now, &marker_ulid(seq, now)?)
        .map_err(GapFillError::Encode)?;
    let mut args = QueryArgs::default();
    args.add_typed(seq.to_string(), Type::INT8);
    args.add_typed(marker.id, Type::TEXT);
    args.add_typed(pq_timestamp(marker.created), Type::TIMESTAMPTZ);
    args.add_typed(GapMarker::SCHEMA_TYPE.to_owned(), Type::TEXT);
    args.add_typed(marker.aggregate_id, Type::TEXT);
    args.add_typed(marker.data, Type::JSONB);
    query_typed(client, &fill_statement(table_name), &args)
        .await
        .map(drop)
        .map_err(|source| GapFillError::Statement { seq, source })
}

/// [`fill_gap`] that does not wait: `false` at once when a transaction
/// holds `seq` (SQLSTATE `55P03`, lock not available). The `SET LOCAL` and
/// the insert are sent as one simple-query message, which the server runs
/// as one transaction and commits at its end, so a client that stalls
/// after sending holds nothing at `seq`. Go: `fillGapWithoutWaiting`.
pub(crate) async fn fill_gap_without_waiting(
    client: &Client,
    table_name: &TableName,
    seq: Seq,
    now: OffsetDateTime,
) -> Result<bool, GapFillError> {
    let message = no_wait_fill_message(table_name, seq, now, &marker_ulid(seq, now)?)
        .map_err(GapFillError::Encode)?;
    match client.batch_execute(&message).await {
        Ok(()) => Ok(true),
        Err(error) if error.code() == Some(&SqlState::LOCK_NOT_AVAILABLE) => Ok(false),
        Err(source) => Err(GapFillError::Statement { seq, source }),
    }
}
