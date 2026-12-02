//! Appending a batch: the request and response of `POST /v1/events/batch`
//! (`PROTOCOL.md` section 5).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

use crate::append::AppendRequest;
use crate::fields::{Fields, Reading, is_required, issued_sequence};

#[cfg(test)]
mod tests;

/// The body of `POST /v1/events/batch`: the events to append atomically, in
/// order.
///
/// Decoding refuses what [`AppendRequest`] refuses, for each event, and an
/// `events` that is absent, `null` or not an array. Each refusal names the
/// field with its position: `events[1].seq_refs[0].marker`. Decoding does
/// not check the sequence references against each other or count the
/// events: [`BatchRequest::validate_seq_refs`] and
/// [`MAX_BATCH_EVENTS`](crate::MAX_BATCH_EVENTS) are for that.
#[derive(Debug, Clone, Serialize)]
pub struct BatchRequest {
    /// The events, in the order they are appended.
    pub events: Vec<BatchEvent>,
}

/// One event of a batch: the fields of an append request, and the sequence
/// references its data holds.
#[derive(Debug, Clone, Serialize)]
pub struct BatchEvent {
    /// The event, with the fields of `POST /v1/events`. In JSON its fields
    /// are the element's own.
    #[serde(flatten)]
    pub event: AppendRequest,
    /// The markers in `event.data` and the event each refers to. Absent
    /// from JSON when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seq_refs: Vec<SeqRef>,
}

/// One sequence reference: the server replaces `marker`, where it stands in
/// the event's data, with the sequence of the event at `batch_index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SeqRef {
    /// The number the client wrote where the sequence is to go.
    pub marker: i64,
    /// The zero-based position in the batch of the event referred to. A
    /// negative one is refused by
    /// [`BatchRequest::validate_seq_refs`], as one that is not earlier.
    pub batch_index: i64,
}

impl<'de> Deserialize<'de> for BatchRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read(deserializer)?;
        let events = events(&mut fields).map_err(D::Error::custom)?;
        fields.finish().map_err(D::Error::custom)?;
        Ok(Self { events })
    }
}

/// Takes `events`: required, an array of objects.
fn events(fields: &mut Fields) -> Result<Vec<BatchEvent>, String> {
    let path = fields.path("events");
    let elements = fields.list("events")?.ok_or_else(|| is_required(&path))?;
    let event = |(path, raw): &(String, Box<RawValue>)| {
        batch_event(Fields::of_value(path, raw, Reading::Request)?)
    };
    elements.iter().map(event).collect()
}

/// Reads one element of `events`: the fields of an append request and
/// `seq_refs`.
fn batch_event(mut fields: Fields) -> Result<BatchEvent, String> {
    let event = AppendRequest::take_from(&mut fields)?;
    let elements = fields.list("seq_refs")?.unwrap_or_default();
    fields.finish()?;
    let seq_ref = |(path, raw): &(String, Box<RawValue>)| {
        seq_ref(Fields::of_value(path, raw, Reading::Request)?)
    };
    let seq_refs = elements.iter().map(seq_ref).collect::<Result<_, _>>()?;
    Ok(BatchEvent { event, seq_refs })
}

/// What `marker` and `batch_index` must be, in the words of a refusal: a
/// JSON integer that fits 64 signed bits (`PROTOCOL.md` section 5, W6 and W17).
const INTEGER: &str = "an integer from -9223372036854775808 to 9223372036854775807";

/// Reads one element of `seq_refs`.
fn seq_ref(mut fields: Fields) -> Result<SeqRef, String> {
    let seq_ref = SeqRef {
        marker: fields.required("marker", INTEGER)?,
        batch_index: fields.required("batch_index", INTEGER)?,
    };
    fields.finish()?;
    Ok(seq_ref)
}

/// The body of a 200 response to `POST /v1/events/batch`.
///
/// Decoding refuses a body that is not one JSON object, a `seqs` that is
/// absent, `null` or not an array of integers, and a sequence outside 1 to
/// [`MAX_SEQUENCE`](crate::MAX_SEQUENCE), naming its position
/// (`seqs[1]`). An empty `seqs` answers an empty batch. It ignores a field
/// the protocol does not define and reads a field written twice as its last
/// value, as [`AppendResponse`](crate::AppendResponse) does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchResponse {
    /// The sequence of each event, in the order of the request.
    pub seqs: Vec<i64>,
}

impl<'de> Deserialize<'de> for BatchResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read_response(deserializer)?;
        let path = fields.path("seqs");
        let seqs: Vec<i64> = fields
            .required("seqs", "an array of integers")
            .map_err(D::Error::custom)?;
        for (index, &seq) in seqs.iter().enumerate() {
            issued_sequence(&format!("{path}[{index}]"), seq).map_err(D::Error::custom)?;
        }
        Ok(Self { seqs })
    }
}
