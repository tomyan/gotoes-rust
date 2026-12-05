//! Errors: the crate's error, and the trait through which a caller asks an
//! error of any GoToES crate which of Go's error values it stands for.

mod store_error;

use std::fmt;

use crate::{
    DecodeError, DrawMarkerError, EraseScopeError, ParseConflictReasonError, ParseHealthError,
    ParseSeqError, PrepareError, RegisterError, ReservedKeyError, SeqOutOfRange, SeqRefError,
    ZeroBackoff,
};

#[cfg(test)]
mod tests;

pub use store_error::{StoreError, StoreErrorKind};

/// An error of this crate: one of the errors its functions return. Its
/// text, its source and its kind are those of the error it holds.
///
/// # Examples
///
/// ```
/// use gotoes::{Error, Seq, StoreError, StoreErrorKind};
///
/// fn sequence_of_quote(text: &str) -> Result<Seq, Error> {
///     Ok(text.parse::<Seq>()?)
/// }
///
/// let refused = sequence_of_quote("0").unwrap_err();
/// assert_eq!(refused.to_string(), "sequence 0 is below 1");
/// assert_eq!(refused.kind(), StoreErrorKind::Other);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An integer that is not a sequence.
    Seq(SeqOutOfRange),
    /// Text that is not a sequence.
    ParseSeq(ParseSeqError),
    /// An event key reserved for the store's own rows.
    ReservedKey(ReservedKeyError),
    /// A sequence reference refused when its marker was found or patched.
    SeqRef(SeqRefError),
    /// A sequence reference marker that could not be drawn.
    DrawMarker(DrawMarkerError),
    /// A string that is not the name of a health state or condition.
    ParseHealth(ParseHealthError),
    /// A string that is not the text of an idempotency conflict reason.
    ParseConflictReason(ParseConflictReasonError),
    /// An event of a batch that could not be prepared.
    Prepare(PrepareError),
    /// A payload type refused by a registry.
    Register(RegisterError),
    /// A stored payload that does not decode as its registered type.
    Decode(DecodeError),
    /// An erase scope with an empty value.
    EraseScope(EraseScopeError),
    /// A back-off of zero.
    ZeroBackoff(ZeroBackoff),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::Seq(error) => (error, error.kind()),
            Self::ParseSeq(error) => (error, error.kind()),
            Self::ReservedKey(error) => (error, error.kind()),
            Self::SeqRef(error) => (error, error.kind()),
            Self::DrawMarker(error) => (error, error.kind()),
            Self::ParseHealth(error) => (error, error.kind()),
            Self::ParseConflictReason(error) => (error, error.kind()),
            Self::Prepare(error) => (error, error.kind()),
            Self::Register(error) => (error, error.kind()),
            Self::Decode(error) => (error, error.kind()),
            Self::EraseScope(error) => (error, error.kind()),
            Self::ZeroBackoff(error) => (error, error.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().0.source()
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }

    /// The position of a [`PrepareError`]; `None` for every other error.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::Prepare(error) => error.batch_position(),
            _ => None,
        }
    }
}

impl From<SeqOutOfRange> for Error {
    fn from(error: SeqOutOfRange) -> Self {
        Self::Seq(error)
    }
}

impl From<ParseSeqError> for Error {
    fn from(error: ParseSeqError) -> Self {
        Self::ParseSeq(error)
    }
}

impl From<ReservedKeyError> for Error {
    fn from(error: ReservedKeyError) -> Self {
        Self::ReservedKey(error)
    }
}

impl From<SeqRefError> for Error {
    fn from(error: SeqRefError) -> Self {
        Self::SeqRef(error)
    }
}

impl From<DrawMarkerError> for Error {
    fn from(error: DrawMarkerError) -> Self {
        Self::DrawMarker(error)
    }
}

impl From<ParseConflictReasonError> for Error {
    fn from(error: ParseConflictReasonError) -> Self {
        Self::ParseConflictReason(error)
    }
}

impl From<ParseHealthError> for Error {
    fn from(error: ParseHealthError) -> Self {
        Self::ParseHealth(error)
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}

impl From<RegisterError> for Error {
    fn from(error: RegisterError) -> Self {
        Self::Register(error)
    }
}

impl From<DecodeError> for Error {
    fn from(error: DecodeError) -> Self {
        Self::Decode(error)
    }
}

impl From<EraseScopeError> for Error {
    fn from(error: EraseScopeError) -> Self {
        Self::EraseScope(error)
    }
}

impl From<ZeroBackoff> for Error {
    fn from(error: ZeroBackoff) -> Self {
        Self::ZeroBackoff(error)
    }
}
