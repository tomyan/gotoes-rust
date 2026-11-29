//! Appending one event: the request and response of `POST /v1/events`
//! (`PROTOCOL.md` section 4).

use gotoes::ErasureConfig;
use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use time::UtcOffset;

use crate::fields::{Fields, is_required, must_be};
use crate::time_text;

#[cfg(test)]
mod tests;

/// The body of `POST /v1/events`, and each element of a batch.
///
/// Decoding refuses a body that is not one JSON object, a field the
/// protocol does not define (`origin` among them), a field written twice, a
/// required field that is absent or `null`, an empty string in a required
/// field, a value of the wrong JSON type, and `data` that is `null`; each
/// refusal names the field. A `null` in an optional field is read as the
/// field being absent. Encoding leaves out a field that is `None`.
#[derive(Debug, Clone, Serialize)]
pub struct AppendRequest {
    /// The event ID, the last part of the idempotency key. `None` has the
    /// server generate one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The owner. A server with authorisation replaces it with the write
    /// grant's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The namespace. `None` is the store's default namespace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// The aggregate type; not empty.
    pub aggregate_type: String,
    /// The aggregate instance; not empty.
    pub aggregate_id: String,
    /// The payload's schema name; not empty.
    pub schema_type: String,
    /// The payload: any JSON value except `null`, as the bytes sent.
    pub data: Box<RawValue>,
    /// When the store may erase the event. Encoded with its time in UTC.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "erasure_in_utc"
    )]
    pub erasure: Option<ErasureConfig>,
}

impl AppendRequest {
    /// Takes the fields of section 4 from `fields` and leaves the rest.
    pub(crate) fn take_from(fields: &mut Fields) -> Result<Self, String> {
        Ok(Self {
            id: fields.optional("id", "a string")?,
            owner: fields.optional("owner", "a string")?,
            namespace: fields.optional("namespace", "a string")?,
            aggregate_type: fields.required_text("aggregate_type")?,
            aggregate_id: fields.required_text("aggregate_id")?,
            schema_type: fields.required_text("schema_type")?,
            data: data(fields)?,
            erasure: erasure(fields)?,
        })
    }
}

impl<'de> Deserialize<'de> for AppendRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read(deserializer)?;
        let request = Self::take_from(&mut fields).map_err(D::Error::custom)?;
        fields.finish().map_err(D::Error::custom)?;
        Ok(request)
    }
}

/// Takes `data`: required, and any JSON value except `null`.
fn data(fields: &mut Fields) -> Result<Box<RawValue>, String> {
    let path = fields.path("data");
    let raw = fields.take_raw("data").ok_or_else(|| is_required(&path))?;
    if raw.get() == "null" {
        return Err(format!("field `{path}` must not be null"));
    }
    Ok(raw)
}

/// Takes `erasure`, an object whose one field, `expires_at`, is optional.
fn erasure(fields: &mut Fields) -> Result<Option<ErasureConfig>, String> {
    let Some(mut inner) = fields.optional_object("erasure")? else {
        return Ok(None);
    };
    let path = inner.path("expires_at");
    let text: Option<String> = inner.optional("expires_at", "an RFC 3339 time")?;
    inner.finish()?;
    let expires_at = match text {
        Some(text) => {
            Some(time_text::parse(&text).ok_or_else(|| must_be(&path, "an RFC 3339 time"))?)
        }
        None => None,
    };
    Ok(Some(ErasureConfig { expires_at }))
}

/// Encodes `erasure` with its time converted to UTC.
#[expect(
    clippy::ref_option,
    reason = "serde's `serialize_with` calls this with a reference to the field, an &Option"
)]
fn erasure_in_utc<S: Serializer>(
    erasure: &Option<ErasureConfig>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let Some(erasure) = erasure else {
        return serializer.serialize_none();
    };
    let expires_at = match erasure.expires_at {
        Some(time) => Some(
            time.checked_to_offset(UtcOffset::UTC)
                .ok_or_else(|| S::Error::custom("the time cannot be written as RFC 3339 in UTC"))?,
        ),
        None => None,
    };
    ErasureConfig { expires_at }.serialize(serializer)
}

/// The body of a 200 response to `POST /v1/events`.
///
/// Decoding refuses a body that is not one JSON object, and a `seq` that is
/// absent, `null` or not an integer. It ignores a field the protocol does
/// not define: section 2 has a server refuse one and says nothing of a
/// client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AppendResponse {
    /// The sequence of the stored event.
    pub seq: i64,
    /// True when the key already held an event with the same schema type
    /// and the same data, and `seq` is that event's. Absent from JSON when
    /// false.
    #[serde(skip_serializing_if = "is_false")]
    pub existing: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` calls this with a reference to the field"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl<'de> Deserialize<'de> for AppendResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read(deserializer)?;
        let seq = fields.required("seq", "an integer");
        let existing = fields.optional("existing", "true or false");
        Ok(Self {
            seq: seq.map_err(D::Error::custom)?,
            existing: existing.map_err(D::Error::custom)?.unwrap_or(false),
        })
    }
}
