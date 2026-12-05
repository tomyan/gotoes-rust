//! A name sent on the wire that a client must accept even when it does not
//! know it: a health `state` or `condition` (`PROTOCOL.md` section 9) and
//! the `reason` of an `idempotency_conflict` (section 10). Decision W12.

use std::fmt;

use gotoes::{HealthCondition, HealthState, IdempotencyConflictReason};
use serde::{Serialize, Serializer};

#[cfg(test)]
mod tests;

/// A name as it crosses the wire: one this crate knows as a value of `T`,
/// or any other text, which a newer server may send.
///
/// Decoding gives a known value for every name this crate knows for `T`,
/// and keeps any other text, the empty string among them. A caller makes
/// one from a known value with `From`; other text comes only from
/// decoding, so two names are equal exactly when their text is. Encoding
/// writes the name as a JSON string.
///
/// # Examples
///
/// ```
/// use gotoes::HealthCondition;
/// use gotoes_protocol::{HealthResponse, WireName};
///
/// let known = WireName::from(HealthCondition::ReaderFailing);
/// assert_eq!(known.known(), Some(&HealthCondition::ReaderFailing));
/// assert_eq!(known.to_string(), "reader_failing");
///
/// // A condition a newer server reports about a carrier's quotes.
/// let body = r#"{"state":"degraded","since":"2026-12-03T09:30:00Z",
///     "reasons":[{"condition":"quotes_stale","since":"2026-12-03T09:30:00Z","detail":""}]}"#;
/// let response: HealthResponse = serde_json::from_str(body)?;
/// let other = &response.reasons[0].condition;
/// assert_eq!(other.known(), None);
/// assert_eq!(other.to_string(), "quotes_stale");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WireName<T>(Name<T>);

/// What a [`WireName`] holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Name<T> {
    /// A name this crate knows.
    Known(T),
    /// Any other name, as the text sent.
    Other(String),
}

impl<T> WireName<T> {
    /// The known value; `None` for a name this crate does not know.
    #[must_use]
    pub const fn known(&self) -> Option<&T> {
        match &self.0 {
            Name::Known(value) => Some(value),
            Name::Other(_) => None,
        }
    }
}

impl<T> From<T> for WireName<T> {
    fn from(value: T) -> Self {
        Self(Name::Known(value))
    }
}

impl<T: fmt::Display> fmt::Display for WireName<T> {
    /// Writes the known value as its `Display` writes it, or the text as a
    /// string is written: a width, fill, alignment or precision in the
    /// format is applied, as `HealthState` and `HealthCondition` apply them.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Name::Known(value) => fmt::Display::fmt(value, formatter),
            Name::Other(text) => formatter.pad(text),
        }
    }
}

impl<T: fmt::Display> Serialize for WireName<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// A type whose values have names on the wire.
pub(crate) trait KnownName: Sized {
    /// The value named exactly `name`.
    fn from_name(name: &str) -> Option<Self>;
}

impl KnownName for HealthState {
    fn from_name(name: &str) -> Option<Self> {
        name.parse().ok()
    }
}

impl KnownName for HealthCondition {
    fn from_name(name: &str) -> Option<Self> {
        name.parse().ok()
    }
}

impl KnownName for IdempotencyConflictReason {
    /// The reason whose `Display` is `name`, of the two Go defines,
    /// `store.IdempotencySchemaTypeReason` and
    /// `store.IdempotencyPayloadReason`. `IdempotencyConflictReason` has no
    /// `FromStr`, so the two are listed here (`TIDY.md`, slice I2).
    fn from_name(name: &str) -> Option<Self> {
        [Self::SchemaTypeDiffers, Self::PayloadDiffers]
            .into_iter()
            .find(|reason| reason.to_string() == name)
    }
}

/// The name `text` read as a value of `T` when this crate knows it.
pub(crate) fn read<T: KnownName>(text: String) -> WireName<T> {
    WireName(match T::from_name(&text) {
        Some(value) => Name::Known(value),
        None => Name::Other(text),
    })
}
