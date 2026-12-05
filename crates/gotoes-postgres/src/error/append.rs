//! The public form of an append's failure other than a refused event or a
//! duplicate. Go returns these as untyped errors made with `fmt.Errorf`,
//! which a caller can only print or unwrap.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::append::AppendError as Failure;

/// An append that failed: a statement that did not run to its end, a
/// connection the source did not give, a sequence a gap marker took on
/// every attempt, or a result the store refuses. `Display` is Go's text;
/// `source()` is the driver's or the connection source's error, as Go's
/// `%w` wraps it. Its kind is [`StoreErrorKind::Other`], or
/// [`StoreErrorKind::InvalidSeqRef`] for a sequence reference whose marker
/// is not in the event's data.
#[derive(Debug)]
pub struct AppendError(Failure);

impl AppendError {
    /// The public form of `failure`.
    pub(crate) const fn new(failure: Failure) -> Self {
        Self(failure)
    }

    /// What failed.
    pub(crate) const fn failure(&self) -> &Failure {
        &self.0
    }
}

impl fmt::Display for AppendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl std::error::Error for AppendError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

impl StoreError for AppendError {
    /// The position of the event whose sequence reference was refused.
    fn batch_position(&self) -> Option<usize> {
        match &self.0 {
            Failure::Prepare { position, .. } => Some(*position),
            _ => None,
        }
    }

    fn kind(&self) -> StoreErrorKind {
        match &self.0 {
            Failure::Prepare { source, .. } => source.kind(),
            _ => StoreErrorKind::Other,
        }
    }
}
