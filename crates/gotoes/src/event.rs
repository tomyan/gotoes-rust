//! The event model: an event's metadata and payload, and their JSON form.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use time::OffsetDateTime;

#[cfg(test)]
mod tests;

/// An event: its metadata and its payload.
///
/// `T` is the payload's type. The default, [`RawValue`], is the payload's
/// stored JSON, kept byte for byte and not decoded; the stores and the
/// server use it. The JSON form is the one Go's `event.Event` encodes to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event<T = Box<RawValue>> {
    /// The event's metadata.
    pub metadata: EventMetadata,
    /// The payload.
    pub data: T,
}

/// The metadata of an event.
///
/// Decoding refuses JSON in which a field other than `erasure` or
/// `origin.agent` is absent, naming the field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventMetadata {
    /// The sequence the store assigned. Sequences count from 1 and increase.
    pub seq: i64,
    /// The event ID: supplied by the caller, or a ULID the store generated.
    pub id: String,
    /// The owner: the scope the event belongs to.
    pub owner: String,
    /// When the event was created.
    #[serde(with = "time::serde::rfc3339")]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erasure: Option<ErasureConfig>,
    /// The provenance of the event.
    pub origin: Origin,
}

/// The principal responsible for creating an event and, optionally, the
/// software or device acting for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// The principal responsible for the event.
    pub actor: String,
    /// The software or device acting for the principal; empty when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
}

/// When an event is automatically deleted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErasureConfig {
    /// The time after which the store may erase the event.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires_at: Option<OffsetDateTime>,
}
