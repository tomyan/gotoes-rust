//! Appending one event or a batch. Go: `memorystore/append.go`. The batch
//! rules are `gotoes-localstore`'s [`accept_batch`].

use std::borrow::Cow;
use std::convert::Infallible;

use gotoes::{Clock, Event, EventBatch, EventKey, Seq};
use gotoes_localstore::{StoredEvent, StoredKeys, accept_batch};

use crate::store::{State, key_of};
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

impl<C: Clock> MemoryStore<C> {
    /// Appends `batch`, whole or not at all, and returns the sequences of
    /// its events in batch order. Go: `Store.AddEventBatch`, whose
    /// `AddEvent` appends a batch of one.
    ///
    /// Each event is prepared ([`EventBatch::prepare`]) with the owner
    /// `default` for one without an owner and the time read once for the
    /// batch; its sequence references are given the sequences of the
    /// batch's earlier events. An event whose key is stored is refused as
    /// an identical retry or a conflict, compared with the stored event;
    /// then one whose key is an earlier event's of the batch, compared
    /// with that event as written, before sequences were given. Once
    /// stored, the events wake every live stream that would deliver one.
    pub(crate) fn append(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        let shared = self.shared();
        let mut state = shared.write();
        let now = shared.clock.now();
        let markers = shared.markers.as_ref();
        let accepted =
            accept_batch(batch, &*state, state.highest, now, markers).map_err(Error::from_local)?;
        let first = state.events.len();
        let seqs = commit(&mut state, accepted);
        shared
            .subscribers()
            .wake(state.events.get(first..).unwrap_or_default(), now);
        Ok(seqs)
    }
}

impl StoredKeys for State {
    type Error = Infallible;

    /// The stored event with `key`, lent: a read of memory, which cannot
    /// fail.
    fn stored(&self, key: &EventKey) -> Result<Option<StoredEvent<'_>>, Infallible> {
        let stored = self.keys.get(key).and_then(|seq| self.event(*seq));
        Ok(stored.map(|event| StoredEvent {
            schema_type: Cow::Borrowed(event.metadata.schema_type.as_str()),
            data: Cow::Borrowed(event.data.get().as_bytes()),
            seq: Some(event.metadata.seq),
        }))
    }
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
