//! The body of `GET /v1/health` (`PROTOCOL.md` section 9).

use gotoes::{Health, HealthCondition, HealthReason, HealthState};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use time::OffsetDateTime;

use crate::fields::{Fields, must_be};
use crate::time_text;
use crate::wire_name::{self, WireName};

#[cfg(test)]
mod tests;

/// A store's health as the server reports it. The status is 200 when
/// `state` is `ok` or `degraded` and 503 when it is `failed`.
///
/// A `state` or `condition` this crate knows decodes to a known
/// [`WireName`]; any other text, the empty string among them, is kept, since
/// Go adds conditions over time (W12). Times
/// are encoded in UTC. Decoding refuses a body that is not one JSON object,
/// and a field that is absent, `null`, of the wrong JSON type or not an
/// RFC 3339 time. `reasons` may be absent or `null`, which is read as no
/// reasons. It ignores a field the protocol does not define and reads a
/// field written twice as its last value.
///
/// # Examples
///
/// ```
/// use gotoes::{Health, HealthCondition, HealthReason, HealthState};
/// use gotoes_protocol::{HealthResponse, WireName};
/// use time::OffsetDateTime;
///
/// let since = OffsetDateTime::UNIX_EPOCH;
/// let reason = HealthReason::new(
///     HealthCondition::ReaderFailing,
///     since,
///     "the shared reader of table quotes cannot read".to_owned(),
/// );
/// let health = Health::new(HealthState::Degraded, vec![reason], since);
/// let response = HealthResponse::from(&health);
/// assert_eq!(response.state, WireName::from(HealthState::Degraded));
/// assert_eq!(
///     serde_json::to_string(&response)?,
///     r#"{"state":"degraded","since":"1970-01-01T00:00:00Z","reasons":[{"condition":"reader_failing","since":"1970-01-01T00:00:00Z","detail":"the shared reader of table quotes cannot read"}]}"#
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// `#[non_exhaustive]`: a server may add response fields (section 2). A
/// server makes one with `From<&gotoes::Health>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct HealthResponse {
    /// The overall state: `ok`, `degraded`, `failed`, or a state this crate
    /// does not know.
    pub state: WireName<HealthState>,
    /// When `state` last changed.
    #[serde(serialize_with = "time_text::serialize")]
    pub since: OffsetDateTime,
    /// One entry for each condition that holds; empty when `state` is `ok`.
    pub reasons: Vec<HealthEntry>,
}

/// One condition that holds.
///
/// `#[non_exhaustive]`, as [`HealthResponse`] is; made with
/// `From<&gotoes::HealthReason>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct HealthEntry {
    /// The condition: one of Go's `HealthCondition` values, or one this
    /// crate does not know.
    pub condition: WireName<HealthCondition>,
    /// When the condition began.
    #[serde(serialize_with = "time_text::serialize")]
    pub since: OffsetDateTime,
    /// A sentence naming what the condition is about. It may be empty.
    pub detail: String,
}

impl From<&Health> for HealthResponse {
    /// The store's health as the server reports it: its state, its time
    /// and each reason, every name known.
    fn from(health: &Health) -> Self {
        Self {
            state: WireName::from(health.state),
            since: health.since,
            reasons: health.reasons.iter().map(HealthEntry::from).collect(),
        }
    }
}

impl From<&HealthReason> for HealthEntry {
    /// The reason's condition, time and detail.
    fn from(reason: &HealthReason) -> Self {
        Self {
            condition: WireName::from(reason.condition),
            since: reason.since,
            detail: reason.detail.clone(),
        }
    }
}

impl<'de> Deserialize<'de> for HealthResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read_response(deserializer)?;
        response(&mut fields).map_err(D::Error::custom)
    }
}

fn response(fields: &mut Fields) -> Result<HealthResponse, String> {
    let state = wire_name::read(fields.required("state", "a string")?);
    let since = time(fields, "since")?;
    let reasons = fields.objects("reasons")?.into_iter().flatten();
    let reasons = reasons
        .map(|object| entry(object?))
        .collect::<Result<_, _>>()?;
    Ok(HealthResponse {
        state,
        since,
        reasons,
    })
}

fn entry(mut fields: Fields) -> Result<HealthEntry, String> {
    Ok(HealthEntry {
        condition: wire_name::read(fields.required("condition", "a string")?),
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
