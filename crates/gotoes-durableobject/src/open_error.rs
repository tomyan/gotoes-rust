//! Why an open fails: the `SQLite` store's reasons, with this store's text,
//! and a seed above the sequence limit.

use std::fmt;

use gotoes::Seq;

#[cfg(doc)]
use crate::OpenOptions;
use crate::{SEQ_LIMIT, UnusableDatabase};

#[cfg(test)]
#[path = "open_error_tests.rs"]
mod tests;

/// Why a [`DurableObjectStore`](crate::DurableObjectStore) could not be
/// opened.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_durableobject::OpenError;
///
/// let refused = OpenError::SeedOutOfRange { seed: Seq::try_from(9_007_199_254_740_992)? };
/// assert_eq!(
///     refused.to_string(),
///     "durable object: a seed of 9007199254740992 is above 9007199254740991, \
///      the largest sequence a JavaScript number holds exactly"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
    /// The storage refused a statement, or a stored value is not of the
    /// type the store writes.
    Storage {
        /// The JavaScript exception's text, or the reader's.
        detail: String,
    },
    /// The database is not one this store wrote, for the reason held.
    Unusable(UnusableDatabase),
    /// [`OpenOptions::seeded_after`] on a database created with another
    /// seed, or with none: the seed is checked, not applied.
    SeedMismatch {
        /// The seed asked for.
        seed: Seq,
        /// The seed the database was created with; `None` for none.
        stored: Option<Seq>,
    },
    /// [`OpenOptions::seeded_after`] with a seed above [`SEQ_LIMIT`], which
    /// a JavaScript number does not hold exactly. Nothing is written.
    SeedOutOfRange {
        /// The seed asked for.
        seed: Seq,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage { detail } => write!(formatter, "durable object: open: {detail}"),
            Self::Unusable(reason) => write!(formatter, "durable object: open: {reason}"),
            Self::SeedMismatch {
                seed,
                stored: Some(stored),
            } => write!(
                formatter,
                "durable object: the database's sequences start after {stored}, not after {seed}"
            ),
            Self::SeedMismatch { seed, stored: None } => write!(
                formatter,
                "durable object: the database was created without a seed, not seeded after {seed}"
            ),
            Self::SeedOutOfRange { seed } => write!(
                formatter,
                "durable object: a seed of {seed} is above {SEQ_LIMIT}, the largest sequence a \
                 JavaScript number holds exactly"
            ),
        }
    }
}

impl std::error::Error for OpenError {}
