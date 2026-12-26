//! The sequence counter of the `SQLite` prototype (spike SQ0): sequences
//! come from a counter row updated in the transaction of each append, so
//! erasing the newest event does not give its sequence again, a refused
//! batch takes none, and a database opened again goes on from its
//! counter. Go has no `SQLite` store; these tests are the spike's own.

#![expect(
    clippy::expect_used,
    reason = "test support: a store that does not open, or a sequence out of range, fails the test"
)]

use std::path::PathBuf;

use gotoes::{EraseScope, EraserStore, EventBatch, EventParams, EventStore, Payload, Seq};
use gotoes_sqlite::SqliteStore;
use gotoes_testkit::ManualClock;

#[derive(serde::Serialize)]
struct QuoteReceived {
    carrier: String,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(delivery: &str, carrier: &str) -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        carrier: carrier.into(),
        price: "12.50".into(),
    };
    EventParams::new("delivery", delivery, payload)
        .with_namespace("quotes")
        .with_id(format!("{delivery}-{carrier}"))
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a positive sequence")
}

fn store() -> SqliteStore<ManualClock> {
    SqliteStore::with_clock(ManualClock::default()).expect("a store in memory opens")
}

#[tokio::test]
async fn given_the_newest_event_erased_when_an_event_is_appended_then_its_sequence_is_not_given_again()
 {
    let store = store();
    store.add_event(quote("delivery-1", "acme")).await.unwrap();
    store.add_event(quote("delivery-2", "swift")).await.unwrap();
    let scope = EraseScope::new("default", "quotes", "delivery", "delivery-2").unwrap();
    assert_eq!(store.erase_aggregate_events(&scope).await.unwrap(), 1);

    let next = store.add_event(quote("delivery-3", "rapid")).await.unwrap();

    assert_eq!(next, seq(3));
}

#[tokio::test]
async fn given_a_refused_batch_when_an_event_is_appended_then_the_batch_took_no_sequence() {
    let store = store();
    store.add_event(quote("delivery-1", "acme")).await.unwrap();
    let repeated: EventBatch = [quote("delivery-2", "swift"), quote("delivery-2", "swift")]
        .into_iter()
        .collect();
    assert!(store.add_event_batch(repeated).await.is_err());

    let next = store.add_event(quote("delivery-3", "rapid")).await.unwrap();

    assert_eq!(next, seq(2));
    assert!(store.event_by_seq(seq(3)).await.is_err());
}

#[tokio::test]
async fn given_a_batch_when_it_is_appended_then_its_sequences_run_on_from_the_counter() {
    let store = store();
    store.add_event(quote("delivery-1", "acme")).await.unwrap();
    let batch: EventBatch = [quote("delivery-2", "swift"), quote("delivery-2", "rapid")]
        .into_iter()
        .collect();

    let seqs = store.add_event_batch(batch).await.unwrap();

    assert_eq!(seqs, vec![seq(2), seq(3)]);
    store.wait_for_sequence(seq(3)).await.unwrap();
    assert!(store.wait_for_sequence(seq(4)).await.is_err());
}

/// A database file under the system's temporary directory, unique to this
/// process and test, removed when dropped.
struct DatabaseFile(PathBuf);

impl Drop for DatabaseFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[tokio::test]
async fn given_a_database_file_with_its_newest_event_erased_when_it_is_opened_again_then_its_counter_goes_on()
 {
    let file = DatabaseFile(std::env::temp_dir().join(format!(
        "gotoes-sqlite-spike-{}-counter.db",
        std::process::id()
    )));
    let first = SqliteStore::open(&file.0, ManualClock::default()).unwrap();
    first.add_event(quote("delivery-1", "acme")).await.unwrap();
    first.add_event(quote("delivery-2", "swift")).await.unwrap();
    let scope = EraseScope::new("default", "quotes", "delivery", "delivery-2").unwrap();
    first.erase_aggregate_events(&scope).await.unwrap();
    drop(first);

    let again = SqliteStore::open(&file.0, ManualClock::default()).unwrap();
    let next = again.add_event(quote("delivery-3", "rapid")).await.unwrap();

    assert_eq!(next, seq(3));
    let kept = again.event_by_seq(seq(1)).await.unwrap();
    assert_eq!(kept.data.get(), r#"{"carrier":"acme","price":"12.50"}"#);
}
