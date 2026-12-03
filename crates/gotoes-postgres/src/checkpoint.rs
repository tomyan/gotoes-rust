//! The watermark checkpoint: the row that records the persisted watermark.
//! A port of the parts of Go's `postgresstore/watermark_checkpoint.go`,
//! `persisted_watermark.go` and `reader_error_class.go` that touch no
//! database: the row's values, and the reading of a stored row.

use std::error::Error;
use std::fmt;

use time::OffsetDateTime;

use crate::TableName;
use crate::go_quote::quote;
use crate::system::{EncodeError, GapFilledCheckpoint};

#[cfg(test)]
mod tests;

/// What a checkpoint's id begins with.
pub(crate) const ID_PREFIX: &str = "contiguous-";
/// The aggregate type of a checkpoint row.
pub(crate) const AGGREGATE_TYPE: &str = "watermark";
/// The aggregate id of a checkpoint row.
pub(crate) const AGGREGATE_ID: &str = "contiguous";

/// The id of the checkpoint that records `watermark`: the prefix and the
/// watermark padded with zeros to 20 characters, so that the highest
/// watermark has the highest id and two readers recording one watermark
/// write one id.
pub(crate) fn checkpoint_id(watermark: i64) -> String {
    format!("{ID_PREFIX}{watermark:020}")
}

/// The payload of the checkpoint that records `watermark`, made at `now`,
/// as JSON.
pub(crate) fn checkpoint_data(watermark: i64, now: OffsetDateTime) -> Result<String, EncodeError> {
    let checkpoint = GapFilledCheckpoint {
        checkpoint_seq: watermark,
        checkpoint_time: now,
        node_id: String::new(),
    };
    checkpoint
        .to_json()
        .map_err(|cause| EncodeError::Checkpoint { watermark, cause })
}

/// A checkpoint row that does not decode, or whose id and payload disagree.
/// Only direct SQL can write under the checkpoint key, and every load reads
/// the same row, so a reader cannot go past it.
#[derive(Debug)]
pub(crate) struct MalformedCheckpointError {
    message: String,
    cause: Option<serde_json::Error>,
}

impl fmt::Display for MalformedCheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for MalformedCheckpointError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause.as_ref().map(|cause| cause as _)
    }
}

/// The error for checkpoint row `id` at `seq` in `table_name` whose payload
/// does not decode.
fn malformed_checkpoint(
    id: &str,
    seq: i64,
    table_name: &TableName,
    cause: serde_json::Error,
) -> MalformedCheckpointError {
    let id = quote(id);
    MalformedCheckpointError {
        message: format!(
            "watermark checkpoint {id} at sequence {seq} in {table_name} does not decode: {cause}"
        ),
        cause: Some(cause),
    }
}

/// The error for checkpoint row `id` at `seq` in `table_name` whose payload
/// names another sequence than its id.
fn mismatched_checkpoint(
    id: &str,
    seq: i64,
    table_name: &TableName,
    claimed: i64,
) -> MalformedCheckpointError {
    let id = quote(id);
    MalformedCheckpointError {
        message: format!(
            "watermark checkpoint {id} at sequence {seq} in {table_name} claims sequence {claimed}"
        ),
        cause: None,
    }
}

/// The watermark that the stored checkpoint row `id`, at `seq` in `table_name`
/// with payload `data`, records. A payload that does not decode, or an id
/// that is not the id of the sequence the payload claims, is an error
/// naming the row.
pub(crate) fn watermark_of_checkpoint(
    id: &str,
    seq: i64,
    table_name: &TableName,
    data: &str,
) -> Result<i64, MalformedCheckpointError> {
    let checkpoint = GapFilledCheckpoint::from_json(data)
        .map_err(|cause| malformed_checkpoint(id, seq, table_name, cause))?;
    if id != checkpoint_id(checkpoint.checkpoint_seq) {
        return Err(mismatched_checkpoint(
            id,
            seq,
            table_name,
            checkpoint.checkpoint_seq,
        ));
    }
    Ok(checkpoint.checkpoint_seq)
}
