//! The watermark checkpoint: the row that records the persisted watermark.
//! A port of the parts of Go's `postgresstore/watermark_checkpoint.go`,
//! `persisted_watermark.go` and `reader_error_class.go` that touch no
//! database: the row's values, and the reading of a stored row.

use std::error::Error;
use std::fmt;

use gotoes::Seq;
use time::OffsetDateTime;

use crate::TableName;
use crate::go_quote::quote;
use crate::system::{EncodeError, GapFilledCheckpoint, NAMESPACE, OWNER};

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
pub(crate) fn checkpoint_id(watermark: Seq) -> String {
    id_of(watermark.get())
}

/// The id Go's `checkpointID` gives `watermark`, whatever its sign: for a
/// negative one the sign is one of the 20 characters, as with Go's
/// `%020d`. A stored row may claim any `int64`, and its id is compared with
/// this.
fn id_of(watermark: i64) -> String {
    format!("{ID_PREFIX}{watermark:020}")
}

/// The payload of the checkpoint that records `watermark`, made at `now`,
/// as JSON.
pub(crate) fn checkpoint_data(watermark: Seq, now: OffsetDateTime) -> Result<String, EncodeError> {
    let checkpoint = GapFilledCheckpoint {
        checkpoint_seq: watermark.get(),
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

/// The error for checkpoint row `id` at `seq` in `table_name` whose id and
/// payload agree on a sequence below 0. Go reads such a row as its value;
/// a watermark here is a [`Seq`] or none (founder decision 36), so the row
/// is refused, with this port's text.
fn negative_checkpoint(
    id: &str,
    seq: i64,
    table_name: &TableName,
    claimed: i64,
) -> MalformedCheckpointError {
    let id = quote(id);
    MalformedCheckpointError {
        message: format!(
            "watermark checkpoint {id} at sequence {seq} in {table_name} claims sequence {claimed}, which is below 0"
        ),
        cause: None,
    }
}

/// The watermark that the stored checkpoint row `id`, at `seq` in `table_name`
/// with payload `data`, records. A payload that does not decode, or an id
/// that is not the id of the sequence the payload claims, is an error
/// naming the row, as in Go. Then a claimed sequence of 0 is no watermark,
/// and one below 0 is an error naming the row (founder decision 36).
pub(crate) fn watermark_of_checkpoint(
    id: &str,
    seq: i64,
    table_name: &TableName,
    data: &str,
) -> Result<Option<Seq>, MalformedCheckpointError> {
    let checkpoint = GapFilledCheckpoint::from_json(data)
        .map_err(|cause| malformed_checkpoint(id, seq, table_name, cause))?;
    let claimed = checkpoint.checkpoint_seq;
    if id != id_of(claimed) {
        return Err(mismatched_checkpoint(id, seq, table_name, claimed));
    }
    if claimed < 0 {
        return Err(negative_checkpoint(id, seq, table_name, claimed));
    }
    Ok(Seq::try_from(claimed).ok())
}

/// The query of the checkpoint with the highest id, a backward scan of the
/// event key index, with the table name put in as Go's `fmt.Sprintf` puts
/// it, byte for byte. `$1` is the checkpoint's schema type: rows of another
/// schema type under the key are not checkpoints. Go: the query of
/// `loadPersistedWatermark`.
pub(crate) fn load_query(table_name: &TableName) -> String {
    format!(
        "\n\t\tSELECT seq, id, data FROM {table_name}\n\t\tWHERE owner = '{OWNER}' AND namespace = '{NAMESPACE}' AND aggregate_type = '{AGGREGATE_TYPE}' AND aggregate_id = '{AGGREGATE_ID}'\n\t\tAND schema_type = $1\n\t\tORDER BY id DESC LIMIT 1"
    )
}

/// The insert of a checkpoint, with the table name put in as Go's
/// `fmt.Sprintf` puts it, byte for byte. Parameters: `$1` the id, `$2` the
/// row's creation time, `$3` the schema type, `$4` the payload. A
/// checkpoint with the same id is the same claim, so a conflict on the
/// event key does nothing. Go: the statement of `recordWatermark`.
pub(crate) fn insert_statement(table_name: &TableName) -> String {
    format!(
        "\n\t\t\tINSERT INTO {table_name} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\t\t\tVALUES ($1, '{OWNER}', $2, $3, '{AGGREGATE_TYPE}', '{AGGREGATE_ID}', '{NAMESPACE}', $4)\n\t\t\tON CONFLICT (owner, namespace, aggregate_type, aggregate_id, id) DO NOTHING"
    )
}
