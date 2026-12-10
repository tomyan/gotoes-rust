//! What the store's classification of a read's failure looks at: Go's
//! `errors.As` and `errors.Is` through the wrapping of a deferred start's
//! step.

use super::{ReadError, ReadFailure};
use crate::gap_fill::GapFillError;
use crate::persisted_watermark::{CheckpointError, WatermarkLoadError};

impl ReadError {
    /// The failure a deferred start's step wraps, or this one.
    fn unwrapped(&self) -> &Self {
        match &*self.0 {
            ReadFailure::StartStep { source, .. } => source.unwrapped(),
            _ => self,
        }
    }

    /// Whether the failure is a stored checkpoint that does not read,
    /// which the reader cannot pass. Go: `malformedCheckpointError`.
    pub(crate) fn is_malformed_checkpoint(&self) -> bool {
        matches!(
            &*self.unwrapped().0,
            ReadFailure::WatermarkLoad(WatermarkLoadError::Malformed(_))
                | ReadFailure::Checkpoint(CheckpointError::Load(WatermarkLoadError::Malformed(_)))
        )
    }

    /// Whether no reply came within the deadline of a check. Go:
    /// `errNoReply`.
    pub(crate) fn is_no_reply(&self) -> bool {
        matches!(&*self.0, ReadFailure::NoReply { .. })
    }

    /// The step of an advance this failure came from: the fill for a gap
    /// fill whose statement or connection failed, which Go wraps in
    /// `gapFillError`, and for one with no random bits for its marker's id,
    /// where Go's `ulid.Make` panics (the port's choice); the read
    /// otherwise, a marker that did not encode among them, which Go returns
    /// unwrapped. Go: `readerStep`.
    pub(crate) fn reader_step(&self) -> crate::ReaderStep {
        match &*self.unwrapped().0 {
            ReadFailure::Fill(
                GapFillError::Statement { .. }
                | GapFillError::Connection { .. }
                | GapFillError::Random { .. },
            ) => crate::ReaderStep::Fill,
            _ => crate::ReaderStep::Read,
        }
    }
}
