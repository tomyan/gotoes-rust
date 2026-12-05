//! Decoding stored events whose payloads are of several types. Ported from
//! Go's `internal/registry` at commit d9c89c7: `registry.go` and
//! `decode_stored.go`. A store holds each payload as its JSON and decodes
//! nothing; an application that reads a stream of mixed types registers
//! each type it knows, and decodes each event into its own type `T`.

mod error;

#[cfg(test)]
mod tests;

use std::any::{TypeId, type_name};
use std::collections::HashMap;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::{Event, EventMetadata, Payload};
pub use error::{DecodeError, RegisterError};

/// Decodes a payload's JSON into `T`, through the registered type.
type DecodeFn<T> = fn(&RawValue) -> Result<T, serde_json::Error>;

/// One registered type.
struct Entry<T> {
    type_id: TypeId,
    type_name: &'static str,
    decode: DecodeFn<T>,
}

impl<T> Clone for Entry<T> {
    fn clone(&self) -> Self {
        Self {
            type_id: self.type_id,
            type_name: self.type_name,
            decode: self.decode,
        }
    }
}

/// The payload types an application knows, by schema type, each decoded
/// into the application's type `T`: for a stream of mixed types, an enum
/// with a variant for each.
///
/// # Examples
///
/// ```
/// use gotoes::{Decoded, Event, Payload, Registry};
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Debug, PartialEq, Serialize, Deserialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// #[derive(Debug, PartialEq)]
/// enum Quotes {
///     Received(QuoteReceived),
/// }
///
/// impl From<QuoteReceived> for Quotes {
///     fn from(quote: QuoteReceived) -> Self {
///         Self::Received(quote)
///     }
/// }
///
/// let mut registry = Registry::<Quotes>::new();
/// registry.register::<QuoteReceived>()?;
///
/// let stored: Event = serde_json::from_str(r#"{
///     "metadata": {
///         "seq": 7, "id": "quote-event-7", "owner": "team:demo",
///         "created": "2026-12-03T09:30:00Z", "schema_type": "quote_received_v1",
///         "aggregate_type": "delivery", "aggregate_id": "delivery-1",
///         "namespace": "quotes", "origin": {"actor": "carrier:acme"}
///     },
///     "data": {"carrier": "acme", "price": "12.50"}
/// }"#)?;
/// let Decoded::Known(event) = registry.decode(stored)? else {
///     panic!("the schema type is registered");
/// };
/// let Quotes::Received(quote) = event.data;
/// assert_eq!(quote.price, "12.50");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Registry<T> {
    entries: HashMap<&'static str, Entry<T>>,
}

/// An event decoded by a [`Registry`]: with its typed payload when its
/// schema type is registered, and as stored when it is not. It has no
/// `PartialEq`: an [`Event`] holding the stored JSON has none.
#[derive(Debug, Clone)]
pub enum Decoded<T> {
    /// The schema type is registered; the payload is decoded.
    Known(Event<T>),
    /// The schema type is not registered; the event is as stored.
    Unknown(Event),
}

impl<T> Registry<T> {
    /// A registry with no type registered. Go registers no built-in type.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Registers `P` under its schema type. Registering it again succeeds.
    ///
    /// # Errors
    ///
    /// Returns an error naming both types when another type is registered
    /// under the same schema type.
    pub fn register<P>(&mut self) -> Result<(), RegisterError>
    where
        P: Payload + DeserializeOwned + 'static,
        T: From<P>,
    {
        let entry = Entry {
            type_id: TypeId::of::<P>(),
            type_name: type_name::<P>(),
            decode: decode_through::<P, T>,
        };
        if let Some(existing) = self.entries.get(P::SCHEMA_TYPE)
            && existing.type_id != entry.type_id
        {
            return Err(RegisterError::new(
                P::SCHEMA_TYPE,
                existing.type_name,
                entry.type_name,
            ));
        }
        self.entries.insert(P::SCHEMA_TYPE, entry);
        Ok(())
    }

    /// Whether a type is registered under `schema_type`.
    #[must_use]
    pub fn contains(&self, schema_type: &str) -> bool {
        self.entries.contains_key(schema_type)
    }

    /// Decodes a stored event: its payload in `T` when its schema type is
    /// registered, the event unchanged when it is not. Go:
    /// `registry.DecodeStored`.
    ///
    /// # Errors
    ///
    /// Returns an error naming the sequence and the schema type when the
    /// schema type is registered and the payload does not decode.
    pub fn decode(&self, event: Event) -> Result<Decoded<T>, DecodeError> {
        self.decode_with(event.metadata, event.data, |data| data)
    }

    /// [`Registry::decode`] for an event a store keeps and lends: the
    /// metadata is cloned, and an unregistered payload's JSON copied. Go:
    /// `registry.DecodeCopy`.
    ///
    /// # Errors
    ///
    /// As [`Registry::decode`].
    pub fn decode_borrowed(
        &self,
        metadata: &EventMetadata,
        data: &RawValue,
    ) -> Result<Decoded<T>, DecodeError> {
        self.decode_with(metadata.clone(), data, ToOwned::to_owned)
    }

    /// The decode of [`Registry::decode`] and [`Registry::decode_borrowed`]:
    /// the payload `data` in `T` when the schema type of `metadata` is
    /// registered, and otherwise the event with the payload `unknown`
    /// makes of `data`.
    fn decode_with<D: Deref<Target = RawValue>>(
        &self,
        metadata: EventMetadata,
        data: D,
        unknown: impl FnOnce(D) -> Box<RawValue>,
    ) -> Result<Decoded<T>, DecodeError> {
        let Some(entry) = self.entries.get(metadata.schema_type.as_str()) else {
            let data = unknown(data);
            return Ok(Decoded::Unknown(Event { metadata, data }));
        };
        match (entry.decode)(&data) {
            Ok(data) => Ok(Decoded::Known(Event { metadata, data })),
            Err(error) => Err(decode_error(&metadata, error)),
        }
    }
}

fn decode_through<P: DeserializeOwned, T: From<P>>(
    data: &RawValue,
) -> Result<T, serde_json::Error> {
    serde_json::from_str::<P>(data.get()).map(T::from)
}

fn decode_error(metadata: &EventMetadata, error: serde_json::Error) -> DecodeError {
    DecodeError::new(metadata.seq, metadata.schema_type.clone(), Arc::new(error))
}

impl<T> Default for Registry<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for Registry<T> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
        }
    }
}

impl<T> fmt::Debug for Registry<T> {
    /// The schema types registered, in order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut schema_types: Vec<&str> = self.entries.keys().copied().collect();
        schema_types.sort_unstable();
        formatter
            .debug_struct("Registry")
            .field("schema_types", &schema_types)
            .finish()
    }
}
