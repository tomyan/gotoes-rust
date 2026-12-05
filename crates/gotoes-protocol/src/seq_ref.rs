//! The checks on a batch's sequence references that need no store
//! (`PROTOCOL.md` section 5): the range of a marker, no marker repeated in
//! the request, and a `batch_index` that names an earlier event. A batch
//! that passes them is a [`CheckedBatch`].
//!
//! Finding each marker in an event's data and replacing it is not done
//! here.

use std::collections::BTreeSet;
use std::fmt;

use gotoes::{MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefMarker, StoreError, StoreErrorKind};

use crate::append::AppendRequest;
use crate::batch::{BatchEvent, BatchRequest, SeqRef};

#[cfg(test)]
mod tests;

/// A sequence reference the batch is refused for. The error kind is
/// `invalid_seq_ref`, and `position` is the position it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct BatchSeqRefError {
    /// The zero-based position in the batch of the event whose `seq_refs`
    /// holds the reference.
    pub position: usize,
    /// What is wrong with the reference.
    pub problem: SeqRefProblem,
}

/// What is wrong with a sequence reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeqRefProblem {
    /// The marker is below [`gotoes::MIN_SEQ_REF_MARKER`] or above
    /// [`gotoes::MAX_SEQ_REF_MARKER`].
    MarkerOutOfRange {
        /// The marker.
        marker: i64,
    },
    /// The marker is the marker of an earlier reference in the request: one
    /// of an earlier event, or an earlier one of the same event.
    MarkerRepeated {
        /// The marker.
        marker: i64,
    },
    /// `batch_index` is negative, or names the event's own position or a
    /// later one.
    NotEarlier {
        /// The `batch_index` of the reference.
        batch_index: i64,
    },
}

impl fmt::Display for BatchSeqRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let position = self.position;
        match self.problem {
            SeqRefProblem::MarkerOutOfRange { marker } => write!(
                formatter,
                "event {position}: marker {marker} is outside {MIN_SEQ_REF_MARKER} to {MAX_SEQ_REF_MARKER}"
            ),
            SeqRefProblem::MarkerRepeated { marker } => write!(
                formatter,
                "event {position}: marker {marker} is repeated in the request"
            ),
            SeqRefProblem::NotEarlier { batch_index } => write!(
                formatter,
                "event {position}: batch_index {batch_index} does not name an earlier event"
            ),
        }
    }
}

impl std::error::Error for BatchSeqRefError {}

impl StoreError for BatchSeqRefError {
    /// [`StoreErrorKind::InvalidSeqRef`].
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::InvalidSeqRef
    }

    /// The position of the event whose reference is refused.
    fn batch_position(&self) -> Option<usize> {
        Some(self.position)
    }
}

/// A batch whose sequence references passed the checks that need no store:
/// each marker in range and used once in the request, and each
/// `batch_index` naming an earlier event. Made from a [`BatchRequest`] by
/// `try_from`.
///
/// # Examples
///
/// ```
/// use gotoes_protocol::{BatchRequest, CheckedBatch};
///
/// // A carrier's quote, then its acceptance, which refers to the quote's
/// // sequence through the marker 1000000000000000.
/// let request: BatchRequest = serde_json::from_str(r#"{"events": [
///     {"aggregate_type": "delivery", "aggregate_id": "delivery-1",
///      "schema_type": "quote_received_v1", "data": {"carrier": "acme"}},
///     {"aggregate_type": "delivery", "aggregate_id": "delivery-1",
///      "schema_type": "quote_accepted_v1", "data": {"quote": 1000000000000000},
///      "seq_refs": [{"marker": 1000000000000000, "batch_index": 0}]}
/// ]}"#)?;
/// let batch = CheckedBatch::try_from(request)?;
/// assert_eq!(batch.len(), 2);
/// assert_eq!(batch.events()[1].seq_refs()[0].batch_index, 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct CheckedBatch {
    events: Vec<CheckedEvent>,
}

/// One event of a [`CheckedBatch`]: the fields of an append request and its
/// sequence references.
#[derive(Debug, Clone)]
pub struct CheckedEvent {
    event: AppendRequest,
    seq_refs: Vec<SeqRefMarker>,
}

impl CheckedBatch {
    /// The events, in the order they are appended.
    #[must_use]
    pub fn events(&self) -> &[CheckedEvent] {
        &self.events
    }

    /// The events, in the order they are appended, taken out of the batch.
    #[must_use]
    pub fn into_events(self) -> Vec<CheckedEvent> {
        self.events
    }

    /// The number of events.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether the batch has no event, which section 5 accepts (W8).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

impl CheckedEvent {
    /// The event, with the fields of `POST /v1/events`.
    #[must_use]
    pub fn event(&self) -> &AppendRequest {
        &self.event
    }

    /// The event's sequence references, in the order of its `seq_refs`.
    /// Each holds its marker and the position of the event it names, with
    /// `start` and `end` 0: the input [`gotoes::find_seq_ref_markers`]
    /// takes.
    #[must_use]
    pub fn seq_refs(&self) -> &[SeqRefMarker] {
        &self.seq_refs
    }

    /// The event and its sequence references, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (AppendRequest, Vec<SeqRefMarker>) {
        (self.event, self.seq_refs)
    }
}

impl TryFrom<BatchRequest> for CheckedBatch {
    type Error = BatchSeqRefError;

    /// Checks every sequence reference of the batch, in the order of the
    /// events and, within an event, of its `seq_refs`. The first reference
    /// that fails is reported, with the position of the event that holds
    /// it; for one reference the checks run in the order of
    /// [`SeqRefProblem`]'s variants.
    fn try_from(request: BatchRequest) -> Result<Self, Self::Error> {
        let mut seen = BTreeSet::new();
        let events = request.events.into_iter().enumerate();
        let events = events.map(|(position, event)| checked_event(position, event, &mut seen));
        Ok(Self {
            events: events.collect::<Result<_, _>>()?,
        })
    }
}

/// The event at `position`, with its references checked, given the markers
/// `seen` before it, to which its markers are added.
fn checked_event(
    position: usize,
    event: BatchEvent,
    seen: &mut BTreeSet<i64>,
) -> Result<CheckedEvent, BatchSeqRefError> {
    let check = |seq_ref| checked(seq_ref, position, seen);
    let seq_refs = event.seq_refs.into_iter().map(check);
    let seq_refs = seq_refs.collect::<Result<_, _>>();
    Ok(CheckedEvent {
        event: event.event,
        seq_refs: seq_refs.map_err(|problem| BatchSeqRefError { position, problem })?,
    })
}

/// One reference of the event at `position`, checked, given the markers
/// `seen` before it, to which its marker is added.
fn checked(
    seq_ref: SeqRef,
    position: usize,
    seen: &mut BTreeSet<i64>,
) -> Result<SeqRefMarker, SeqRefProblem> {
    let SeqRef {
        marker,
        batch_index,
    } = seq_ref;
    if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
        return Err(SeqRefProblem::MarkerOutOfRange { marker });
    }
    if !seen.insert(marker) {
        return Err(SeqRefProblem::MarkerRepeated { marker });
    }
    match usize::try_from(batch_index) {
        Ok(index) if index < position => Ok(SeqRefMarker {
            marker,
            batch_index: index,
            ..SeqRefMarker::default()
        }),
        _ => Err(SeqRefProblem::NotEarlier { batch_index }),
    }
}
