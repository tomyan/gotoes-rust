//! The gap marker: the row a fill inserts at a sequence no event holds, and
//! the text of the fill that does not wait. A port of the parts of Go's
//! `postgresstore/gap_fill.go` that touch no database.
//!
//! Go reads the clock and draws a ULID inside `newGapMarkerRow`. Here both
//! are given by the caller, so the functions are pure.

use gotoes::Seq;
use time::OffsetDateTime;

use crate::TableName;
use crate::go_time::{format_utc, in_utc};
use crate::literal::quote_literal;
use crate::system::{EncodeError, GapMarker, NAMESPACE, OWNER};

#[cfg(test)]
mod tests;

/// The `lock_timeout` of a fill that must not wait. In PostgreSQL a
/// `lock_timeout` of 0 means no timeout, so the smallest wait it can
/// express, one millisecond, stands in for "do not wait".
pub(crate) const NO_WAIT_LOCK_TIMEOUT: &str = "1ms";
/// The aggregate type of a gap marker row.
pub(crate) const AGGREGATE_TYPE: &str = "system";
/// What the store's own fills name as the component that found the gap.
const READER: &str = "reader";

/// The values of a gap marker row that differ between markers. Each fill
/// has its own id, so that concurrent fills of one sequence conflict only
/// on the sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GapMarkerRow {
    /// The event id: `gap-`, the sequence, `-` and the fill's ULID.
    pub(crate) id: String,
    /// The aggregate id: `gap-` and the sequence.
    pub(crate) aggregate_id: String,
    /// When the row was created, in UTC.
    pub(crate) created: OffsetDateTime,
    /// The payload, a [`GapMarker`] as JSON.
    pub(crate) data: String,
}

/// The gap marker row for sequence `seq`, found by `processor_id` at
/// `now`, with `ulid` making its id its own.
pub(crate) fn new_gap_marker_row(
    seq: Seq,
    processor_id: &str,
    now: OffsetDateTime,
    ulid: &str,
) -> Result<GapMarkerRow, EncodeError> {
    let encode_error = |cause| EncodeError::GapMarker { seq, cause };
    let created = in_utc(now).map_err(encode_error)?;
    let marker = GapMarker {
        missing_sequence: seq,
        detected_by: processor_id.to_owned(),
        detected_at: created,
    };
    Ok(GapMarkerRow {
        id: format!("gap-{seq}-{ulid}"),
        aggregate_id: format!("gap-{seq}"),
        created,
        data: marker.to_json().map_err(encode_error)?,
    })
}

/// The one message of a fill that does not wait: `SET LOCAL lock_timeout`
/// and the marker's insert, to be sent as one simple-query message, which
/// PostgreSQL runs as one transaction and commits at its end. A
/// simple-query message takes no bind parameters, so every value is a
/// quoted literal. The table name is written unquoted.
pub(crate) fn no_wait_fill_message(
    table_name: &TableName,
    seq: Seq,
    now: OffsetDateTime,
    ulid: &str,
) -> Result<String, EncodeError> {
    let marker = new_gap_marker_row(seq, READER, now, ulid)?;
    let created =
        format_utc(marker.created).map_err(|cause| EncodeError::GapMarker { seq, cause })?;
    Ok(format!(
        "SET LOCAL lock_timeout = {timeout};\n\
         \t\tINSERT INTO {table_name} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\
         \t\tOVERRIDING SYSTEM VALUE\n\
         \t\tVALUES ({seq}, {id}, {owner}, {created}, {schema_type}, {aggregate_type}, {aggregate_id}, {namespace}, {data})\n\
         \t\tON CONFLICT (seq) DO NOTHING",
        timeout = quote_literal(NO_WAIT_LOCK_TIMEOUT),
        id = quote_literal(&marker.id),
        owner = quote_literal(OWNER),
        created = quote_literal(&created),
        schema_type = quote_literal(GapMarker::SCHEMA_TYPE),
        aggregate_type = quote_literal(AGGREGATE_TYPE),
        aggregate_id = quote_literal(&marker.aggregate_id),
        namespace = quote_literal(NAMESPACE),
        data = quote_literal(&marker.data),
    ))
}
