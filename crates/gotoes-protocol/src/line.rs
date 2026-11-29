//! The lines of the historical query response (`PROTOCOL.md`, section 6):
//! newline-delimited JSON, one value per line.

use gotoes::Event;
use serde::de::Error as _;
use serde::ser::{Error as _, SerializeMap};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::object_only::ObjectOnly;

#[cfg(test)]
mod tests;

/// One line of the historical query response.
///
/// The response is zero or more `Event` lines and then one final line:
/// `Done` when the store's stream ended, `Error` when the store returned
/// an error after the response began. A response that ends with neither
/// final line was cut off: a client must report that as an error and must
/// not treat the events it received as the whole result. This type cannot
/// see the end of a response, so that rule is the client's to apply.
///
/// The JSON forms are `{"event": {...}}`, `{"done": true}` and
/// `{"error": {...}}`. Decoding refuses an object that does not hold
/// exactly one of the three, `{"done": false}`, and any other field.
#[derive(Debug, Clone)]
pub enum QueryLine {
    /// An event the query selected, in the form of `PROTOCOL.md`, section 8.
    Event(Event),
    /// The store's stream ended: every selected event has been sent.
    Done,
    /// The store returned an error after the response began.
    Error(LineErrorBody),
}

/// An error as `PROTOCOL.md`, section 10 writes it:
/// `{"kind": "...", "message": "...", ...}`.
///
/// A minimal form for the lines of this module: the kind is text, and the
/// fields a kind adds (`sequence`, `reason` and the others) are kept as
/// JSON. The error kinds are ported separately (slice W1).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(remote = "Self")]
pub struct LineErrorBody {
    /// The machine-readable kind, for example `store_closed`.
    pub kind: String,
    /// Text for people. It must not be parsed.
    pub message: String,
    /// Every other field of the object. Encoding refuses a body in which
    /// this holds `kind` or `message`.
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}

impl QueryLine {
    /// The JSON text of this line, without the line feed that ends it.
    ///
    /// # Errors
    ///
    /// Returns an error when the text would hold a line feed or a carriage
    /// return, which is the case when an event's stored payload holds one
    /// between its tokens; when an error body's `fields` holds `kind` or
    /// `message`; and when an event does not encode.
    pub fn to_line(&self) -> Result<String, serde_json::Error> {
        let line = serde_json::to_string(self)?;
        if line.contains(['\n', '\r']) {
            return Err(<serde_json::Error as serde::ser::Error>::custom(
                "the line would hold a line feed or carriage return: the event's payload has one",
            ));
        }
        Ok(line)
    }
}

impl Serialize for QueryLine {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut object = serializer.serialize_map(Some(1))?;
        match self {
            Self::Event(event) => object.serialize_entry("event", event)?,
            Self::Done => object.serialize_entry("done", &true)?,
            Self::Error(body) => object.serialize_entry("error", body)?,
        }
        object.end()
    }
}

/// The object a line decodes from. `null` is read as absent.
#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
struct WireLine {
    event: Option<Event>,
    done: Option<bool>,
    error: Option<LineErrorBody>,
}

impl<'de> Deserialize<'de> for QueryLine {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = WireLine::deserialize(ObjectOnly(deserializer))?;
        match (wire.event, wire.done, wire.error) {
            (Some(event), None, None) => Ok(Self::Event(event)),
            (None, Some(true), None) => Ok(Self::Done),
            (None, None, Some(body)) => Ok(Self::Error(body)),
            _ => Err(D::Error::custom(
                "a line holds exactly one of `event`, `done` with the value true, and `error`",
            )),
        }
    }
}

impl Serialize for LineErrorBody {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.fields.contains_key("kind") || self.fields.contains_key("message") {
            return Err(S::Error::custom(
                "an error body's `fields` must not hold `kind` or `message`",
            ));
        }
        let mut object = serializer.serialize_map(Some(2 + self.fields.len()))?;
        object.serialize_entry("kind", &self.kind)?;
        object.serialize_entry("message", &self.message)?;
        for (name, value) in &self.fields {
            object.serialize_entry(name, value)?;
        }
        object.end()
    }
}

impl<'de> Deserialize<'de> for LineErrorBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize(ObjectOnly(deserializer))
    }
}
