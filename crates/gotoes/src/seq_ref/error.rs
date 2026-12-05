//! The refusals of the sequence reference marker functions. Go returns
//! untyped errors. Each text here is Go's, word for word, with one
//! exception: [`SeqRefError::SpanHoldsOtherBytes`] quotes bytes of the
//! encoded data, and a UTF-8 character past ASCII that Go's
//! `unicode.IsPrint` calls unprintable (U+00A0 and U+2028 are two) is
//! written as it is, where Go writes `\u` and four digits or `\U` and
//! eight. `go_quote.rs` states the rule.

use std::fmt;

use super::markers::{MAX_SEQ_REF_MARKER, MAX_SEQ_REF_MARKER_DRAWS, MIN_SEQ_REF_MARKER};
use crate::error::{StoreError, StoreErrorKind};
use crate::go_quote::GoQuoted;

/// Why a sequence reference marker was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeqRefError {
    /// The operating system's random source failed; the text is its error.
    Draw(String),
    /// A marker source returned this value, which is outside
    /// [`MIN_SEQ_REF_MARKER`](super::MIN_SEQ_REF_MARKER) to
    /// [`MAX_SEQ_REF_MARKER`](super::MAX_SEQ_REF_MARKER).
    MarkerOutOfRange(i64),
    /// A marker source returned a marker already handed out, eight times in
    /// a row.
    MarkerSourceRepeats,
    /// The marker's digits do not occur in the encoded data.
    MarkerMissing {
        /// The batch position the reference names.
        batch_index: usize,
        /// The marker written for the reference.
        marker: i64,
    },
    /// The marker's digits occur more than once in the encoded data.
    MarkerRepeated {
        /// The batch position the reference names.
        batch_index: usize,
        /// The marker written for the reference.
        marker: i64,
        /// How many times the digits occur, overlapping ones included.
        count: usize,
    },
    /// The marker's digits occur once, as part of a longer number token.
    MarkerInsideLongerToken {
        /// The batch position the reference names.
        batch_index: usize,
        /// The marker written for the reference.
        marker: i64,
    },
    /// The reference names a batch position that has no sequence.
    NoSequence {
        /// The batch position the reference names.
        batch_index: usize,
        /// How many sequences were given.
        assigned: usize,
    },
    /// The marker's span is not inside the encoded data, ends before it
    /// starts, or starts inside an earlier marker's span.
    SpanOutsideData {
        /// The batch position the reference names.
        batch_index: usize,
        /// The span's first byte offset.
        start: usize,
        /// The byte offset after the span's last byte.
        end: usize,
    },
    /// The marker's span does not hold the marker's digits.
    SpanHoldsOtherBytes {
        /// The batch position the reference names.
        batch_index: usize,
        /// The bytes of the encoded data in the span.
        found: Vec<u8>,
        /// The span's first byte offset.
        start: usize,
        /// The byte offset after the span's last byte.
        end: usize,
        /// The marker written for the reference.
        marker: i64,
    },
}

impl SeqRefError {
    /// The batch position the refused reference names, for the refusals of
    /// one reference.
    fn batch_index(&self) -> Option<usize> {
        match self {
            Self::Draw(_) | Self::MarkerOutOfRange(_) | Self::MarkerSourceRepeats => None,
            Self::MarkerMissing { batch_index, .. }
            | Self::MarkerRepeated { batch_index, .. }
            | Self::MarkerInsideLongerToken { batch_index, .. }
            | Self::NoSequence { batch_index, .. }
            | Self::SpanOutsideData { batch_index, .. }
            | Self::SpanHoldsOtherBytes { batch_index, .. } => Some(*batch_index),
        }
    }

    /// Go's text, less the words that name the batch position.
    fn detail(&self) -> String {
        let (min, max) = (MIN_SEQ_REF_MARKER, MAX_SEQ_REF_MARKER);
        let draws = MAX_SEQ_REF_MARKER_DRAWS;
        match self {
            Self::Draw(cause) => format!("draw a sequence reference marker: {cause}"),
            Self::MarkerOutOfRange(marker) => {
                format!("sequence reference marker {marker} is outside [{min}, {max}]")
            }
            Self::MarkerSourceRepeats => format!(
                "the sequence reference marker source returned a marker already in use {draws} times in a row"
            ),
            Self::MarkerMissing { marker, .. } => {
                format!("its marker {marker} is missing from the encoded data")
            }
            Self::MarkerRepeated { marker, count, .. } => {
                format!("its marker {marker} occurs {count} times in the encoded data")
            }
            Self::MarkerInsideLongerToken { marker, .. } => {
                format!("its marker {marker} occurs inside a longer token in the encoded data")
            }
            Self::NoSequence { assigned, .. } => format!("{assigned} sequences are assigned"),
            Self::SpanOutsideData { start, end, .. } => {
                format!("its marker's span {start}:{end} is not in the encoded data")
            }
            Self::SpanHoldsOtherBytes {
                found,
                start,
                end,
                marker,
                ..
            } => {
                let held = GoQuoted(found);
                format!("the encoded data holds {held} at {start}:{end}, not its marker {marker}")
            }
        }
    }
}

impl fmt::Display for SeqRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(batch_index) = self.batch_index() {
            write!(formatter, "reference to batch position {batch_index}: ")?;
        }
        formatter.write_str(&self.detail())
    }
}

impl std::error::Error for SeqRefError {}

impl StoreError for SeqRefError {
    /// [`StoreErrorKind::InvalidSeqRef`] for a reference refused, and
    /// [`StoreErrorKind::Other`] for a failure of the marker source.
    fn kind(&self) -> StoreErrorKind {
        if self.batch_index().is_some() {
            StoreErrorKind::InvalidSeqRef
        } else {
            StoreErrorKind::Other
        }
    }
}
