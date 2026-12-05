//! A payload as preparing an event reads it: its schema type and its two
//! encodings. Every [`Payload`] is one, and so is a payload of a type
//! known only when the event was added to an
//! [`EventBatch`](crate::EventBatch), which holds payloads of different
//! types side by side.

use std::fmt;

use crate::Payload;
use crate::payload::encoding::{encode_collecting, encode_replacing};

/// What [`PreparedEvent::prepare`](crate::PreparedEvent::prepare) reads of
/// a payload.
pub(crate) trait EncodePayload {
    /// The schema type stored with the event.
    fn schema_type(&self) -> &'static str;

    /// The numbers the payload's references hold, in the order its
    /// encoding writes them.
    fn written_references(&self) -> Result<Vec<i64>, serde_json::Error>;

    /// The payload's JSON with its references written as `replacements`.
    fn encode_with(&self, replacements: Vec<i64>) -> Result<String, serde_json::Error>;
}

impl<P: Payload> EncodePayload for P {
    fn schema_type(&self) -> &'static str {
        P::SCHEMA_TYPE
    }

    fn written_references(&self) -> Result<Vec<i64>, serde_json::Error> {
        encode_collecting(self)
    }

    fn encode_with(&self, replacements: Vec<i64>) -> Result<String, serde_json::Error> {
        encode_replacing(self, replacements)
    }
}

/// A payload of any [`Payload`] type, behind a trait object.
pub(crate) struct ErasedPayload(Box<dyn EncodePayload + Send>);

impl ErasedPayload {
    pub(crate) fn new<P: Payload + Send + 'static>(payload: P) -> Self {
        Self(Box::new(payload))
    }
}

impl EncodePayload for ErasedPayload {
    fn schema_type(&self) -> &'static str {
        self.0.schema_type()
    }

    fn written_references(&self) -> Result<Vec<i64>, serde_json::Error> {
        self.0.written_references()
    }

    fn encode_with(&self, replacements: Vec<i64>) -> Result<String, serde_json::Error> {
        self.0.encode_with(replacements)
    }
}

impl fmt::Debug for ErasedPayload {
    /// The schema type: the payload's type need not be `Debug`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ErasedPayload")
            .field(&self.schema_type())
            .finish()
    }
}
