//! Sequences: the position a store assigns each event it stores.

use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::error::{StoreError, StoreErrorKind};

#[cfg(test)]
mod data_model_tests;
#[cfg(test)]
mod tests;

/// A sequence: the position a store assigns an event, from 1 to `i64::MAX`.
/// Sequences count from 1 and increase; a store never assigns 0 or a
/// negative one. A value Go writes as 0 for "none" has the type
/// `Option<Seq>` here; in this crate, [`QueryOptions::to_seq`] and
/// [`HistoricalRead::at_least`].
///
/// [`QueryOptions::to_seq`]: crate::QueryOptions::to_seq
/// [`HistoricalRead::at_least`]: crate::HistoricalRead::at_least
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
///
/// // The sequence an append of a carrier's quote returned.
/// let quote_received = Seq::try_from(42)?;
/// assert_eq!(quote_received.get(), 42);
/// assert_eq!(quote_received.to_string(), "42");
/// assert_eq!("42".parse::<Seq>()?, quote_received);
/// assert_eq!(Seq::try_from(0).unwrap_err().to_string(), "sequence 0 is below 1");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seq(i64);

impl Seq {
    /// The sequence as an integer, from 1 to `i64::MAX`.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl TryFrom<i64> for Seq {
    type Error = SeqOutOfRange;

    /// The sequence `value`, refused when it is below 1.
    fn try_from(value: i64) -> Result<Self, Self::Error> {
        if value < 1 {
            return Err(SeqOutOfRange { value });
        }
        Ok(Self(value))
    }
}

impl From<Seq> for i64 {
    fn from(seq: Seq) -> Self {
        seq.0
    }
}

impl FromStr for Seq {
    type Err = ParseSeqError;

    /// Reads what `i64::from_str` reads, an optional `+` or `-` and then
    /// decimal digits, and refuses a value below 1.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let value = text.parse::<i64>().map_err(ParseSeqError::NotAnInteger)?;
        Self::try_from(value).map_err(ParseSeqError::OutOfRange)
    }
}

impl fmt::Display for Seq {
    /// Writes the decimal digits as an `i64` is written, with a width,
    /// fill and alignment in the format applied as for a number.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl Serialize for Seq {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.0)
    }
}

impl<'de> Deserialize<'de> for Seq {
    /// Decodes an integer from 1 to `i64::MAX`; anything else is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = i64::deserialize(deserializer)?;
        Self::try_from(value).map_err(de::Error::custom)
    }
}

/// An integer that is not a sequence: it is below 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeqOutOfRange {
    value: i64,
}

impl SeqOutOfRange {
    /// The integer that was refused.
    #[must_use]
    pub const fn value(&self) -> i64 {
        self.value
    }
}

impl fmt::Display for SeqOutOfRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "sequence {} is below 1", self.value)
    }
}

impl std::error::Error for SeqOutOfRange {}

impl StoreError for SeqOutOfRange {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// Text that is not a sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseSeqError {
    /// The text is not a decimal integer that fits 64 signed bits; the
    /// parser's error is carried and is the error's source.
    NotAnInteger(ParseIntError),
    /// The integer is below 1; that refusal is carried, and its text is
    /// this error's text.
    OutOfRange(SeqOutOfRange),
}

impl fmt::Display for ParseSeqError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnInteger(_) => {
                formatter.write_str("not a decimal integer that fits 64 signed bits")
            }
            Self::OutOfRange(refused) => fmt::Display::fmt(refused, formatter),
        }
    }
}

impl std::error::Error for ParseSeqError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotAnInteger(cause) => Some(cause),
            Self::OutOfRange(_) => None,
        }
    }
}

impl StoreError for ParseSeqError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
