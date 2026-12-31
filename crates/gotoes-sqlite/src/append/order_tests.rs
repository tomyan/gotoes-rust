//! The order of the shared append's own refusals: the store's size check
//! (`refuse`) before the last sequence, and both before a row is stored.
//! The `SQLite` store has no size check and a last sequence no append
//! reaches, so these tests make the shared store with a small last
//! sequence and a check that refuses. Not in Go, which has neither.

use std::sync::Arc;

use gotoes::{Event, EventBatch, SystemClock, random_seq_ref_marker};
use gotoes_localstore::Lifecycle;
use rusqlite::Connection;

use crate::Error;
use crate::common::{Settings, Store, prepare};
use crate::fixture_tests::quote;

/// The shared store on a new database in memory, which may give sequences
/// up to `last_seq`.
fn store(last_seq: i64) -> Store<Connection, SystemClock> {
    let mut connection = Connection::open_in_memory().expect("a database in memory");
    prepare(&mut connection, None).expect("the tables");
    let settings = Settings {
        clock: SystemClock,
        markers: Arc::new(random_seq_ref_marker),
        lifecycle: Lifecycle::default(),
        last_seq,
    };
    Store::new(connection, settings)
}

/// Two quotes, at sequences 1 and 2 of a new store.
fn two_quotes() -> EventBatch {
    [quote("quote-1", "acme"), quote("quote-2", "speedy")]
        .into_iter()
        .collect()
}

/// A size check that refuses every batch.
fn too_large(_: &[Event]) -> Result<(), Error> {
    Err(Error::Storage {
        detail: "the size check refused the batch".to_owned(),
    })
}

#[test]
fn given_a_batch_past_the_last_sequence_that_the_size_check_refuses_then_the_size_refusal_is_returned()
 {
    let store = store(1);

    assert_eq!(
        store.append(two_quotes(), too_large),
        Err(Error::Storage {
            detail: "the size check refused the batch".to_owned(),
        })
    );
}

#[test]
fn given_a_batch_past_the_last_sequence_then_it_is_refused_and_nothing_is_stored() {
    let store = store(1);

    assert_eq!(
        store.append(two_quotes(), |_| Ok(())),
        Err(Error::SequencesExhausted)
    );
    assert_eq!(
        store.append(EventBatch::from(quote("quote-3", "acme")), |_| Ok(())),
        Ok(vec![gotoes_testkit::seq(1)])
    );
}
