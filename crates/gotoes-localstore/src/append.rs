//! The rules of an append's batch: which events a store is to store, or
//! the first refusal. Go: `appendBatchLocked`, `memoryEvent` and
//! `duplicateEventError` (`memorystore/append.go`), with
//! `store.SeqRefsAsWritten`.

use std::borrow::Cow;
use std::collections::HashMap;

use gotoes::{
    BatchContext, DrawMarkerError, ErasureConfig, Event, EventAlreadyExists, EventBatch,
    EventContent, EventKey, EventMetadata, IdempotencyConflict, PreparedEvent, Seq,
    idempotency_conflict_reason, patch_seq_ref_markers, seq_refs_as_written,
};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::Error;

#[cfg(test)]
mod tests;

/// The owner of an event appended without one. Go: the literal `"default"`
/// `appendBatchLocked` passes to `store.PrepareBatchEvent`.
const DEFAULT_OWNER: &str = "default";

/// The lookup of a stored key, which is all [`accept_batch`] reads of a
/// store.
pub trait StoredKeys {
    /// The store's failure of a read.
    type Error;

    /// The event stored under `key`, or `None`.
    ///
    /// # Errors
    ///
    /// The store's failure of the read, which [`accept_batch`] returns as
    /// [`Error::Store`].
    fn stored(&self, key: &EventKey) -> Result<Option<StoredEvent<'_>>, Self::Error>;
}

/// The event stored under a key, as far as a duplicate is compared and
/// reported: its schema type and payload JSON, and its sequence. A store
/// whose events are in memory lends them; one that reads a row hands it
/// over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEvent<'a> {
    /// The stored event's schema type.
    pub schema_type: Cow<'a, str>,
    /// The stored event's payload, as JSON.
    pub data: Cow<'a, [u8]>,
    /// The stored event's sequence, reported in the refusal; `None` for
    /// one the store cannot read as a [`Seq`].
    pub seq: Option<Seq>,
}

/// The events of `batch` as the store is to store them, in batch order,
/// or the first refusal, with nothing stored. Go: `appendBatchLocked`.
///
/// Each event in turn is prepared ([`EventBatch::prepare`]) with the owner
/// `default` for one without an owner, the time `now` and markers drawn
/// from `markers`; written with each marker as the batch position it
/// names, and its sequence references given the batch's earlier
/// sequences; refused when its key is stored (`keys`), as an identical
/// retry or a conflict, compared with the stored event; then refused when
/// its key is an earlier event's of the batch, compared with that event as
/// written, before sequences were given; then given the sequence after
/// `highest`, the store's highest sequence assigned, plus its position;
/// then its payload with sequences checked as JSON.
///
/// # Errors
///
/// [`Error::Prepare`], [`Error::SeqRef`], [`Error::EventAlreadyExists`],
/// [`Error::IdempotencyConflict`], [`Error::SequencesExhausted`] or
/// [`Error::PatchedData`] for the first event refused, and
/// [`Error::Store`] for a failed lookup of a key.
pub fn accept_batch<K: StoredKeys + ?Sized>(
    batch: EventBatch,
    keys: &K,
    highest: Option<Seq>,
    now: OffsetDateTime,
    markers: impl FnMut() -> Result<i64, DrawMarkerError>,
) -> Result<Vec<Event>, Error<K::Error>> {
    let mut accepting = Batch {
        keys,
        highest,
        now,
        seqs: Vec::new(),
        accepted: Vec::new(),
        written: HashMap::new(),
    };
    let mut context = BatchContext::new(DEFAULT_OWNER, now, markers);
    for (position, prepared) in batch.prepare(&mut context).enumerate() {
        accepting.accept(prepared.map_err(Error::Prepare)?, position)?;
    }
    Ok(accepting.accepted)
}

/// An event as written: its schema type, and its data with each marker
/// replaced by the batch position it names. Go: the `written` map's
/// values.
struct Written {
    schema_type: String,
    data: Vec<u8>,
}

/// A batch being accepted: the events accepted so far. Go: the locals of
/// `appendBatchLocked`.
struct Batch<'k, K: ?Sized> {
    keys: &'k K,
    highest: Option<Seq>,
    now: OffsetDateTime,
    seqs: Vec<Seq>,
    accepted: Vec<Event>,
    written: HashMap<EventKey, Written>,
}

impl<K: StoredKeys + ?Sized> Batch<'_, K> {
    /// Accepts the event at `position`, or refuses it. Go: the body of
    /// `appendBatchLocked`'s loop.
    fn accept(&mut self, prepared: PreparedEvent, position: usize) -> Result<(), Error<K::Error>> {
        let written = as_written(&prepared, position)?;
        let patched =
            patch_seq_ref_markers(prepared.data.as_bytes(), &prepared.markers, &self.seqs)
                .map_err(|source| Error::SeqRef { position, source })?;
        if let Some(stored) = self.keys.stored(&prepared.key).map_err(Error::Store)? {
            let content = EventContent {
                schema_type: &stored.schema_type,
                data: &stored.data,
            };
            return Err(duplicate(
                &prepared.schema_type,
                &patched,
                content,
                stored.seq,
            ));
        }
        if let Some(earlier) = self.written.get(&prepared.key) {
            return Err(duplicate(
                &written.schema_type,
                &written.data,
                earlier.content(),
                None,
            ));
        }
        let (seq, event) = self.stored_event(&prepared, position, patched.into_owned())?;
        self.written.insert(prepared.key, written);
        self.seqs.push(seq);
        self.accepted.push(event);
        Ok(())
    }

    /// The event at `position` as stored, with `data`, its data with
    /// sequence references patched, and its sequence, the next after the
    /// store's highest. Go: `memoryEvent`.
    fn stored_event(
        &self,
        prepared: &PreparedEvent,
        position: usize,
        data: Vec<u8>,
    ) -> Result<(Seq, Event), Error<K::Error>> {
        let seq = next_seq(self.highest, position)?;
        let not_json = |detail: String| Error::PatchedData { position, detail };
        let text = String::from_utf8(data).map_err(|error| not_json(error.to_string()))?;
        let data = RawValue::from_string(text).map_err(|error| not_json(error.to_string()))?;
        let mut metadata = EventMetadata::new(
            seq,
            prepared.key.clone(),
            self.now,
            prepared.schema_type.clone(),
        )
        .with_origin(prepared.origin.clone());
        if let Some(expires_at) = prepared.erasure_expires_at {
            metadata = metadata.with_erasure(ErasureConfig::at(expires_at));
        }
        Ok((seq, Event { metadata, data }))
    }
}

impl Written {
    fn content(&self) -> EventContent<'_> {
        EventContent {
            schema_type: &self.schema_type,
            data: &self.data,
        }
    }
}

/// The sequence of the event at `position`, after `highest`.
fn next_seq<E>(highest: Option<Seq>, position: usize) -> Result<Seq, Error<E>> {
    let after = highest.map_or(0, Seq::get);
    i64::try_from(position)
        .ok()
        .and_then(|position| after.checked_add(position)?.checked_add(1))
        .and_then(|seq| Seq::try_from(seq).ok())
        .ok_or(Error::SequencesExhausted)
}

/// `prepared` as written: each marker replaced by the batch position it
/// names. Go: `store.SeqRefsAsWritten`.
fn as_written<E>(prepared: &PreparedEvent, position: usize) -> Result<Written, Error<E>> {
    let data = seq_refs_as_written(prepared.data.as_bytes(), &prepared.markers, position)
        .map_err(|source| Error::SeqRef { position, source })?;
    Ok(Written {
        schema_type: prepared.schema_type.clone(),
        data: data.into_owned(),
    })
}

/// The refusal of a key held by the event of `stored` content and
/// sequence `seq`. Go: `duplicateEventError`.
fn duplicate<E>(
    schema_type: &str,
    data: &[u8],
    stored: EventContent<'_>,
    seq: Option<Seq>,
) -> Error<E> {
    let prepared = EventContent { schema_type, data };
    match idempotency_conflict_reason(prepared, stored) {
        Some(reason) => Error::IdempotencyConflict(IdempotencyConflict::new(seq, reason)),
        None => Error::EventAlreadyExists(EventAlreadyExists::new(seq)),
    }
}
