//! Appending one event or a batch. Go: `memorystore/append.go`.

use std::collections::HashMap;

use gotoes::{
    ErasureConfig, Event, EventContent, EventKey, EventMetadata, EventParams, Payload,
    PreparedEvent, Seq, SeqRefMarkers, idempotency_conflict_reason, patch_seq_ref_markers,
    seq_refs_as_written,
};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::store::State;
use crate::{Error, MemoryStore};

#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod idempotency_tests;
#[cfg(test)]
mod random_seq_ref_tests;
#[cfg(test)]
mod seq_ref_tests;
#[cfg(test)]
mod tests;

/// The owner of an event appended without one. Go: the literal `"default"`
/// `appendBatchLocked` passes to `store.PrepareBatchEvent`.
const DEFAULT_OWNER: &str = "default";

/// An event as written: its schema type, and its data with each marker
/// replaced by the batch position it names. Go: the `written` map's
/// values.
struct Written {
    schema_type: String,
    data: Vec<u8>,
}

/// A batch being appended: the events accepted so far. Go: the locals of
/// `appendBatchLocked`.
struct Batch<'s> {
    state: &'s State,
    now: OffsetDateTime,
    seqs: Vec<Seq>,
    accepted: Vec<Event>,
    written: HashMap<EventKey, Written>,
}

impl MemoryStore {
    /// Appends one event and returns its sequence. Go: `Store.AddEvent`, a
    /// batch of one.
    ///
    /// # Errors
    ///
    /// As [`add_event_batch`](Self::add_event_batch). An identical retry of
    /// a stored event is [`Error::EventAlreadyExists`], which holds the
    /// stored event's sequence.
    pub fn add_event<P: Payload>(&self, params: EventParams<P>) -> Result<Seq, Error> {
        let seqs = self.append_locked(&mut self.write(), [params])?;
        // A batch of one that is stored has one sequence; an empty result
        // cannot follow, and is read as no sequence left to give.
        seqs.into_iter().next().ok_or(Error::SequencesExhausted)
    }

    /// Appends a batch, whole or not at all, and returns the sequences of
    /// its events in batch order. Go: `Store.AddEventBatch`.
    ///
    /// Each event is prepared ([`PreparedEvent::prepare`]) with the owner
    /// `default` for one without an owner and the time read once for the
    /// batch; its sequence references are given the sequences of the
    /// batch's earlier events. An event whose key is stored is refused as
    /// an identical retry or a conflict, compared with the stored event;
    /// then one whose key is an earlier event's of the batch, compared
    /// with that event as written, before sequences were given.
    ///
    /// # Errors
    ///
    /// The first refusal, after which nothing is stored:
    /// [`Error::Prepare`], [`Error::SeqRef`] or [`Error::PatchedData`] for
    /// an event that cannot be prepared; [`Error::EventAlreadyExists`] or
    /// [`Error::IdempotencyConflict`] for a key that is stored or repeated;
    /// [`Error::SequencesExhausted`] when an event that is to be stored,
    /// prepared and its key not refused, would need a sequence above
    /// `i64::MAX`.
    pub fn add_event_batch<P: Payload>(
        &self,
        events: impl IntoIterator<Item = EventParams<P>>,
    ) -> Result<Vec<Seq>, Error> {
        let events: Vec<EventParams<P>> = events.into_iter().collect();
        self.append_locked(&mut self.write(), events)
    }

    /// Appends a batch under the lock `state` is held by. Go:
    /// `appendBatchLocked`.
    fn append_locked<P: Payload>(
        &self,
        state: &mut State,
        events: impl IntoIterator<Item = EventParams<P>>,
    ) -> Result<Vec<Seq>, Error> {
        // The caller collected `events` before it took the lock, or passes
        // an array: no code of the caller's runs here but a payload's
        // `Serialize`.
        let mut markers = SeqRefMarkers::new(self.markers());
        let mut batch = Batch::new(state, OffsetDateTime::now_utc());
        for (position, params) in events.into_iter().enumerate() {
            let prepared =
                PreparedEvent::prepare(position, params, DEFAULT_OWNER, batch.now, &mut markers)?;
            batch.accept(prepared, position)?;
        }
        let accepted = batch.accepted;
        Ok(commit(state, accepted))
    }
}

impl<'s> Batch<'s> {
    fn new(state: &'s State, now: OffsetDateTime) -> Self {
        Self {
            state,
            now,
            seqs: Vec::new(),
            accepted: Vec::new(),
            written: HashMap::new(),
        }
    }

    /// Accepts the event at `position`, or refuses it. Go: the body of
    /// `appendBatchLocked`'s loop.
    fn accept(&mut self, prepared: PreparedEvent, position: usize) -> Result<(), Error> {
        let written = as_written(&prepared, position)?;
        let patched =
            patch_seq_ref_markers(prepared.data.as_bytes(), &prepared.markers, &self.seqs)
                .map_err(|source| Error::SeqRef { position, source })?;
        if let Some(stored) = self.stored(&prepared.key) {
            return Err(duplicate(&prepared.schema_type, &patched, stored));
        }
        if let Some(earlier) = self.written.get(&prepared.key) {
            return Err(duplicate(
                &written.schema_type,
                &written.data,
                (earlier.content(), None),
            ));
        }
        let seq = next_seq(self.state.highest, position)?;
        let event = stored_event(&prepared, position, seq, self.now, patched.into_owned())?;
        self.written.insert(prepared.key, written);
        self.seqs.push(seq);
        self.accepted.push(event);
        Ok(())
    }

    /// The stored event with `key`: its content and its sequence.
    fn stored(&self, key: &EventKey) -> Option<(EventContent<'s>, Option<Seq>)> {
        let event = self
            .state
            .keys
            .get(key)
            .and_then(|seq| self.state.event(*seq))?;
        let content = EventContent {
            schema_type: &event.metadata.schema_type,
            data: event.data.get().as_bytes(),
        };
        Some((content, Some(event.metadata.seq)))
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
fn next_seq(highest: Option<Seq>, position: usize) -> Result<Seq, Error> {
    let after = highest.map_or(0, Seq::get);
    i64::try_from(position)
        .ok()
        .and_then(|position| after.checked_add(position)?.checked_add(1))
        .and_then(|seq| Seq::try_from(seq).ok())
        .ok_or(Error::SequencesExhausted)
}

/// `prepared` as written: each marker replaced by the batch position it
/// names. Go: `store.SeqRefsAsWritten`.
fn as_written(prepared: &PreparedEvent, position: usize) -> Result<Written, Error> {
    let data = seq_refs_as_written(prepared.data.as_bytes(), &prepared.markers, position)
        .map_err(|source| Error::SeqRef { position, source })?;
    Ok(Written {
        schema_type: prepared.schema_type.clone(),
        data: data.into_owned(),
    })
}

/// The refusal of a key held by `stored`, the content and sequence of the
/// event that holds it. Go: `duplicateEventError`.
fn duplicate(schema_type: &str, data: &[u8], stored: (EventContent<'_>, Option<Seq>)) -> Error {
    let (stored, seq) = stored;
    let prepared = EventContent { schema_type, data };
    match idempotency_conflict_reason(prepared, stored) {
        Some(reason) => Error::IdempotencyConflict { seq, reason },
        None => Error::EventAlreadyExists { seq },
    }
}

/// The event as stored. Go: `memoryEvent`.
fn stored_event(
    prepared: &PreparedEvent,
    position: usize,
    seq: Seq,
    created: OffsetDateTime,
    data: Vec<u8>,
) -> Result<Event, Error> {
    let not_json = |detail: String| Error::PatchedData { position, detail };
    let text = String::from_utf8(data).map_err(|error| not_json(error.to_string()))?;
    let data = RawValue::from_string(text).map_err(|error| not_json(error.to_string()))?;
    let mut metadata = EventMetadata::new(
        seq,
        prepared.key.clone(),
        created,
        prepared.schema_type.clone(),
        prepared.origin.clone(),
    );
    if let Some(expires_at) = prepared.erasure_expires_at {
        metadata = metadata.with_erasure(ErasureConfig {
            expires_at: Some(expires_at),
        });
    }
    Ok(Event { metadata, data })
}

/// Stores the accepted events and returns their sequences. Go:
/// `commitLocked`. Room is made before anything is changed, so nothing
/// after can panic part way and leave the state changed in part.
fn commit(state: &mut State, accepted: Vec<Event>) -> Vec<Seq> {
    state.events.reserve(accepted.len());
    state.keys.reserve(accepted.len());
    let mut seqs = Vec::with_capacity(accepted.len());
    for event in accepted {
        let seq = event.metadata.seq;
        state.keys.insert(key_of(&event.metadata), seq);
        state.highest = Some(seq);
        state.events.push(event);
        seqs.push(seq);
    }
    seqs
}

/// The key `metadata` is stored under. Go: `eventKey`.
pub(crate) fn key_of(metadata: &EventMetadata) -> EventKey {
    EventKey {
        owner: metadata.owner.clone(),
        namespace: metadata.namespace.clone(),
        aggregate_type: metadata.aggregate_type.clone(),
        aggregate_id: metadata.aggregate_id.clone(),
        id: metadata.id.clone(),
    }
}
