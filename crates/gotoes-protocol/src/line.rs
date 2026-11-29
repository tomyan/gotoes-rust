//! The lines of the historical query response (`PROTOCOL.md`, section 6):
//! newline-delimited JSON, one value per line.

use gotoes::Event;
use std::fmt;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::{Error as _, SerializeMap};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::strict_value::Strict;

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
/// `{"error": {...}}`. Decoding refuses anything but an object with
/// exactly one of the three fields: no field, two of them, one written
/// twice, any other field, `{"done": false}`, and a field whose value is
/// `null`, which is not read as absent here.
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
///
/// Decoding refuses anything but an object, an object without `kind` or
/// `message` as strings, and a field written twice, in the object or in
/// any object inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineErrorBody {
    /// The machine-readable kind, for example `store_closed`.
    pub kind: String,
    /// Text for people. It must not be parsed.
    pub message: String,
    /// Every other field of the object. Encoding refuses a body in which
    /// this holds `kind` or `message`.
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

/// What a line that does not hold exactly one field is refused with.
const ONE_FIELD: &str = "a line holds exactly one field: `event`, `done` or `error`";

struct LineVisitor;

impl<'de> Visitor<'de> for LineVisitor {
    type Value = QueryLine;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a response line object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<QueryLine, A::Error> {
        let mut line = None;
        while let Some(name) = fields.next_key::<String>()? {
            let read = match name.as_str() {
                "event" => QueryLine::Event(fields.next_value()?),
                "done" => done(fields.next_value()?)?,
                "error" => QueryLine::Error(fields.next_value()?),
                _ => return Err(A::Error::custom(format!("unknown field `{name}`"))),
            };
            if line.replace(read).is_some() {
                return Err(A::Error::custom(ONE_FIELD));
            }
        }
        line.ok_or_else(|| A::Error::custom(ONE_FIELD))
    }
}

/// The line `{"done": true}`. The field holds no other value.
fn done<E: serde::de::Error>(value: bool) -> Result<QueryLine, E> {
    if value {
        Ok(QueryLine::Done)
    } else {
        Err(E::custom("`done` must be true"))
    }
}

impl<'de> Deserialize<'de> for QueryLine {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(LineVisitor)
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

struct ErrorBodyVisitor;

impl<'de> Visitor<'de> for ErrorBodyVisitor {
    type Value = LineErrorBody;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an error object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<LineErrorBody, A::Error> {
        let (mut kind, mut message, mut fields) = (None, None, Map::new());
        while let Some(name) = map.next_key::<String>()? {
            let duplicate = match name.as_str() {
                "kind" => kind.replace(map.next_value()?).is_some(),
                "message" => message.replace(map.next_value()?).is_some(),
                _ => {
                    let Strict(value) = map.next_value()?;
                    fields.insert(name.clone(), value).is_some()
                }
            };
            if duplicate {
                return Err(A::Error::custom(format!("duplicate field `{name}`")));
            }
        }
        Ok(LineErrorBody {
            kind: kind.ok_or_else(|| A::Error::missing_field("kind"))?,
            message: message.ok_or_else(|| A::Error::missing_field("message"))?,
            fields,
        })
    }
}

impl<'de> Deserialize<'de> for LineErrorBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ErrorBodyVisitor)
    }
}
