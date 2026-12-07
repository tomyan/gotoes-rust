//! Idempotency: whether an append that repeats a stored event's key is an
//! identical retry, and if it is not, how it differs.

use std::fmt;
use std::str::FromStr;

use parse::{Document, Node};

use crate::error::{StoreError, StoreErrorKind};

mod number;
mod parse;
mod text;

#[cfg(test)]
mod reason_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

/// How an append that repeats a stored event's key differs from the stored
/// event. `Display` gives the text Go carries in `ErrIdempotencyConflict`,
/// which crosses the event server's HTTP boundary, and `FromStr` reads it.
///
/// # Examples
///
/// ```
/// use gotoes::IdempotencyConflictReason;
///
/// let reason: IdempotencyConflictReason = "payload differs".parse()?;
/// assert_eq!(reason, IdempotencyConflictReason::PayloadDiffers);
/// assert_eq!(reason.as_str(), "payload differs");
/// # Ok::<(), gotoes::ParseConflictReasonError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdempotencyConflictReason {
    /// The schema types are not the same text: "schema type differs".
    SchemaTypeDiffers,
    /// The payloads are not the same JSON value: "payload differs".
    PayloadDiffers,
}

impl IdempotencyConflictReason {
    /// Every reason, in Go's declaration order.
    const ALL: [Self; 2] = [Self::SchemaTypeDiffers, Self::PayloadDiffers];

    /// The reason's text: the string Go's constant holds.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SchemaTypeDiffers => "schema type differs",
            Self::PayloadDiffers => "payload differs",
        }
    }
}

impl fmt::Display for IdempotencyConflictReason {
    /// Writes the text as a string is written: a width, fill, alignment or
    /// precision in the format is applied, as Go applies them to its
    /// string constant.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}

impl FromStr for IdempotencyConflictReason {
    type Err = ParseConflictReasonError;

    /// The reason whose text is exactly `text`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let known = Self::ALL.into_iter().find(|reason| reason.as_str() == text);
        known.ok_or_else(|| ParseConflictReasonError(text.to_owned()))
    }
}

/// A string that is not the text of an [`IdempotencyConflictReason`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseConflictReasonError(String);

impl fmt::Display for ParseConflictReasonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown idempotency conflict reason {:?}",
            self.0
        )
    }
}

impl std::error::Error for ParseConflictReasonError {}

impl StoreError for ParseConflictReasonError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// What the idempotency classification reads of one side: an event's
/// schema type and its encoded payload. Go reads these two fields of its
/// `PreparedEvent` and `StoredEventContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventContent<'a> {
    /// The payload's schema type.
    pub schema_type: &'a str,
    /// The payload's JSON.
    pub data: &'a [u8],
}

/// Classifies an append that repeats a stored event's key. `None` is an
/// identical retry: the schema types are the same text and the payloads
/// are the same JSON value by [`equal_json`]. The schema type is compared
/// first, so the payloads are not read when the schema types differ.
///
/// # Examples
///
/// A carrier's quote sent again with a different price:
///
/// ```
/// use gotoes::{EventContent, IdempotencyConflictReason, idempotency_conflict_reason};
///
/// let stored = EventContent { schema_type: "quote_received_v1", data: br#"{"price":"12.50"}"# };
/// let retry = EventContent { schema_type: "quote_received_v1", data: br#"{ "price": "12.50" }"# };
/// let changed = EventContent { schema_type: "quote_received_v1", data: br#"{"price":"13.00"}"# };
/// assert_eq!(idempotency_conflict_reason(retry, stored), None);
/// assert_eq!(
///     idempotency_conflict_reason(changed, stored),
///     Some(IdempotencyConflictReason::PayloadDiffers),
/// );
/// ```
#[must_use]
pub fn idempotency_conflict_reason(
    prepared: EventContent<'_>,
    stored: EventContent<'_>,
) -> Option<IdempotencyConflictReason> {
    if prepared.schema_type != stored.schema_type {
        return Some(IdempotencyConflictReason::SchemaTypeDiffers);
    }
    if !equal_json(prepared.data, stored.data) {
        return Some(IdempotencyConflictReason::PayloadDiffers);
    }
    None
}

/// Reports whether `left` and `right` are the same JSON value: the
/// comparison behind [`IdempotencyConflictReason::PayloadDiffers`]. The
/// answer is the one Go's `EqualJSON` gives:
///
/// - Either side that is not exactly one JSON value, with only white space
///   around it, is unequal to everything, itself included. A value nested
///   more than 10000 levels deep is not one Go reads.
/// - The order of an object's keys and the white space between values make
///   no difference. Of a key written more than once, the last value counts.
/// - Numbers are equal when they are the same number exactly, however they
///   are written: `1`, `1.0` and `1e0` are equal, and `9007199254740992`
///   and `9007199254740993` are not. Zero is zero whatever its sign and
///   exponent: `-0` and `0e1000001` equal `0`.
/// - A number Go's `math/big` refuses is equal only to a number written
///   with the same characters. It refuses two kinds. One is an exponent
///   that does not fit a signed 64-bit integer, even when the digits are
///   all zero: `0e9223372036854775808` does not equal `0`. The other is a
///   number that is not zero and whose exponent, less the count of digits
///   after its point, is beyond a million either way: `1e1000001` equals
///   neither `1E1000001` nor `10e1000000`, while `1.0e1000001`, whose
///   exponent less one digit is a million, equals `10e1000000`.
/// - Strings are equal when they decode to the same characters, so an
///   escape and the character it stands for are equal. No Unicode
///   normalisation is applied. Bytes that are not UTF-8, and surrogate
///   escapes that are not a pair, decode to U+FFFD.
#[must_use]
pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
    let Some(left) = parse::document(left) else {
        return false;
    };
    parse::document(right).is_some_and(|right| same_value(&left, &right))
}

/// Compares two values node by node. `pending` holds the pairs of nodes
/// still to compare.
fn same_value(left: &Document, right: &Document) -> bool {
    let mut pending = vec![(left.root, right.root)];
    while let Some((left_node, right_node)) = pending.pop() {
        match (&left.nodes[left_node], &right.nodes[right_node]) {
            (Node::Null, Node::Null) => {}
            (Node::Bool(left), Node::Bool(right)) if left == right => {}
            (Node::Text(left), Node::Text(right)) if left == right => {}
            (Node::Number(left), Node::Number(right)) if left == right => {}
            (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
                pending.extend(left.iter().copied().zip(right.iter().copied()));
            }
            (Node::Object(left), Node::Object(right)) if left.keys().eq(right.keys()) => {
                pending.extend(left.values().copied().zip(right.values().copied()));
            }
            _ => return false,
        }
    }
    true
}
