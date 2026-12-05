//! The body of every response with a status of 400 or above
//! (`PROTOCOL.md` section 10): `{"error": {"kind": ..., "message": ...}}`
//! with the extra fields of the kind beside them.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};
use http::StatusCode;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::fields::{Fields, is_required};

#[cfg(test)]
mod decode_tests;
mod kind;
#[cfg(test)]
mod tests;

pub use kind::ErrorKind;

/// An error as it crosses the wire: its kind, which a client turns back
/// into the typed error, and a message for people, which is not parsed.
///
/// Encoding writes `kind`, `message` and the kind's extra fields inside
/// `error`. Decoding needs the response's status, which the body does not
/// hold, so it is [`ErrorBody::decode`] and not a `Deserialize`.
///
/// `#[non_exhaustive]`: a server may add response fields (section 2). It is
/// made with [`ErrorBody::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ErrorBody {
    /// The machine-readable kind, with its extra fields.
    pub kind: ErrorKind,
    /// The message, for people.
    pub message: String,
}

impl ErrorBody {
    /// The body of an error of kind `kind`, with `message` for people.
    #[must_use]
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// Decodes the body of a response whose status is `status`.
    ///
    /// The kind decides the result and the status does not: a kind this
    /// crate knows decodes to its variant whatever `status` is, and any
    /// other kind decodes to [`ErrorKind::Unknown`] with `status` and the
    /// kind's text, which may be empty. A field the protocol does not define
    /// is ignored, and a field written twice is read as its last value.
    ///
    /// # Errors
    ///
    /// An [`ErrorDecodeError`] when the body is not one JSON object holding
    /// an `error` object with a string `kind`, a string
    /// `message` and, for a kind this crate knows, the kind's extra fields
    /// with the right JSON types.
    pub fn decode(status: StatusCode, body: &[u8]) -> Result<Self, ErrorDecodeError> {
        let Body(mut outer) = serde_json::from_slice(body).map_err(|error| ErrorDecodeError {
            message: error.to_string(),
        })?;
        detail(status, &mut outer).map_err(|message| ErrorDecodeError { message })
    }
}

/// The whole body, as its fields.
struct Body(Fields);

impl<'de> Deserialize<'de> for Body {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Fields::read_response(deserializer).map(Self)
    }
}

/// Reads the `error` object of the body.
fn detail(status: StatusCode, outer: &mut Fields) -> Result<ErrorBody, String> {
    let absent = is_required(&outer.path("error"));
    let mut fields = outer.optional_object("error")?.ok_or(absent)?;
    let name: String = fields.required("kind", "a string")?;
    let message = fields.required("message", "a string")?;
    let kind = ErrorKind::read(status, &name, &mut fields)?;
    Ok(ErrorBody { kind, message })
}

impl Serialize for ErrorBody {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("error", &Detail(self))?;
        map.end()
    }
}

/// The object under `error`.
struct Detail<'a>(&'a ErrorBody);

impl Serialize for Detail<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let extra = self.0.kind.extra_fields();
        let mut map = serializer.serialize_map(Some(2 + extra.len()))?;
        map.serialize_entry("kind", self.0.kind.name())?;
        map.serialize_entry("message", &self.0.message)?;
        for (name, value) in extra {
            map.serialize_entry(name, &value)?;
        }
        map.end()
    }
}

impl fmt::Display for ErrorKind {
    /// Writes [`ErrorKind::name`] as a string is written: a width, fill,
    /// alignment or precision in the format is applied.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.name())
    }
}

/// A response body that is not an error body of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorDecodeError {
    message: String,
}

impl fmt::Display for ErrorDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "not an error body: {}", self.message)
    }
}

impl std::error::Error for ErrorDecodeError {}

impl StoreError for ErrorDecodeError {
    /// [`StoreErrorKind::Other`]: a malformed body stands for none of Go's
    /// error values.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
