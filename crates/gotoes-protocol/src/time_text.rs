//! Times in JSON, by the rules of the `gotoes` crate.
//!
//! The `gotoes` crate decodes and encodes a time as Go's `time.Time` does
//! (`MAPPING.md`, "times in JSON"), in a module that is private to it. The
//! one public item that uses that module on a single time is
//! [`ErasureConfig`], so this module decodes and encodes a time through an
//! `ErasureConfig`. That keeps one set of rules for times. Encoding
//! converts the time to UTC first, as `PROTOCOL.md` section 2 has times in
//! UTC.

use gotoes::ErasureConfig;
use serde::Serializer;
use serde::ser::Error as _;
use serde_json::Value;
use time::{OffsetDateTime, UtcOffset};

use crate::fields::{Fields, must_be};

#[cfg(test)]
mod tests;

/// The name of [`ErasureConfig`]'s one field in JSON.
const FIELD: &str = "expires_at";

/// Parses an RFC 3339 time. `None` when `text` is not one.
pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
    let object = Value::Object(
        [(FIELD.to_owned(), Value::from(text))]
            .into_iter()
            .collect(),
    );
    serde_json::from_value::<ErasureConfig>(object)
        .ok()?
        .expires_at
}

/// What a time field must be, in the words of a refusal.
pub(crate) const EXPECTED: &str = "an RFC 3339 time";

/// Parses `text`, the value of the field at `path`, as an RFC 3339 time.
/// Refuses text that is not one, naming `path`.
pub(crate) fn read(path: &str, text: &str) -> Result<OffsetDateTime, String> {
    parse(text).ok_or_else(|| must_be(path, EXPECTED))
}

/// Takes a required field that must be an RFC 3339 time.
pub(crate) fn required(fields: &mut Fields, name: &str) -> Result<OffsetDateTime, String> {
    let text: String = fields.required(name, EXPECTED)?;
    read(&fields.path(name), &text)
}

/// The refusal of a time that cannot be written as RFC 3339 in UTC.
const NOT_IN_UTC: &str = "the time cannot be written as RFC 3339 in UTC";

/// `value` converted to UTC. Refuses, with [`NOT_IN_UTC`], a time whose
/// date in UTC is outside the dates `time` holds.
pub(crate) fn in_utc(value: OffsetDateTime) -> Result<OffsetDateTime, String> {
    value
        .checked_to_offset(UtcOffset::UTC)
        .ok_or_else(|| NOT_IN_UTC.to_owned())
}

/// The time as an RFC 3339 string in UTC. `None` for a time the encoding
/// cannot hold: a year above 9999.
pub(crate) fn format(value: OffsetDateTime) -> Option<String> {
    let erasure = ErasureConfig {
        expires_at: Some(in_utc(value).ok()?),
    };
    let encoded = serde_json::to_value(&erasure).ok()?;
    Some(encoded.get(FIELD)?.as_str()?.to_owned())
}

/// Encodes a time as [`format`] writes it.
pub(crate) fn serialize<S: Serializer>(
    value: &OffsetDateTime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match format(*value) {
        Some(text) => serializer.serialize_str(&text),
        None => Err(S::Error::custom(NOT_IN_UTC)),
    }
}
