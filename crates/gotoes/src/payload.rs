//! Payload typing: the trait that names a payload type's schema, and the
//! reference to an earlier event of a batch that a payload can hold. Go
//! finds a payload's schema type in its registry and walks the payload for
//! references by reflection (`internal/registry`); here the schema type is
//! a constant of the type, and references are found while the payload is
//! encoded ([`encoding`]).

pub(crate) mod encoding;

#[cfg(test)]
mod tests;

use serde::de::Deserializer;
use serde::ser::{Error as _, SerializeStruct, Serializer};
use serde::{Deserialize, Serialize};

use crate::Seq;
use crate::object_only::ObjectOnly;

/// A payload type: what an event of this type holds, encoded with `serde`,
/// and the schema name stored with it. Appending a type that does not
/// implement it does not compile.
///
/// # Examples
///
/// A carrier's quote for a delivery:
///
/// ```
/// use gotoes::Payload;
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Serialize, Deserialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// assert_eq!(QuoteReceived::SCHEMA_TYPE, "quote_received_v1");
/// ```
pub trait Payload: Serialize {
    /// The schema name stored with every event of this type.
    const SCHEMA_TYPE: &'static str;
}

/// A reference, inside a payload, to an earlier event of the same batch
/// append. The application writes the batch position of the event it
/// refers to; the store replaces it with that event's sequence when the
/// batch is stored, so an event read back holds the sequence. Its JSON is
/// `{"batch_index":N}`, as Go's `EventSeqRef`.
///
/// # Examples
///
/// A quote that names the request it answers, the first event of its
/// batch:
///
/// ```
/// use gotoes::EventSeqRef;
///
/// let request = EventSeqRef::new(0);
/// assert_eq!(serde_json::to_string(&request)?, r#"{"batch_index":0}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(remote = "Self")]
pub struct EventSeqRef {
    batch_index: i64,
}

impl EventSeqRef {
    /// A reference to the event at `batch_index` in the batch. A position
    /// above `i64::MAX` would be held as `i64::MAX`; no batch can hold
    /// that many events.
    #[must_use]
    pub fn new(batch_index: usize) -> Self {
        Self {
            batch_index: i64::try_from(batch_index).unwrap_or(i64::MAX),
        }
    }

    /// The number held: the batch position as the application wrote it,
    /// or, in an event read back from a store, the sequence that replaced
    /// it.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.batch_index
    }

    /// The number held, read as a sequence: in an event read back from a
    /// store, the sequence of the event it refers to. `None` for a number
    /// below 1, which no stored reference holds.
    #[must_use]
    pub fn seq(self) -> Option<Seq> {
        Seq::try_from(self.batch_index).ok()
    }
}

impl Serialize for EventSeqRef {
    /// Writes `{"batch_index":N}`. While [`crate::PreparedEvent::prepare`]
    /// encodes a payload, `N` is the number it chose for this reference.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let written = encoding::written(self.batch_index).map_err(S::Error::custom)?;
        let mut state = serializer.serialize_struct("EventSeqRef", 1)?;
        state.serialize_field("batch_index", &written)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for EventSeqRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize(ObjectOnly(deserializer))
    }
}
