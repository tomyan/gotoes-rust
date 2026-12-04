//! Idempotency: whether an append that repeats a stored event's key is an
//! identical retry, and if it is not, how it differs.

use std::fmt;

use parse::{Document, Node};

mod number;
mod parse;
mod text;

#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

/// How an append that repeats a stored event's key differs from the stored
/// event. `Display` gives the text Go carries in `ErrIdempotencyConflict`,
/// which crosses the event server's HTTP boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdempotencyConflictReason {
    /// The schema types are not the same text: "schema type differs".
    SchemaTypeDiffers,
    /// The payloads are not the same JSON value: "payload differs".
    PayloadDiffers,
}

impl fmt::Display for IdempotencyConflictReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::SchemaTypeDiffers => "schema type differs",
            Self::PayloadDiffers => "payload differs",
        })
    }
}

/// Classifies an append that repeats a stored event's key. `None` is an
/// identical retry: the schema types are the same text and the payloads
/// are the same JSON value by [`equal_json`]. The schema type is compared
/// first, so the payloads are not read when the schema types differ.
#[must_use]
pub fn idempotency_conflict_reason(
    prepared_schema_type: &str,
    prepared_data: &[u8],
    stored_schema_type: &str,
    stored_data: &[u8],
) -> Option<IdempotencyConflictReason> {
    if prepared_schema_type != stored_schema_type {
        return Some(IdempotencyConflictReason::SchemaTypeDiffers);
    }
    if !equal_json(prepared_data, stored_data) {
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
    match (parse::document(left), parse::document(right)) {
        (Some(left), Some(right)) => same_value(&left, &right),
        _ => false,
    }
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
