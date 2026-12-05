//! The failures of drawing a sequence reference marker. Go returns untyped
//! errors; each text here is Go's, word for word.

use std::fmt;

use super::markers::{MAX_SEQ_REF_MARKER, MAX_SEQ_REF_MARKER_DRAWS, MIN_SEQ_REF_MARKER};
use crate::error::{StoreError, StoreErrorKind};

#[cfg(test)]
mod tests;

/// Why a sequence reference marker could not be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DrawMarkerError {
    /// The operating system's random source failed; its error is carried
    /// and is this error's source.
    RandomSource(RandomSourceError),
    /// A marker source returned this value, which is outside
    /// [`MIN_SEQ_REF_MARKER`](super::MIN_SEQ_REF_MARKER) to
    /// [`MAX_SEQ_REF_MARKER`](super::MAX_SEQ_REF_MARKER).
    MarkerOutOfRange(i64),
    /// A marker source returned a marker already handed out, eight times in
    /// a row.
    MarkerSourceRepeats,
}

impl fmt::Display for DrawMarkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (min, max) = (MIN_SEQ_REF_MARKER, MAX_SEQ_REF_MARKER);
        let draws = MAX_SEQ_REF_MARKER_DRAWS;
        match self {
            Self::RandomSource(cause) => {
                write!(formatter, "draw a sequence reference marker: {cause}")
            }
            Self::MarkerOutOfRange(marker) => write!(
                formatter,
                "sequence reference marker {marker} is outside [{min}, {max}]"
            ),
            Self::MarkerSourceRepeats => write!(
                formatter,
                "the sequence reference marker source returned a marker already in use {draws} times in a row"
            ),
        }
    }
}

impl std::error::Error for DrawMarkerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::RandomSource(cause) => Some(cause),
            Self::MarkerOutOfRange(_) | Self::MarkerSourceRepeats => None,
        }
    }
}

impl StoreError for DrawMarkerError {
    /// [`StoreErrorKind::Other`]: Go has no value for a failure of the
    /// marker source.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// The operating system's random source failed. Its `Display` is the
/// source's own text. The source's error is held privately, so that the
/// crate that reads the random source is not part of this crate's API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomSourceError(getrandom::Error);

impl RandomSourceError {
    /// The failure `cause` of the random source.
    pub(crate) const fn new(cause: getrandom::Error) -> Self {
        Self(cause)
    }
}

impl fmt::Display for RandomSourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl std::error::Error for RandomSourceError {}
