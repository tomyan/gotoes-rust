//! The payloads of the rows the store writes for itself: the gap marker and
//! the watermark checkpoint. A port of the Go package `internal/system`.
//!
//! Go registers the two types with a type registry under their schema
//! types. There is no registry here yet; each type names its schema type.

use std::fmt;

use gotoes::Seq;
use time::OffsetDateTime;

use crate::go_json_string::json_string;
use crate::go_time::{YearOutOfRange, format_utc};

mod checkpoint_decode;
#[cfg(test)]
mod tests;

/// The owner of every row the store writes for itself.
pub(crate) const OWNER: &str = "system";
/// The namespace of a gap marker written by a fill, and of a checkpoint.
pub(crate) const NAMESPACE: &str = "system";

/// A payload that could not be encoded, with Go's text.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum EncodeError {
    /// The gap marker for sequence `seq`.
    GapMarker {
        /// The sequence the marker fills.
        seq: Seq,
        /// Why it could not be encoded.
        cause: YearOutOfRange,
    },
    /// The checkpoint of `watermark`.
    Checkpoint {
        /// The watermark the checkpoint records.
        watermark: Seq,
        /// Why it could not be encoded.
        cause: YearOutOfRange,
    },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GapMarker { seq, cause } => {
                write!(f, "encode gap marker for sequence {seq}: {cause}")
            }
            Self::Checkpoint { watermark, cause } => {
                write!(f, "encode watermark checkpoint {watermark}: {cause}")
            }
        }
    }
}

impl std::error::Error for EncodeError {}

/// A sequence that was missing and was filled. Markers let the watermark
/// pass sequences no event will hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GapMarker {
    /// The sequence that was missing.
    pub(crate) missing_sequence: Seq,
    /// The component that found the gap.
    pub(crate) detected_by: String,
    /// When the gap was found.
    pub(crate) detected_at: OffsetDateTime,
}

impl GapMarker {
    /// The schema type of a gap marker row.
    pub(crate) const SCHEMA_TYPE: &str = "gap_marker_v1";

    /// The JSON Go encodes the marker to, with the time in UTC.
    pub(crate) fn to_json(&self) -> Result<String, YearOutOfRange> {
        Ok(format!(
            r#"{{"missing_sequence":{},"detected_by":{},"detected_at":"{}"}}"#,
            self.missing_sequence,
            json_string(&self.detected_by),
            format_utc(self.detected_at)?,
        ))
    }
}

/// A watermark: every sequence at or below `checkpoint_seq` has a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GapFilledCheckpoint {
    /// The sequence up to which gaps are filled. An `i64`, not a `Seq`:
    /// a stored payload decodes to this type as Go decodes it, 0 and below
    /// included, and the load then reads 0 as no watermark and refuses a
    /// value below 0 (founder decision 36).
    pub(crate) checkpoint_seq: i64,
    /// When the checkpoint was made.
    pub(crate) checkpoint_time: OffsetDateTime,
    /// Not set: the store writes it empty.
    pub(crate) node_id: String,
}

impl GapFilledCheckpoint {
    /// The schema type of a checkpoint row.
    pub(crate) const SCHEMA_TYPE: &str = "gap_filled_checkpoint_v1";

    /// The JSON Go encodes the checkpoint to, with the time in UTC.
    pub(crate) fn to_json(&self) -> Result<String, YearOutOfRange> {
        Ok(format!(
            r#"{{"checkpoint_seq":{},"checkpoint_time":"{}","node_id":{}}}"#,
            self.checkpoint_seq,
            format_utc(self.checkpoint_time)?,
            json_string(&self.node_id),
        ))
    }
}
