//! Appending one event or a batch: the memory store's rules (Go:
//! `memorystore/append.go`), in one transaction of the database.

use std::collections::HashMap;

use gotoes::{
    BatchContext, Clock, ErasureConfig, Event, EventAlreadyExists, EventBatch, EventContent,
    EventKey, EventMetadata, IdempotencyConflict, PreparedEvent, Seq, idempotency_conflict_reason,
    patch_seq_ref_markers, seq_refs_as_written,
};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::sql::{self, storage};
use crate::{Error, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/batch_tests.rs"]
mod batch_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/idempotency_tests.rs"]
mod idempotency_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/random_seq_ref_tests.rs"]
mod random_seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/seq_ref_tests.rs"]
mod seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/tests.rs"]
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
struct Batch<'c> {
    connection: &'c Connection,
    highest: Option<Seq>,
    now: OffsetDateTime,
    seqs: Vec<Seq>,
    accepted: Vec<Event>,
    written: HashMap<EventKey, Written>,
}

impl<C: Clock> SqliteStore<C> {
    /// Appends `batch`, whole or not at all, and returns the sequences of
    /// its events in batch order, as the memory store's append does. Go:
    /// `Store.AddEventBatch`.
    ///
    /// One transaction, which takes `SQLite`'s write lock before it reads
    /// the counter: each event is prepared and refused or accepted as the
    /// memory store's are, the rows are inserted, the counter moves to the
    /// last sequence given, and the transaction commits. A refusal or a
    /// failure drops the transaction, which rolls back. Once committed, the
    /// events wake every live stream that would deliver one.
    pub(crate) fn append(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        let shared = self.shared();
        let mut connection = shared.database();
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage)?;
        let now = shared.clock.now();
        let mut accepting = Batch::new(&transaction, sql::highest(&transaction)?, now);
        let mut context = BatchContext::new(DEFAULT_OWNER, now, shared.markers.as_ref());
        for (position, prepared) in batch.prepare(&mut context).enumerate() {
            accepting.accept(prepared?, position)?;
        }
        let Batch { accepted, seqs, .. } = accepting;
        sql::insert(&transaction, &accepted)?;
        transaction.commit().map_err(storage)?;
        shared.subscribers().wake(&accepted, now);
        Ok(seqs)
    }
}

impl<'c> Batch<'c> {
    fn new(connection: &'c Connection, highest: Option<Seq>, now: OffsetDateTime) -> Self {
        Self {
            connection,
            highest,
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
        if let Some((schema_type, data, seq)) = sql::stored_by_key(self.connection, &prepared.key)?
        {
            let stored = EventContent {
                schema_type: &schema_type,
                data: data.as_bytes(),
            };
            let seq = Seq::try_from(seq).ok();
            return Err(duplicate(&prepared.schema_type, &patched, (stored, seq)));
        }
        if let Some(earlier) = self.written.get(&prepared.key) {
            return Err(duplicate(
                &written.schema_type,
                &written.data,
                (earlier.content(), None),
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
    /// counter's. Go: `memoryEvent`.
    fn stored_event(
        &self,
        prepared: &PreparedEvent,
        position: usize,
        data: Vec<u8>,
    ) -> Result<(Seq, Event), Error> {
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
        Some(reason) => Error::IdempotencyConflict(IdempotencyConflict::new(seq, reason)),
        None => Error::EventAlreadyExists(EventAlreadyExists::new(seq)),
    }
}
