//! Appending a batch: the request and response of `POST /v1/events/batch`
//! (`PROTOCOL.md` section 5).

use gotoes::Seq;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::append::AppendRequest;
use crate::fields::{Fields, is_required, issued_sequence};

#[cfg(test)]
mod tests;

/// The body of `POST /v1/events/batch`: the events to append atomically, in
/// order.
///
/// Decoding refuses what [`AppendRequest`] refuses, for each event, and an
/// `events` that is absent, `null` or not an array. Each refusal names the
/// field with its position: `events[1].seq_refs[0].marker`. Decoding does
/// not check the sequence references against each other or count the
/// events: [`CheckedBatch`](crate::CheckedBatch) checks the references, and
/// the server counts the events against its limit (`gotoes_server`'s
/// `RequestLimits::max_batch_events`).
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
    /// negative one decodes, and is refused by
    /// [`CheckedBatch`](crate::CheckedBatch)'s `try_from` as one that is not
    /// earlier.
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
    let objects = fields
        .objects("events")?
        .ok_or_else(|| is_required(&path))?;
    objects.map(|object| batch_event(object?)).collect()
}

/// Reads one element of `events`: the fields of an append request and
/// `seq_refs`.
fn batch_event(mut fields: Fields) -> Result<BatchEvent, String> {
    let event = AppendRequest::take_from(&mut fields)?;
    let objects = fields.objects("seq_refs")?;
    fields.finish()?;
    let seq_refs = objects.into_iter().flatten();
    let seq_refs = seq_refs
        .map(|object| seq_ref(object?))
        .collect::<Result<_, _>>()?;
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
/// absent, `null` or not an array of JSON integers (`7.0`, `1e0` and `-0`
/// are not), and a sequence outside 1 to
/// [`MAX_SEQUENCE`](crate::MAX_SEQUENCE), naming its position
/// (`seqs[1]`). An empty `seqs` answers an empty batch. It ignores a field
/// the protocol does not define and reads a field written twice as its last
/// value, as [`AppendResponse`](crate::AppendResponse) does.
///
/// `#[non_exhaustive]`, as `AppendResponse` is; made with
/// `From<Vec<Seq>>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct BatchResponse {
    /// The sequence of each event, in the order of the request.
    pub seqs: Vec<Seq>,
}

impl From<Vec<Seq>> for BatchResponse {
    /// The response for the events stored at `seqs`, in the order of the
    /// request.
    fn from(seqs: Vec<Seq>) -> Self {
        Self { seqs }
    }
}

impl<'de> Deserialize<'de> for BatchResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read_response(deserializer)?;
        let path = fields.path("seqs");
        let seqs: Vec<i64> = fields
            .required("seqs", "an array of integers")
            .map_err(D::Error::custom)?;
        let issued = seqs.into_iter().enumerate();
        let issued = issued.map(|(index, seq)| issued_sequence(&format!("{path}[{index}]"), seq));
        Ok(Self {
            seqs: issued.collect::<Result<_, _>>().map_err(D::Error::custom)?,
        })
    }
}
