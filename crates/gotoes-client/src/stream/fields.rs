//! How section 2 of `PROTOCOL.md` reads the values of a response: a JSON
//! object's fields, an integer, a sequence and a time.

use std::collections::HashMap;

use gotoes::ErasureConfig;
use gotoes_protocol::MAX_SEQUENCE;
use serde_json::value::RawValue;

/// The fields of a JSON object, read as section 2 reads a response: a
/// field written twice is its last value.
pub(super) type Fields = HashMap<String, Box<RawValue>>;

/// The fields of `raw`, when it is a JSON object.
pub(super) fn object(raw: &RawValue) -> Option<Fields> {
    serde_json::from_str(raw.get()).ok()
}

/// The field `name` of `fields`, `None` when it is absent or null.
pub(super) fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a RawValue> {
    fields
        .get(name)
        .map(AsRef::as_ref)
        .filter(|value| value.get() != "null")
}

/// `raw` as an integer of section 2: digits only, with no fraction,
/// exponent or sign.
pub(super) fn integer(raw: &RawValue) -> Option<u64> {
    digits(raw.get())
}

/// `raw` as an integer of section 2 from 0 to [`MAX_SEQUENCE`].
pub(super) fn sequence(raw: &RawValue) -> Option<i64> {
    integer(raw).and_then(up_to_max_sequence)
}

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

/// `raw` as a time, read by the rules of the `gotoes` crate (`MAPPING.md`,
/// "times in JSON"), which are private to it: through [`ErasureConfig`],
/// its one public type that reads a single time.
pub(super) fn time(raw: &RawValue) -> Option<time::OffsetDateTime> {
    if !raw.get().starts_with('"') {
        return None;
    }
    let object = format!(r#"{{"expires_at":{}}}"#, raw.get());
    serde_json::from_str::<ErasureConfig>(&object)
        .ok()?
        .expires_at
}
