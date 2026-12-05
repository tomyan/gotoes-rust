//! The refusals of [`PreparedEvent::prepare`](super::PreparedEvent::prepare).
//! Go returns untyped errors; each text here is Go's, word for word, where
//! Go has one.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use time::OffsetDateTime;

use crate::error::{StoreError, StoreErrorKind};
use crate::{ReservedKeyError, SeqRefError};

/// An event of a batch that could not be prepared: its position and why.
///
/// `Display` is Go's text: `event N: ` before a reserved key's text, and
/// `prepare event N: ` before every other cause's. `source()` is the
/// cause's wrapped error, as Go's `%w` gives it, whose text is part of
/// `Display`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PrepareError {
    position: usize,
    cause: PrepareCause,
}

impl PrepareError {
    pub(crate) const fn new(position: usize, cause: PrepareCause) -> Self {
        Self { position, cause }
    }

    /// The position in the batch of the event that was refused.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Why it was refused.
    #[must_use]
    pub const fn cause(&self) -> &PrepareCause {
        &self.cause
    }
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cause {
            PrepareCause::ReservedKey(_) => {
                write!(formatter, "event {}: {}", self.position, self.cause)
            }
            _ => write!(formatter, "prepare event {}: {}", self.position, self.cause),
        }
    }
}

impl StdError for PrepareError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.cause.wrapped()
    }
}

impl StoreError for PrepareError {
    fn kind(&self) -> StoreErrorKind {
        self.cause.kind()
    }

    /// The position of the event refused.
    fn batch_position(&self) -> Option<usize> {
        Some(self.position)
    }
}

/// Why an event could not be prepared.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PrepareCause {
    /// The event's key is reserved for the store's own rows.
    ReservedKey(ReservedKeyError),
    /// The aggregate type is empty.
    AggregateTypeRequired,
    /// The aggregate ID is empty.
    AggregateIdRequired,
    /// The event has no ID, and this time, given for its ULID, is before
    /// 1970, where a ULID's time part starts. No Go form.
    IdTimeOutOfRange(OffsetDateTime),
    /// The event has no ID, and the random source failed while its ULID
    /// was made. No Go form.
    IdRandom(Arc<dyn StdError + Send + Sync>),
    /// The payload could not be encoded.
    Encode(Arc<serde_json::Error>),
    /// A reference names a position that is not before the event's own.
    BatchIndexOutOfBounds {
        /// The position the reference names.
        batch_index: i64,
        /// The positions before the event's own: the sequences it can
        /// name.
        sequences: usize,
    },
    /// No marker could be drawn: the source's own error, or the
    /// refusal of a value it returned (out of the marker range, or already
    /// handed out eight times in a row), in the source's error type.
    MarkerSource(Arc<dyn StdError + Send + Sync>),
    /// A marker could not be located in the encoded payload.
    Markers(SeqRefError),
    /// The expiry, converted to UTC, is outside the years `OffsetDateTime`
    /// holds. No Go form.
    ExpiryOutOfRange(OffsetDateTime),
    /// An encoded payload gives one marker for more than one of its
    /// references. No Go form: Go draws a marker for each reference.
    MarkerRepeated {
        /// The marker.
        marker: i64,
    },
}

impl PrepareCause {
    /// The error this cause wraps.
    fn wrapped(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::ReservedKey(error) => Some(error),
            Self::IdRandom(error) | Self::MarkerSource(error) => Some(error.as_ref()),
            Self::Encode(error) => Some(error.as_ref()),
            Self::Markers(error) => Some(error),
            _ => None,
        }
    }

    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::ReservedKey(error) => error.kind(),
            Self::BatchIndexOutOfBounds { .. } | Self::MarkerRepeated { .. } => {
                StoreErrorKind::InvalidSeqRef
            }
            Self::Markers(error) => error.kind(),
            _ => StoreErrorKind::Other,
        }
    }
}

impl fmt::Display for PrepareCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReservedKey(error) => write!(formatter, "{error}"),
            Self::AggregateTypeRequired => formatter.write_str("aggregate type is required"),
            Self::AggregateIdRequired => formatter.write_str("aggregate ID is required"),
            Self::IdTimeOutOfRange(time) => {
                write!(formatter, "time {time} cannot be written in a ULID")
            }
            Self::IdRandom(error) => write!(formatter, "draw the random part of a ULID: {error}"),
            Self::Encode(error) => write!(formatter, "failed to marshal payload: {error}"),
            Self::BatchIndexOutOfBounds {
                batch_index,
                sequences,
            } => write!(
                formatter,
                "failed to resolve sequence references: batch index {batch_index} out of bounds (have {sequences} sequences)"
            ),
            Self::MarkerSource(error) => {
                write!(formatter, "failed to resolve sequence references: {error}")
            }
            Self::Markers(error) => write!(formatter, "{error}"),
            Self::ExpiryOutOfRange(time) => {
                write!(formatter, "erasure time {time} has no UTC form")
            }
            Self::MarkerRepeated { marker } => {
                write!(
                    formatter,
                    "marker {marker} is given for more than one reference"
                )
            }
        }
    }
}

/// Causes are equal when they are the same variant with equal values; the
/// three causes held in an `Arc`, whose types have no `PartialEq`, are equal
/// when their texts are.
impl PartialEq for PrepareCause {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Encode(left), Self::Encode(right)) => left.to_string() == right.to_string(),
            (Self::MarkerSource(left), Self::MarkerSource(right))
            | (Self::IdRandom(left), Self::IdRandom(right)) => {
                left.to_string() == right.to_string()
            }
            (Self::ReservedKey(left), Self::ReservedKey(right)) => left == right,
            (Self::IdTimeOutOfRange(left), Self::IdTimeOutOfRange(right))
            | (Self::ExpiryOutOfRange(left), Self::ExpiryOutOfRange(right)) => left == right,
            (Self::Markers(left), Self::Markers(right)) => left == right,
            (
                Self::BatchIndexOutOfBounds {
                    batch_index,
                    sequences,
                },
                Self::BatchIndexOutOfBounds {
                    batch_index: other_index,
                    sequences: other_sequences,
                },
            ) => batch_index == other_index && sequences == other_sequences,
            (Self::MarkerRepeated { marker }, Self::MarkerRepeated { marker: other }) => {
                marker == other
            }
            (Self::AggregateTypeRequired, Self::AggregateTypeRequired)
            | (Self::AggregateIdRequired, Self::AggregateIdRequired) => true,
            _ => false,
        }
    }
}

impl Eq for PrepareCause {}
