//! Reading a JSON object field by field.
//!
//! `PROTOCOL.md` section 2 has a server refuse a body with a field the
//! document does not define, naming the field, treat `null` as absent and
//! refuse an empty string where a non-empty one is required. A derived
//! decoder names no field when a value has the wrong type, so the types of
//! this crate decode through [`Fields`]: each field is taken by name, and
//! every refusal is a sentence that names the field with its path
//! (`events[1].seq_refs[0].marker`).
//!
//! A request is read strictly and a response leniently (section 2): a
//! request is refused when a field is written twice, and in a response the
//! last value written counts.

use std::collections::BTreeMap;
use std::fmt;

use gotoes::Seq;
use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, Error as _, MapAccess, Visitor};
use serde_json::value::RawValue;

#[cfg(test)]
mod tests;

/// The fields of one JSON object, each as the text sent, and the name of
/// the first field written twice. Of a field written twice, the last value
/// is held.
struct Object {
    values: BTreeMap<String, Box<RawValue>>,
    twice: Option<String>,
}

struct ObjectVisitor;

impl<'de> Visitor<'de> for ObjectVisitor {
    type Value = Object;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Object, A::Error> {
        let mut object = Object {
            values: BTreeMap::new(),
            twice: None,
        };
        while let Some(name) = map.next_key::<String>()? {
            let value = map.next_value::<Box<RawValue>>()?;
            if object.values.insert(name.clone(), value).is_some() {
                object.twice.get_or_insert(name);
            }
        }
        Ok(object)
    }
}

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ObjectVisitor)
    }
}

/// The elements of a JSON array, each with its path and the text sent.
type Elements = Vec<(String, Box<RawValue>)>;

/// How a message is read: a request strictly, a response leniently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// A field written twice is refused.
    Request,
    /// A field written twice is read as its last value.
    Response,
}

/// The fields of one JSON object that have not been taken yet.
pub(crate) struct Fields {
    /// What comes before a field's name in a message: empty for the body,
    /// `erasure.` for the fields of the body's `erasure`.
    prefix: String,
    values: BTreeMap<String, Box<RawValue>>,
    /// How the objects inside this one are read.
    reading: Reading,
}

impl Fields {
    /// Reads the body of a request, which must be one JSON object with no
    /// field written twice.
    pub(crate) fn read<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_as(deserializer, Reading::Request)
    }

    /// Reads the body of a response, which must be one JSON object. A field
    /// written twice is read as its last value.
    pub(crate) fn read_response<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        Self::read_as(deserializer, Reading::Response)
    }

    fn read_as<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: Reading,
    ) -> Result<Self, D::Error> {
        let object = Object::deserialize(deserializer)?;
        Self::from_object(String::new(), object, reading).map_err(D::Error::custom)
    }

    /// Reads the object held in `raw`, which is the value at `path`, as
    /// `reading` says.
    pub(crate) fn of_value(path: &str, raw: &RawValue, reading: Reading) -> Result<Self, String> {
        let wrong = || must_be(path, "an object");
        if !raw.get().starts_with('{') {
            return Err(wrong());
        }
        let object = serde_json::from_str::<Object>(raw.get()).map_err(|_| wrong())?;
        Self::from_object(format!("{path}."), object, reading)
    }

    fn from_object(prefix: String, object: Object, reading: Reading) -> Result<Self, String> {
        match (object.twice, reading) {
            (Some(name), Reading::Request) => {
                Err(format!("field `{prefix}{name}` is written twice"))
            }
            _ => Ok(Self {
                prefix,
                values: object.values,
                reading,
            }),
        }
    }

    /// How this object, and the objects inside it, are read.
    pub(crate) fn reading(&self) -> Reading {
        self.reading
    }

    /// The path of the field `name` of this object.
    pub(crate) fn path(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    /// Takes the field as the text sent: `None` when it is absent, and the
    /// text `null` when it is `null`.
    pub(crate) fn take_raw(&mut self, name: &str) -> Option<Box<RawValue>> {
        self.values.remove(name)
    }

    /// Takes the field's value: `None` when it is absent or `null`.
    fn take(&mut self, name: &str) -> Option<Box<RawValue>> {
        self.take_raw(name).filter(|raw| raw.get() != "null")
    }

    /// Takes an optional field. `expected` says what the value must be, in
    /// the words of the refusal: "a string".
    pub(crate) fn optional<T: DeserializeOwned>(
        &mut self,
        name: &str,
        expected: &str,
    ) -> Result<Option<T>, String> {
        let Some(raw) = self.take(name) else {
            return Ok(None);
        };
        match serde_json::from_str(raw.get()) {
            Ok(value) => Ok(Some(value)),
            Err(_) => Err(must_be(&self.path(name), expected)),
        }
    }

    /// Takes a field that must be present and not `null`.
    pub(crate) fn required<T: DeserializeOwned>(
        &mut self,
        name: &str,
        expected: &str,
    ) -> Result<T, String> {
        let value = self.optional(name, expected)?;
        value.ok_or_else(|| is_required(&self.path(name)))
    }

    /// Takes a field that must be a string of at least one character.
    pub(crate) fn required_text(&mut self, name: &str) -> Result<String, String> {
        let text: String = self.required(name, "a string")?;
        if text.is_empty() {
            return Err(format!(
                "field `{}` must not be an empty string",
                self.path(name)
            ));
        }
        Ok(text)
    }

    /// Takes an optional field that must be an object, as its fields.
    pub(crate) fn optional_object(&mut self, name: &str) -> Result<Option<Self>, String> {
        match self.take(name) {
            Some(raw) => Self::of_value(&self.path(name), &raw, self.reading).map(Some),
            None => Ok(None),
        }
    }

    /// Takes an optional field that must be an array of objects: `None` when
    /// it is absent or `null`. Each element is read as an object, as this
    /// object is read ([`Fields::reading`]), when the iteration reaches it,
    /// so the refusal returned is that of the first element refused, in
    /// order, by this or by what the caller does with the elements before
    /// it.
    pub(crate) fn objects(
        &mut self,
        name: &str,
    ) -> Result<Option<impl Iterator<Item = Result<Self, String>> + use<>>, String> {
        let reading = self.reading();
        let read = move |(path, raw): (String, Box<RawValue>)| Self::of_value(&path, &raw, reading);
        Ok(self
            .list(name)?
            .map(|elements| elements.into_iter().map(read)))
    }

    /// Takes an optional field that must be an array, as its elements with
    /// the path of each: `None` when it is absent or `null`.
    fn list(&mut self, name: &str) -> Result<Option<Elements>, String> {
        let path = self.path(name);
        let elements: Option<Vec<Box<RawValue>>> = self.optional(name, "an array")?;
        Ok(elements.map(|elements| {
            let with_path = |(index, raw)| (format!("{path}[{index}]"), raw);
            elements.into_iter().enumerate().map(with_path).collect()
        }))
    }

    /// Refuses the object when a field is left: one the protocol does not
    /// define for it. The field named is the first in byte order.
    pub(crate) fn finish(self) -> Result<(), String> {
        match self.values.keys().next() {
            Some(name) => Err(format!("unknown field `{}`", self.path(name))),
            None => Ok(()),
        }
    }
}

/// A sequence a server may issue in a success response: from 1 to
/// [`MAX_SEQUENCE`](crate::MAX_SEQUENCE) (`PROTOCOL.md` section 2).
/// Refuses any other, naming `path`.
pub(crate) fn issued_sequence(path: &str, sequence: i64) -> Result<Seq, String> {
    Seq::try_from(sequence)
        .ok()
        .filter(|seq| seq.get() <= crate::MAX_SEQUENCE)
        .ok_or_else(|| must_be(path, &sequence_range()))
}

/// What a sequence of a success response must be, in the words of a
/// refusal.
pub(crate) fn sequence_range() -> String {
    format!("an integer from 1 to {}", crate::MAX_SEQUENCE)
}

/// The refusal of a field that is absent or `null` and must be present.
pub(crate) fn is_required(path: &str) -> String {
    format!("field `{path}` is required")
}

/// The refusal of a field whose value is not what it must be.
pub(crate) fn must_be(path: &str, expected: &str) -> String {
    format!("field `{path}` must be {expected}")
}
