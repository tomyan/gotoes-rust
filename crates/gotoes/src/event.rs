//! The event model: an event's metadata and payload, and their JSON form.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Seq;
use crate::non_empty::non_empty;
use crate::object_only::ObjectOnly;
use serde_json::value::RawValue;
use time::OffsetDateTime;

mod builder;
#[cfg(test)]
mod builder_tests;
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

impl<T> AsRef<EventMetadata> for Event<T> {
    /// The event's metadata, so that code that reads only metadata, such
    /// as a store's query rules, takes a stored event.
    fn as_ref(&self) -> &EventMetadata {
        &self.metadata
    }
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
/// `origin.agent` is absent, naming the field. Outside this crate one is
/// made with [`EventMetadata::new`] or decoded.
///
/// # Examples
///
/// The metadata a store gives a carrier's quote it has stored at
/// sequence 7:
///
/// ```
/// use gotoes::{ErasureConfig, EventKey, EventMetadata, Origin, Seq};
/// use time::macros::datetime;
///
/// let key = EventKey {
///     owner: "team:demo".to_owned(),
///     namespace: "quotes".to_owned(),
///     aggregate_type: "delivery".to_owned(),
///     aggregate_id: "delivery-1".to_owned(),
///     id: "quote-event-7".to_owned(),
/// };
/// let metadata = EventMetadata::new(
///     Seq::try_from(7)?,
///     key,
///     datetime!(2026-12-03 9:30 UTC),
///     "quote_received_v1",
/// )
/// .with_origin(Origin::new("carrier:acme").with_agent("quote-gateway"))
/// .with_erasure(ErasureConfig::at(datetime!(2027-03-03 0:00 UTC)));
/// assert_eq!(metadata.aggregate_id, "delivery-1");
/// assert_eq!(metadata.origin.agent.as_deref(), Some("quote-gateway"));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
#[non_exhaustive]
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

impl EventMetadata {
    /// Whether the erasure has an expiry that is not after `now`: such an
    /// event is not returned by any read, though its store may hold it
    /// until the erasure of expired events runs. `false` with no erasure,
    /// or with an erasure that has no time. Go: the expiry check of
    /// `memorystore`'s `eventMatchesRange`.
    #[must_use]
    pub fn is_expired(&self, now: OffsetDateTime) -> bool {
        self.erasure
            .as_ref()
            .and_then(|erasure| erasure.expires_at)
            .is_some_and(|expires_at| expires_at <= now)
    }

    /// Whether the erasure of expired events run at `now` removes the
    /// event: its erasure has an expiry before
    /// [`expired_erasure::erasable_before`]`(now)`. `false` with no erasure,
    /// or with an erasure that has no time. An erasable event is also
    /// expired ([`is_expired`](Self::is_expired)); one expired by less than
    /// [`expired_erasure::MARGIN`] is not erasable. Go: `memorystore`'s
    /// `erasable`.
    ///
    /// [`expired_erasure::erasable_before`]: crate::expired_erasure::erasable_before
    /// [`expired_erasure::MARGIN`]: crate::expired_erasure::MARGIN
    #[must_use]
    pub fn is_erasable(&self, now: OffsetDateTime) -> bool {
        let before = crate::expired_erasure::erasable_before(now);
        self.erasure
            .as_ref()
            .and_then(|erasure| erasure.expires_at)
            .is_some_and(|expires_at| expires_at < before)
    }
}

/// The principal responsible for creating an event and, optionally, the
/// software or device acting for it.
///
/// In JSON, `agent` is left out when there is none, and an empty `agent`
/// is read as none, as Go writes and reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Origin {
    /// The principal responsible for the event.
    pub actor: String,
    /// The software or device acting for the principal. `Some("")` is
    /// written to JSON as `None` is.
    #[serde(default, deserialize_with = "agent", skip_serializing_if = "no_agent")]
    pub agent: Option<String>,
}

impl Origin {
    /// The origin of an event `actor` created with no agent.
    #[must_use]
    pub fn new(actor: impl Into<String>) -> Self {
        let actor = actor.into();
        Self { actor, agent: None }
    }

    /// This origin with `agent` acting for the actor; `None` when `agent`
    /// is empty.
    #[must_use]
    pub fn with_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = non_empty(agent.into());
        self
    }
}

/// Decodes `origin.agent`: a string, the empty string being no agent.
/// `null` is refused.
fn agent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(non_empty)
}

/// True for an agent JSON leaves out: none, or empty.
#[expect(
    clippy::ref_option,
    reason = "serde's skip_serializing_if passes a reference to the field"
)]
fn no_agent(agent: &Option<String>) -> bool {
    agent.as_deref().is_none_or(str::is_empty)
}

/// When an event is automatically deleted.
///
/// Made with [`ErasureConfig::at`] for an erasure at a time, or with
/// [`Default`] for the form without a time. `EventMetadata::erasure` `None`
/// and `Some(ErasureConfig::default())` both mean no erasure. Both stay
/// because Go writes and reads each: the second is Go's `"erasure":{}`,
/// which no Go store makes and every Go store reads as no erasure.
///
/// # Examples
///
/// ```
/// use gotoes::ErasureConfig;
/// use time::macros::datetime;
///
/// // A carrier's quote that may be erased once it has expired.
/// let erasure = ErasureConfig::at(datetime!(2027-03-03 0:00 UTC));
/// assert_eq!(erasure.expires_at, Some(datetime!(2027-03-03 0:00 UTC)));
/// assert_eq!(ErasureConfig::default().expires_at, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self")]
#[non_exhaustive]
pub struct ErasureConfig {
    /// The time after which the store may erase the event.
    #[serde(
        default,
        with = "crate::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires_at: Option<OffsetDateTime>,
}

impl ErasureConfig {
    /// An erasure after `expires_at`.
    #[must_use]
    pub const fn at(expires_at: OffsetDateTime) -> Self {
        Self {
            expires_at: Some(expires_at),
        }
    }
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
