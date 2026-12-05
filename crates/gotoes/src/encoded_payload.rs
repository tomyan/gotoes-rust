//! A payload that arrives already encoded, with its schema type and its
//! sequence references (founder decision 45): the form in which the wire
//! protocol carries an event's payload (`PROTOCOL.md` sections 4 and 5).

use serde_json::value::RawValue;

use crate::SeqRefMarker;

#[cfg(test)]
mod tests;

/// A payload already encoded as JSON, with a schema type known only at run
/// time, and for each sequence reference the marker the JSON holds where
/// the sequence goes and the position in the batch of the event it names.
/// A server makes one from a request; an application with a typed payload
/// uses [`Payload`](crate::Payload) instead.
///
/// It is appended with [`EventBatch::push_encoded`](crate::EventBatch::push_encoded),
/// and prepared with the checks every event of a batch has, in the same
/// order: each reference must name an earlier event, and each marker must
/// be found exactly once in the data, as a whole number. The constructor
/// checks nothing.
///
/// # Examples
///
/// A carrier's acceptance of the quote stored just before it in the same
/// batch, as a client sent it:
///
/// ```
/// use gotoes::{EncodedPayload, SeqRefMarker};
/// use serde_json::value::RawValue;
///
/// let data = RawValue::from_string(r#"{"quote":1000000000000000}"#.to_owned())?;
/// let reference = SeqRefMarker {
///     marker: 1_000_000_000_000_000,
///     batch_index: 0,
///     ..SeqRefMarker::default()
/// };
/// let payload = EncodedPayload::new("quote_accepted_v1", data, vec![reference]);
/// assert_eq!(payload.schema_type(), "quote_accepted_v1");
/// assert_eq!(payload.seq_refs()[0].batch_index, 0);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct EncodedPayload {
    schema_type: String,
    data: Box<RawValue>,
    seq_refs: Vec<SeqRefMarker>,
}

impl EncodedPayload {
    /// A payload of `schema_type` whose JSON is `data`, holding the markers
    /// of `seq_refs`. The `start` and `end` of each reference are ignored:
    /// preparing the event sets them. A `batch_index` above `i64::MAX`,
    /// which no batch can reach, is named `i64::MAX` in the refusal of a
    /// reference that does not name an earlier event, as
    /// [`EventSeqRef::new`](crate::EventSeqRef::new) holds one.
    #[must_use]
    pub fn new(
        schema_type: impl Into<String>,
        data: Box<RawValue>,
        seq_refs: Vec<SeqRefMarker>,
    ) -> Self {
        Self {
            schema_type: schema_type.into(),
            data,
            seq_refs,
        }
    }

    /// The schema type stored with the event.
    #[must_use]
    pub fn schema_type(&self) -> &str {
        &self.schema_type
    }

    /// The JSON, with a marker where each reference's sequence goes.
    #[must_use]
    pub fn data(&self) -> &RawValue {
        &self.data
    }

    /// The sequence references, in the order given.
    #[must_use]
    pub fn seq_refs(&self) -> &[SeqRefMarker] {
        &self.seq_refs
    }
}
