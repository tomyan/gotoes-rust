//! The body of `GET /v1/health` (`PROTOCOL.md` section 9).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::fields::{Fields, must_be};
use crate::time_text;

#[cfg(test)]
mod tests;

/// A store's health as the server reports it. The status is 200 when
/// `state` is `ok` or `degraded` and 503 when it is `failed`.
///
/// `state` and each `condition` are held as the text sent: this type does
/// not check them against the values Go defines. Times are encoded in UTC.
/// Decoding refuses a body that is not one JSON object, a field that is
/// absent, `null`, of the wrong JSON type or not an RFC 3339 time; an empty
/// `state` or `condition` is kept, as any other text is. `reasons` may be
/// absent or `null`, which is read as no reasons. It ignores a field the
/// protocol does not define and reads a field written twice as its last
/// value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HealthResponse {
    /// The overall state: `ok`, `degraded` or `failed`.
    pub state: String,
    /// When `state` last changed.
    #[serde(serialize_with = "time_text::serialize")]
    pub since: OffsetDateTime,
    /// One entry for each condition that holds; empty when `state` is `ok`.
    pub reasons: Vec<HealthReason>,
}

/// One condition that holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HealthReason {
    /// The condition's name: one of the Go `HealthCondition` values.
    pub condition: String,
    /// When the condition began.
    #[serde(serialize_with = "time_text::serialize")]
    pub since: OffsetDateTime,
    /// A sentence naming what the condition is about. It may be empty.
    pub detail: String,
}

impl<'de> Deserialize<'de> for HealthResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read_response(deserializer)?;
        response(&mut fields).map_err(D::Error::custom)
    }
}

fn response(fields: &mut Fields) -> Result<HealthResponse, String> {
    let state = fields.required("state", "a string")?;
    let since = time(fields, "since")?;
    let elements = fields.list("reasons")?.unwrap_or_default();
    let reading = fields.reading();
    let reason =
        |(path, raw): &(String, Box<RawValue>)| reason(Fields::of_value(path, raw, reading)?);
    let reasons = elements.iter().map(reason).collect::<Result<_, _>>()?;
    Ok(HealthResponse {
        state,
        since,
        reasons,
    })
}

fn reason(mut fields: Fields) -> Result<HealthReason, String> {
    Ok(HealthReason {
        condition: fields.required("condition", "a string")?,
        since: time(&mut fields, "since")?,
        detail: fields.required("detail", "a string")?,
    })
}

/// Takes a required field that must be an RFC 3339 time.
fn time(fields: &mut Fields, name: &str) -> Result<OffsetDateTime, String> {
    let expected = "an RFC 3339 time";
    let text: String = fields.required(name, expected)?;
    time_text::parse(&text).ok_or_else(|| must_be(&fields.path(name), expected))
}
