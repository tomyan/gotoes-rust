//! The reads behind the snapshot append and the wait for a sequence (Go:
//! `snapshotOf` of `memorystore/snapshot_append.go`, and
//! `Store.WaitForSequence`).

use gotoes::query_rules::Selection;
use gotoes::{Clock, Event, Filter, Seq};

use super::database::Database;
use super::sql::{self, Candidates, Conditions};
use super::store::Store;
use crate::Error;

impl<D: Database, C: Clock> Store<D, C> {
    /// The visible events `filters` accept, copied. Go: `snapshotOf`.
    pub(crate) fn snapshot(&self, filters: Vec<Filter>) -> Result<Vec<Event>, Error> {
        let now = self.now();
        let conditions = Conditions::from(filters.clone());
        let selection = Selection::from(filters);
        let candidates = Candidates {
            conditions: &conditions,
            after: None,
            now,
        };
        sql::oldest(&*self.database(), &candidates, None, |events| {
            events
                .filter(|event| {
                    event
                        .as_ref()
                        .map_or(true, |event| selection.accepts(&event.metadata, now))
                })
                .collect()
        })?
    }
}

impl<D: Database, C> Store<D, C> {
    /// `Ok` when the store has given `seq` (a seed counts as given), at
    /// once: the store's events are visible when their append returns, so
    /// it never waits. Go: `Store.WaitForSequence`.
    pub(crate) fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        if sql::highest(&*self.database())? >= Some(seq) {
            Ok(())
        } else {
            Err(Error::SequenceNotAvailable { seq })
        }
    }
}
