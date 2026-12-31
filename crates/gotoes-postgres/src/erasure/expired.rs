//! The statements of time-based erasure. Go's `postgresstore/erase_expired.go`.

use std::fmt;

use gotoes::Seq;
use gotoes::expired_erasure::erasable_before;
use time::OffsetDateTime;

use crate::TableName;
use crate::bound_statement::{BoundStatement, Parameter};

/// The most rows one `DELETE` of an erasure run removes: 1,000. Go's
/// `erasureBatchSize` (`postgresstore/shared_reader_erasure.go`), which Go
/// records as chosen, not measured (`BUFFERING_PLAN.md`, section 2.12,
/// decided 2026-10-12).
pub(crate) const ERASURE_BATCH_SIZE: i64 = 1000;

/// Erasing expired events was refused because the batch size, held here, is
/// below 1. `Display` gives the text of the error Go's `EraseExpiredEvents`
/// returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BatchSizeBelowOne(pub(crate) i64);

impl fmt::Display for BatchSizeBelowOne {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "erase expired events: batch size {} is below 1", self.0)
    }
}

impl std::error::Error for BatchSizeBelowOne {}

/// The statement that deletes up to `batch_size` events of `table_name`, lowest
/// sequence first, whose expiry is before [`erasable_before`]`(now)` and whose
/// sequence is at or below `watermark`, and returns the sequences it deleted.
/// Parameters: `$1` that instant, `$2` `watermark`, `$3` `batch_size`. With no
/// `watermark` the bound is 0, as Go's is for a store with no persisted
/// watermark, and the statement deletes nothing. A `batch_size` below 1 is
/// refused and there is no statement. The statement of Go's
/// `EraseExpiredEvents`, which reads the clock itself.
///
/// [`erasable_before`]: gotoes::expired_erasure::erasable_before
pub(crate) fn erase_expired_statement(
    table_name: &TableName,
    now: OffsetDateTime,
    watermark: Option<Seq>,
    batch_size: i64,
) -> Result<BoundStatement, BatchSizeBelowOne> {
    if batch_size < 1 {
        return Err(BatchSizeBelowOne(batch_size));
    }
    Ok(BoundStatement {
        sql: format!(
            "\n\t\tDELETE FROM {table_name}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table_name}\n\t\t\tWHERE erasure_expires_at IS NOT NULL\n\t\t\tAND erasure_expires_at < $1\n\t\t\tAND seq <= $2\n\t\t\tORDER BY seq\n\t\t\tLIMIT $3\n\t\t)\n\t\tRETURNING seq"
        ),
        parameters: vec![
            Parameter::Timestamp(erasable_before(now)),
            Parameter::BigInt(watermark.map_or(0, Seq::get)),
            Parameter::BigInt(batch_size),
        ],
    })
}

/// The statement that reads the earliest expiry in `table_name` that a run at
/// `now` should already have erased: before [`erasable_before`]`(now)`, at a
/// sequence at or below `bound`, 0 when there is none. It returns one row,
/// holding `NULL` when no row is due. Parameters: `$1` that instant, `$2`
/// `bound`. The statement of Go's `erasureOverdue`.
///
/// [`erasable_before`]: gotoes::expired_erasure::erasable_before
pub(crate) fn erasure_overdue_statement(
    table_name: &TableName,
    now: OffsetDateTime,
    bound: Option<Seq>,
) -> BoundStatement {
    BoundStatement {
        sql: format!(
            "\n\t\tSELECT min(erasure_expires_at) FROM {table_name}\n\t\tWHERE erasure_expires_at IS NOT NULL\n\t\tAND erasure_expires_at < $1\n\t\tAND seq <= $2"
        ),
        parameters: vec![
            Parameter::Timestamp(erasable_before(now)),
            Parameter::BigInt(bound.map_or(0, Seq::get)),
        ],
    }
}
