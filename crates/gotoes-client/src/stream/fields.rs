//! How section 2 of `PROTOCOL.md` reads the values of a response: a JSON
//! object's fields and a sequence. A start line's and a start frame's
//! values are read by `gotoes_protocol`'s start types (slice SQ4).

use std::collections::HashMap;

use gotoes_protocol::MAX_SEQUENCE;
use serde_json::value::RawValue;

/// The fields of a JSON object, read as section 2 reads a response: a
/// field written twice is its last value.
pub(super) type Fields = HashMap<String, Box<RawValue>>;

/// `text` as an integer from 0 to [`MAX_SEQUENCE`]: decimal digits only,
/// as section 2 writes an integer that is not negative.
pub(super) fn sequence_text(text: &str) -> Option<i64> {
    digits(text).and_then(up_to_max_sequence)
}

/// `text` as decimal digits only. An empty text has only digits and does
/// not parse.
fn digits(text: &str) -> Option<u64> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `value` when it is at most [`MAX_SEQUENCE`].
fn up_to_max_sequence(value: u64) -> Option<i64> {
    i64::try_from(value)
        .ok()
        .filter(|value| *value <= MAX_SEQUENCE)
}
