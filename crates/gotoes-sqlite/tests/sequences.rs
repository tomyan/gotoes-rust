//! Sequences across opening a file again: a sequence is never given twice,
//! even after the newest event is erased and the file is closed and opened.
//! The counter rule of founder decision 97 and `MAPPING.md` Area Q; Go has no
//! `SQLite` store, and its memory store keeps its highest sequence in memory
//! only.

use gotoes::{EraseScope, EraserStore, EventParams, EventStore, Payload, Seq};
use gotoes_sqlite::{OpenOptions, SqliteStore};
use temp_path::TempPath;

#[path = "support/temp_path.rs"]
mod temp_path;

#[derive(serde::Serialize)]
struct QuoteReceived {
    carrier: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(id: &str, delivery: &str) -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        carrier: "acme".to_owned(),
    };
    EventParams::new("delivery", delivery, payload)
        .with_namespace("quotes")
        .with_id(id)
}

fn seq(value: i64) -> Result<Seq, gotoes::SeqOutOfRange> {
    Seq::try_from(value)
}

#[tokio::test]
async fn given_the_newest_event_erased_when_the_file_is_opened_again_then_its_sequence_is_not_given_again()
-> Result<(), Box<dyn std::error::Error>> {
    let path = TempPath::new("no-reuse");
    {
        let store = SqliteStore::open(&path.0)?;
        assert_eq!(
            store.add_event(quote("quote-1", "delivery-1")).await?,
            seq(1)?
        );
        assert_eq!(
            store.add_event(quote("quote-2", "delivery-2")).await?,
            seq(2)?
        );
        let newest = EraseScope::new("default", "quotes", "delivery", "delivery-2")?;
        assert_eq!(store.erase_aggregate_events(&newest).await?, 1);
        assert_eq!(
            store.add_event(quote("quote-3", "delivery-3")).await?,
            seq(3)?
        );
        let newest = EraseScope::new("default", "quotes", "delivery", "delivery-3")?;
        assert_eq!(store.erase_aggregate_events(&newest).await?, 1);
    }
    let store = SqliteStore::open(&path.0)?;

    assert_eq!(
        store.add_event(quote("quote-4", "delivery-4")).await?,
        seq(4)?
    );
    store.wait_for_sequence(seq(3)?).await?;
    Ok(())
}

#[tokio::test]
async fn given_a_seeded_file_with_every_event_erased_when_opened_again_then_sequences_go_on()
-> Result<(), Box<dyn std::error::Error>> {
    let path = TempPath::new("seeded-no-reuse");
    {
        let store = OpenOptions::new().seeded_after(seq(500)?).open(&path.0)?;
        assert_eq!(
            store.add_event(quote("quote-1", "delivery-1")).await?,
            seq(501)?
        );
        let delivery = EraseScope::new("default", "quotes", "delivery", "delivery-1")?;
        assert_eq!(store.erase_aggregate_events(&delivery).await?, 1);
    }
    let store = SqliteStore::open(&path.0)?;

    assert_eq!(
        store.add_event(quote("quote-2", "delivery-2")).await?,
        seq(502)?
    );
    Ok(())
}
