//! Appending one event: the request and response of `POST /v1/events`
//! (`PROTOCOL.md` section 4).

use gotoes::{ErasureConfig, Seq};
use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

use crate::fields::{Fields, is_required, issued_sequence, sequence_range};
use crate::time_text;

#[cfg(test)]
mod response_tests;
#[cfg(test)]
mod tests;

/// The body of `POST /v1/events`, and each element of a batch.
///
/// Decoding refuses a body that is not one JSON object, a field the
/// protocol does not define (`origin` among them), a field written twice, a
/// required field that is absent or `null`, an empty string in a required
/// field, a `schema_type` holding a carriage return or a line feed, a value
/// of the wrong JSON type, and `data` that is `null`; each refusal names
/// the field. A `null` in an optional field is read as the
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
    /// The payload's schema name; not empty, and with no carriage return
    /// or line feed.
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
            schema_type: schema_type(fields)?,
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

/// Takes `schema_type`: required, not empty, and with no carriage return
/// or line feed, which could not be written into a stream frame
/// (`PROTOCOL.md` section 4, decision E3).
fn schema_type(fields: &mut Fields) -> Result<String, String> {
    let schema_type = fields.required_text("schema_type")?;
    if schema_type.contains(['\r', '\n']) {
        let path = fields.path("schema_type");
        return Err(format!(
            "field `{path}` must not hold a carriage return or a line feed"
        ));
    }
    Ok(schema_type)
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
    let text: Option<String> = inner.optional("expires_at", time_text::EXPECTED)?;
    // The unknown fields are refused before the text is parsed, so the
    // field is taken as a string here and parsed after `finish`.
    inner.finish()?;
    let expires_at = text.map(|text| time_text::read(&path, &text)).transpose()?;
    Ok(Some(match expires_at {
        Some(time) => ErasureConfig::at(time),
        None => ErasureConfig::default(),
    }))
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
    let in_utc = match erasure.expires_at {
        Some(time) => ErasureConfig::at(time_text::in_utc(time).map_err(S::Error::custom)?),
        None => ErasureConfig::default(),
    };
    in_utc.serialize(serializer)
}

/// The body of a 200 response to `POST /v1/events`.
///
/// Decoding refuses a body that is not one JSON object, and a `seq` that is
/// absent, `null`, not a JSON integer (`7.0`, `1e0` and `-0` are not), or
/// outside 1 to [`MAX_SEQUENCE`](crate::MAX_SEQUENCE). It ignores a field the protocol
/// does not define and reads a field written twice as its last value
/// (`PROTOCOL.md` section 2). An append whose key already
/// holds an event is not a 200: it is an error body of kind
/// `event_already_exists` or `idempotency_conflict`.
///
/// `#[non_exhaustive]`: a server may add response fields (section 2). A
/// server makes one with `From<Seq>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AppendResponse {
    /// The sequence of the stored event.
    pub seq: Seq,
}

impl From<Seq> for AppendResponse {
    /// The response for the event stored at `seq`.
    fn from(seq: Seq) -> Self {
        Self { seq }
    }
}

impl<'de> Deserialize<'de> for AppendResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read_response(deserializer)?;
        let path = fields.path("seq");
        let seq = fields
            .required("seq", &sequence_range())
            .map_err(D::Error::custom)?;
        Ok(Self {
            seq: issued_sequence(&path, seq).map_err(D::Error::custom)?,
        })
    }
}
