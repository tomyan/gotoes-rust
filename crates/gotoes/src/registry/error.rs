//! The refusals of [`Registry`](super::Registry). Go returns untyped
//! errors; each text here is Go's.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use crate::Seq;
use crate::error::{StoreError, StoreErrorKind};
use crate::go_quote::GoQuoted;

/// A type refused by [`Registry::register`](super::Registry::register):
/// another type is registered under its schema type.
///
/// `Display` is Go's text, with the types named as `std::any::type_name`
/// names them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RegisterError {
    schema_type: &'static str,
    registered: &'static str,
    refused: &'static str,
}

impl RegisterError {
    pub(super) const fn new(
        schema_type: &'static str,
        registered: &'static str,
        refused: &'static str,
    ) -> Self {
        Self {
            schema_type,
            registered,
            refused,
        }
    }

    /// The schema type both types name.
    #[must_use]
    pub const fn schema_type(&self) -> &str {
        self.schema_type
    }

    /// The name of the type registered under it.
    #[must_use]
    pub const fn registered(&self) -> &str {
        self.registered
    }

    /// The name of the type refused.
    #[must_use]
    pub const fn refused(&self) -> &str {
        self.refused
    }
}

impl fmt::Display for RegisterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "schema type {} is already registered to type {}, cannot register to {}",
            GoQuoted(self.schema_type.as_bytes()),
            self.registered,
            self.refused
        )
    }
}

impl StdError for RegisterError {}

impl StoreError for RegisterError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// A stored payload that does not decode as the type registered for its
/// schema type.
///
/// `Display` is Go's text; the decoder's part is `serde_json`'s.
/// `source()` is the `serde_json::Error`. Two errors are equal when their
/// sequences, schema types and decoders' texts are.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DecodeError {
    seq: Seq,
    schema_type: String,
    source: Arc<serde_json::Error>,
}

impl DecodeError {
    pub(super) const fn new(seq: Seq, schema_type: String, source: Arc<serde_json::Error>) -> Self {
        Self {
            seq,
            schema_type,
            source,
        }
    }

    /// The sequence of the event.
    #[must_use]
    pub const fn seq(&self) -> Seq {
        self.seq
    }

    /// The event's schema type.
    #[must_use]
    pub fn schema_type(&self) -> &str {
        &self.schema_type
    }
}

impl PartialEq for DecodeError {
    fn eq(&self, other: &Self) -> bool {
        self.seq == other.seq
            && self.schema_type == other.schema_type
            && self.source.to_string() == other.source.to_string()
    }
}

impl Eq for DecodeError {}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "decoding event {} of schema type {}: failed to unmarshal into {}: {}",
            self.seq,
            GoQuoted(self.schema_type.as_bytes()),
            self.schema_type,
            self.source
        )
    }
}

impl StdError for DecodeError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(self.source.as_ref())
    }
}

impl StoreError for DecodeError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
