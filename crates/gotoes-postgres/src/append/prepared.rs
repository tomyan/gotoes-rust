//! The events of a batch as the append statement takes them.
//!
//! [`PreparedEvent`] is `gotoes::PreparedEvent`: what Go's
//! `store.PrepareBatchEvent` returns for one event, the `store.PreparedEvent`
//! and the located markers, which `gotoes::PreparedEvent::prepare` makes
//! (slice A2c). What Go's `prepareBatch` does after it, the as-written form
//! and the search for a key repeated in the batch, is here.

use std::collections::HashMap;

use gotoes::patch_seq_ref_markers;

use super::error::AppendError;
use super::result::StoredContent;

pub(crate) use gotoes::{EventKey, PreparedEvent};

/// One event of the batch and its data as the caller wrote it. Go:
/// `preparedBatchEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparedBatchEvent<'a> {
    /// The event.
    pub(crate) event: &'a PreparedEvent,
    /// The data with each marker replaced by the batch position it names:
    /// two copies of one event carry different markers and the same form
    /// here. Go: `asWritten`, from `store.SeqRefsAsWritten`.
    pub(crate) as_written: Vec<u8>,
}

/// A batch that names one key twice: the events before the repeat, the
/// repeat, and its earlier copy.
#[derive(Debug)]
pub(crate) struct RepeatedKey<'a> {
    /// The events before the repeat, in batch order.
    pub(crate) earlier: Vec<PreparedBatchEvent<'a>>,
    /// The event that repeats a key.
    pub(crate) repeated: PreparedBatchEvent<'a>,
    /// The first event under the same key, as Go keeps it to compare with:
    /// its schema type and its data as written, with sequence 0.
    pub(crate) own_copy: StoredContent,
}

/// Why [`prepare_batch`] stopped.
#[derive(Debug)]
pub(crate) enum PrepareRefusal<'a> {
    /// An event's as-written form could not be made.
    Error(AppendError),
    /// A key is repeated; the caller reads the table to report it.
    Repeated(RepeatedKey<'a>),
}

/// The batch's events with their as-written forms, in batch order, or the
/// first event, in batch order, that could not be prepared or that repeats
/// an earlier event's key. The part of Go's `prepareBatch` after
/// `store.PrepareBatchEvent`.
pub(crate) fn prepare_batch(
    events: &[PreparedEvent],
) -> Result<Vec<PreparedBatchEvent<'_>>, PrepareRefusal<'_>> {
    let mut prepared: Vec<PreparedBatchEvent<'_>> = Vec::with_capacity(events.len());
    let mut keys: HashMap<&EventKey, usize> = HashMap::with_capacity(events.len());
    for (position, event) in events.iter().enumerate() {
        let batch_event = prepare_batch_event(position, event).map_err(PrepareRefusal::Error)?;
        if let Some(&copy) = keys.get(&event.key) {
            // `copy` is a position already pushed to `prepared`.
            let copy = &prepared[copy];
            let own_copy = StoredContent {
                seq: 0,
                schema_type: copy.event.schema_type.clone(),
                data: copy.as_written.clone(),
            };
            return Err(PrepareRefusal::Repeated(RepeatedKey {
                earlier: prepared,
                repeated: batch_event,
                own_copy,
            }));
        }
        keys.insert(&event.key, position);
        prepared.push(batch_event);
    }
    Ok(prepared)
}

/// The event at `position` with its as-written form. Go: the part of
/// `prepareBatchEvent` after `store.PrepareBatchEvent`.
fn prepare_batch_event(
    position: usize,
    event: &PreparedEvent,
) -> Result<PreparedBatchEvent<'_>, AppendError> {
    // Go's store.SeqRefsAsWritten: the "sequence" of each earlier
    // position is the position itself.
    let positions: Vec<i64> = (0_i64..).take(position).collect();
    let as_written = patch_seq_ref_markers(event.data.as_bytes(), &event.markers, &positions)
        .map_err(|source| AppendError::Prepare { position, source })?
        .into_owned();
    Ok(PreparedBatchEvent { event, as_written })
}
