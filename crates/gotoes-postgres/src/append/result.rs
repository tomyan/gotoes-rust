//! Reading the append statement's result: the sequences it inserted, by
//! batch position, or the stored rows that stopped the insert. Go:
//! `readAppendResult` and `existingEventContent` (`append.go`).

use std::error::Error;

use gotoes::EventContent;
use tokio_postgres::Row;
use tokio_postgres::types::{FromSql, Type};

use super::error::{AppendError, DriverStep, Duplicate};
use super::prepared::PreparedBatchEvent;

/// A `jsonb` value as its text. The driver reads results in the binary
/// format, where a `jsonb` value is a version byte, 1, followed by the text
/// the server writes for it; Go's lib/pq reads that text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JsonbText(pub(super) Vec<u8>);

/// The only `jsonb` binary format version `PostgreSQL` writes.
const JSONB_VERSION: u8 = 1;

impl<'a> FromSql<'a> for JsonbText {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        match raw.split_first() {
            Some((&JSONB_VERSION, text)) => Ok(Self(text.to_vec())),
            _ => Err("unsupported jsonb encoding version".into()),
        }
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::JSONB
    }
}

/// One row of the statement's result, scanned. Go scans the same five
/// columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResultRow {
    /// `inserted` or `existing`.
    pub(crate) kind: String,
    /// The batch position.
    pub(crate) position: i32,
    /// The inserted or stored sequence.
    pub(crate) seq: i64,
    /// The stored schema type of an `existing` row.
    pub(crate) schema_type: Option<String>,
    /// The stored data of an `existing` row.
    pub(crate) data: Option<Vec<u8>>,
}

impl ResultRow {
    /// Scans a row of the statement's result. A failure is Go's "read
    /// append result".
    pub(crate) fn scan(row: &Row) -> Result<Self, AppendError> {
        let scanned = (|| {
            Ok::<_, tokio_postgres::Error>(Self {
                kind: row.try_get(0)?,
                position: row.try_get(1)?,
                seq: row.try_get(2)?,
                schema_type: row.try_get(3)?,
                data: row.try_get::<_, Option<JsonbText>>(4)?.map(|text| text.0),
            })
        })();
        scanned.map_err(|source| AppendError::Driver {
            step: DriverStep::ReadResult,
            source,
        })
    }
}

/// The inserted sequences in batch order, or the duplicate for the first
/// batch position whose key was stored. Rows come ordered by kind, then
/// position, and nothing is inserted when any key is stored, so the first
/// `existing` row is the first duplicate. Go: `readAppendResult`.
pub(crate) fn read_append_result(
    rows: &[ResultRow],
    batch: &[PreparedBatchEvent<'_>],
) -> Result<Vec<i64>, AppendError> {
    let mut seqs = vec![0; batch.len()];
    let mut inserted = 0;
    for row in rows {
        let batch_event = usize::try_from(row.position)
            .ok()
            .and_then(|position| batch.get(position).map(|event| (position, event)));
        let Some((position, batch_event)) = batch_event else {
            return Err(AppendError::PositionOutOfRange {
                position: row.position,
                batch_len: batch.len(),
            });
        };
        if row.kind == "existing" {
            let stored = StoredContent {
                seq: row.seq,
                schema_type: row.schema_type.clone().unwrap_or_default(),
                data: row.data.clone().unwrap_or_default(),
            };
            return Err(duplicate_error(
                &batch_event.event.schema_type,
                batch_event.event.data.as_bytes(),
                &stored,
            ));
        }
        if let Some(seq) = seqs.get_mut(position) {
            *seq = row.seq;
        }
        inserted += 1;
    }
    if inserted != batch.len() {
        return Err(AppendError::InsertedCount {
            inserted,
            batch_len: batch.len(),
        });
    }
    Ok(seqs)
}

/// What is stored under a key: Go's `store.StoredEventContent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredContent {
    pub(crate) seq: i64,
    pub(crate) schema_type: String,
    pub(crate) data: Vec<u8>,
}

/// The duplicate an event with `schema_type` and `data` makes with what is
/// stored: a conflict when they differ, else the event already exists. Go:
/// `duplicateEventError`.
pub(crate) fn duplicate_error(
    schema_type: &str,
    data: &[u8],
    stored: &StoredContent,
) -> AppendError {
    let sequence = stored.seq;
    AppendError::Duplicate(
        match gotoes::idempotency_conflict_reason(
            EventContent { schema_type, data },
            EventContent {
                schema_type: &stored.schema_type,
                data: &stored.data,
            },
        ) {
            Some(reason) => Duplicate::IdempotencyConflict { sequence, reason },
            None => Duplicate::EventAlreadyExists { sequence },
        },
    )
}
