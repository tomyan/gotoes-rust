//! Preparing an event for a batch append: the rules every store applies
//! before it stores anything. Ported from Go's `internal/store` at commit
//! d9c89c7: `PrepareBatchEvent` (`prepare_batch_event.go`), `PrepareEvent`
//! and `copyAndResolvePayload` (`append.go`), and the reference walk of
//! `internal/registry/seq_ref.go`.

mod context;
pub(crate) mod encode;
mod error;
mod id;
mod params;

#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod error_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod tests;

use std::error::Error as StdError;
use std::sync::Arc;

use time::{OffsetDateTime, UtcOffset};

use crate::non_empty::given;
use crate::{
    DrawMarkerError, ErasureConfig, Origin, Payload, SeqRefMarker, SeqRefMarkers,
    check_reserved_key, find_seq_ref_markers,
};
pub use context::BatchContext;
use encode::EncodePayload;
pub use error::{PrepareCause, PrepareError};
pub use params::EventParams;

/// The namespace of an event appended without one. Go: the literal in
/// `PrepareEvent`.
const DEFAULT_NAMESPACE: &str = "default";

/// The key an event is stored under once: a second append with the same
/// key is the same event, or a conflict. Go: `store.EventKey`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EventKey {
    /// The owner, the default applied.
    pub owner: String,
    /// The namespace, the default applied.
    pub namespace: String,
    /// The aggregate type.
    pub aggregate_type: String,
    /// The aggregate instance.
    pub aggregate_id: String,
    /// The event ID, given or made.
    pub id: String,
}

/// An event as a store appends it: its key, its schema type, its encoded
/// payload with a marker where each reference's sequence goes, and the
/// markers located in it. Go: `store.PreparedEvent`, with the markers
/// `store.PrepareBatchEvent` returns beside it, and without its `Payload`,
/// the copy of the caller's payload with its references resolved, which no
/// store reads.
///
/// [`PreparedEvent::prepare`] makes one from typed parameters, applying
/// Go's checks. Its fields are public, as a plain record a store reads;
/// one built by hand has had none of those checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedEvent {
    /// The key, the defaults applied.
    pub key: EventKey,
    /// The payload's schema type.
    pub schema_type: String,
    /// The payload's JSON, with a marker where each reference's sequence
    /// goes.
    pub data: String,
    /// When erasure is due, in UTC.
    pub erasure_expires_at: Option<OffsetDateTime>,
    /// The event's origin.
    pub origin: Origin,
    /// The references in `data`, located by [`find_seq_ref_markers`].
    pub markers: Vec<SeqRefMarker>,
}

impl PreparedEvent {
    /// Prepares the event at `position` of a batch, as every store appends
    /// it. Go: `store.PrepareBatchEvent`.
    ///
    /// In Go's order: the reserved key is refused; the batch's default
    /// owner and the default namespace are applied; the aggregate type and
    /// then the aggregate ID are required; an event without an ID is given
    /// a ULID made from the batch's time, which the store reads from its
    /// clock; the payload is encoded; each
    /// [`EventSeqRef`](crate::EventSeqRef) the encoding writes, in the
    /// order written, must name a position before `position`, and is given
    /// its own marker from the batch's markers; the payload
    /// is encoded again with the markers; the expiry is converted to UTC;
    /// and the markers are located in the encoded data.
    ///
    /// # Errors
    ///
    /// Returns the first refusal, with `position` and its cause.
    pub fn prepare<P, S, E>(
        position: usize,
        params: EventParams<P>,
        batch: &mut BatchContext<'_, S>,
    ) -> Result<Self, PrepareError>
    where
        P: Payload,
        S: FnMut() -> Result<i64, E>,
        E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
    {
        prepare_at(position, params, batch).map_err(|cause| PrepareError::new(position, cause))
    }
}

/// [`PreparedEvent::prepare`] with the refusal's position not yet added.
pub(crate) fn prepare_at<P, S, E>(
    position: usize,
    params: EventParams<P>,
    batch: &mut BatchContext<'_, S>,
) -> Result<PreparedEvent, PrepareCause>
where
    P: EncodePayload,
    S: FnMut() -> Result<i64, E>,
    E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
{
    check_reserved_key(
        params.namespace.as_deref().unwrap_or_default(),
        &params.aggregate_type,
    )
    .map_err(PrepareCause::ReservedKey)?;
    let key = event_key(&params, batch.default_owner(), batch.now())?;
    let (data, references) = params.payload.encode(position, batch.markers())?;
    let erasure_expires_at = expiry_in_utc(params.erasure)?;
    let markers =
        find_seq_ref_markers(data.as_bytes(), &references).map_err(PrepareCause::Markers)?;
    Ok(PreparedEvent {
        key,
        schema_type: params.payload.schema_type().to_owned(),
        data,
        erasure_expires_at,
        origin: params.origin,
        markers,
    })
}

/// The event's key with the defaults applied, after the two required
/// values are checked. Go: the first lines of `PrepareEvent`.
fn event_key<P>(
    params: &EventParams<P>,
    default_owner: &str,
    now: OffsetDateTime,
) -> Result<EventKey, PrepareCause> {
    let owner = given(params.owner.as_deref()).unwrap_or(default_owner);
    let namespace = given(params.namespace.as_deref()).unwrap_or(DEFAULT_NAMESPACE);
    if params.aggregate_type.is_empty() {
        return Err(PrepareCause::AggregateTypeRequired);
    }
    if params.aggregate_id.is_empty() {
        return Err(PrepareCause::AggregateIdRequired);
    }
    let id = match given(params.id.as_deref()) {
        Some(id) => id.to_owned(),
        None => id::new_ulid(now)?,
    };
    Ok(EventKey {
        owner: owner.to_owned(),
        namespace: namespace.to_owned(),
        aggregate_type: params.aggregate_type.clone(),
        aggregate_id: params.aggregate_id.clone(),
        id,
    })
}

pub(crate) fn encode_failure(error: serde_json::Error) -> PrepareCause {
    PrepareCause::Encode(Arc::new(error))
}

/// `batch_index` as a position, when it names an event before the one at
/// `position`; the refusal otherwise, a negative `batch_index` included.
/// The one statement of the rule that a reference names an earlier event,
/// for typed and encoded payloads alike. Go: the check in the resolver
/// `PrepareBatchEvent` hands `ResolveSeqRefsWith`.
pub(crate) fn earlier_position(batch_index: i64, position: usize) -> Result<usize, PrepareCause> {
    usize::try_from(batch_index)
        .ok()
        .filter(|index| *index < position)
        .ok_or(PrepareCause::BatchIndexOutOfBounds {
            batch_index,
            sequences: position,
        })
}

/// A marker for each reference, in the order written, and the reference
/// each stands for; the first reference to a position not before
/// `position`, or the marker source's first error, stops the walk. Go: the
/// resolver `PrepareBatchEvent` hands `ResolveSeqRefsWith`.
pub(crate) fn resolve<S, E>(
    position: usize,
    written: &[i64],
    markers: &mut SeqRefMarkers<S>,
) -> Result<(Vec<i64>, Vec<SeqRefMarker>), PrepareCause>
where
    S: FnMut() -> Result<i64, E>,
    E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
{
    let mut replacements = Vec::with_capacity(written.len());
    let mut references = Vec::with_capacity(written.len());
    for &batch_index in written {
        let index = earlier_position(batch_index, position)?;
        let marker = markers
            .draw()
            .map_err(|error| PrepareCause::MarkerSource(Arc::from(error.into())))?;
        replacements.push(marker);
        references.push(SeqRefMarker {
            marker,
            batch_index: index,
            ..SeqRefMarker::default()
        });
    }
    Ok((replacements, references))
}

/// The expiry converted to UTC, as Go's `PrepareEvent` converts it.
fn expiry_in_utc(erasure: Option<ErasureConfig>) -> Result<Option<OffsetDateTime>, PrepareCause> {
    erasure
        .and_then(|erasure| erasure.expires_at)
        .map(|time| {
            time.checked_to_offset(UtcOffset::UTC)
                .ok_or(PrepareCause::ExpiryOutOfRange(time))
        })
        .transpose()
}
