//! The event model: an event's metadata and payload, and their JSON form.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Seq;
use crate::object_only::ObjectOnly;
use serde_json::value::RawValue;
use time::OffsetDateTime;

#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod tests;

/// An event: its metadata and its payload.
///
/// `T` is the payload's type. The default, [`RawValue`], is the payload's
/// stored JSON, kept byte for byte and not decoded; the stores and the
/// server use it. For a compact payload the JSON form is the one Go's
/// `event.Event` encodes to; `MAPPING.md` lists where the two differ.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(remote = "Self", bound(deserialize = "T: Deserialize<'de>"))]
pub struct Event<T = Box<RawValue>> {
    /// The event's metadata.
    pub metadata: EventMetadata,
    /// The payload.
    #[serde(deserialize_with = "present")]
    pub data: T,
}

/// Decodes a field that must be present. Without it, serde lets a field
/// whose type is an `Option` be absent.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<T, D::Error> {
    T::deserialize(deserializer)
}

/// Decodes an optional field that, when written, must hold a value: `null`
/// is refused.
fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

/// The metadata of an event.
///
/// Decoding refuses JSON in which a field other than `erasure` or
/// `origin.agent` is absent, naming the field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct EventMetadata {
    /// The sequence the store assigned. Sequences count from 1 and increase.
    pub seq: Seq,
    /// The event ID: supplied by the caller, or a ULID the store generated.
    pub id: String,
    /// The owner: the scope the event belongs to.
    pub owner: String,
    /// When the event was created.
    #[serde(with = "crate::rfc3339")]
    pub created: OffsetDateTime,
    /// The payload's schema name.
    pub schema_type: String,
    /// The aggregate type.
    pub aggregate_type: String,
    /// The aggregate instance.
    pub aggregate_id: String,
    /// The namespace.
    pub namespace: String,
    /// When the event may be erased; `None` for an event kept for ever.
    #[serde(
        default,
        deserialize_with = "some",
        skip_serializing_if = "Option::is_none"
    )]
    pub erasure: Option<ErasureConfig>,
    /// The provenance of the event.
    pub origin: Origin,
}

/// The principal responsible for creating an event and, optionally, the
/// software or device acting for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Origin {
    /// The principal responsible for the event.
    pub actor: String,
    /// The software or device acting for the principal; empty when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
}

/// When an event is automatically deleted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct ErasureConfig {
    /// The time after which the store may erase the event.
    #[serde(
        default,
        with = "crate::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires_at: Option<OffsetDateTime>,
}

/// Gives a type the `Serialize` and `Deserialize` traits from the functions
/// its derive wrote for `remote = "Self"`, decoding from a JSON object only.
macro_rules! object_only_serde {
    ($name:ident) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                Self::serialize(self, serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::deserialize(ObjectOnly(deserializer))
            }
        }
    };
}

object_only_serde!(EventMetadata);
object_only_serde!(Origin);
object_only_serde!(ErasureConfig);

impl<T: Serialize> Serialize for Event<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Event<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize(ObjectOnly(deserializer))
    }
}
