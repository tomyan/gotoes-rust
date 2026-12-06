//! The text of the other statements the store's reads send, each Go's
//! byte for byte, at commit d9c89c7.

use crate::TableName;
use crate::query_sql::{EVENT_COLUMNS, EXCLUDE_INTERNAL_ROWS, NOT_EXPIRED};
use crate::shared_reader::PREFILL_EVENTS;

#[cfg(test)]
mod tests;

/// How many sequences one advance of the watermark reads. Go:
/// `watermarkPageSize`, chosen, not measured: 10,000 values of 8 bytes is
/// about 80 KB a page.
pub(crate) const WATERMARK_PAGE_SIZE: usize = 10_000;

/// The event at sequence `$1`, if it is visible. Go: the query of
/// `GetEventBySeq` (`store.go`).
pub(crate) fn event_by_seq_query(table_name: &TableName) -> String {
    format!(
        "\n\t\tSELECT {EVENT_COLUMNS}\n\t\tFROM {table_name}\n\t\tWHERE seq = $1\n\t\tAND {NOT_EXPIRED}\n\t\tAND {EXCLUDE_INTERNAL_ROWS}"
    )
}

/// The committed sequences above `$1`, of every row, one page. Go:
/// `visibleSequencesAbove` (`contiguity.go`).
pub(crate) fn visible_sequences_query(table_name: &TableName) -> String {
    format!("SELECT seq FROM {table_name} WHERE seq > $1 ORDER BY seq LIMIT {WATERMARK_PAGE_SIZE}")
}

/// The gap marker insert of a fill that waits, with its six parameters:
/// sequence, id, created, schema type, aggregate id, data. Go: `fillGap`
/// (`gap_fill.go`).
pub(crate) fn fill_statement(table_name: &TableName) -> String {
    format!(
        "\n\t\tINSERT INTO {table_name} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\t\tOVERRIDING SYSTEM VALUE\n\t\tVALUES ($1, $2, 'system', $3, $4, 'system', $5, 'system', $6)\n\t\tON CONFLICT (seq) DO NOTHING"
    )
}

/// The table's highest row and the highest sequence it has assigned, the
/// identity sequence's name as `$1`. Go: `readSequenceBounds`
/// (`at_least_sequence.go`).
pub(crate) fn sequence_bounds_query(table_name: &TableName) -> String {
    format!(
        "SELECT COALESCE(MAX(seq), 0), GREATEST(COALESCE(MAX(seq), 0), COALESCE(pg_sequence_last_value($1::regclass), 0)) FROM {table_name}"
    )
}

/// Whether sequence `$1` has a row. Go: `endpointsWithout`
/// (`wait_for_sequence.go`).
pub(crate) fn sequence_exists_query(table_name: &TableName) -> String {
    format!("SELECT EXISTS(SELECT 1 FROM {table_name} WHERE seq = $1)")
}

/// The rows of a newly proven range `($1, $2]`, but internal rows, in
/// sequence order. Go: the query of `sharedReader.takeRows`
/// (`shared_reader_buffer.go`).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "called by the reader's steps, which `start` calls once the founder approves slice E5's rows"
    )
)]
pub(crate) fn proven_rows_query(table_name: &TableName) -> String {
    format!(
        "SELECT {EVENT_COLUMNS} FROM {table_name} WHERE seq > $1 AND seq <= $2 AND {EXCLUDE_INTERNAL_ROWS} ORDER BY seq"
    )
}

/// The newest rows at or below `$1`, but internal rows, newest first, at
/// most [`PREFILL_EVENTS`]. Go: the query of `sharedReader.readNewest`
/// (`shared_reader_buffer.go`).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "called by the reader's steps, which `start` calls once the founder approves slice E5's rows"
    )
)]
pub(crate) fn newest_rows_query(table_name: &TableName) -> String {
    format!(
        "SELECT {EVENT_COLUMNS} FROM {table_name} WHERE seq <= $1 AND {EXCLUDE_INTERNAL_ROWS} ORDER BY seq DESC LIMIT {PREFILL_EVENTS}"
    )
}
