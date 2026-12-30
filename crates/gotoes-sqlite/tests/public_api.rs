//! Uses the crate as an application does: only through its public items,
//! naming every error variant and the open options. Every other test is inside the crate and
//! would still pass if an item here stopped being public.

use std::convert::Infallible;

use futures_util::StreamExt;
use gotoes::{
    ConsistentSnapshotStore, Delivery, EraseScope, EraserStore, EventBatch, EventParams,
    EventStore, HealthReporter, HealthState, Payload, PrepareError, QueryOptions, Seq,
    SnapshotError, StoreError, StoreErrorKind, SystemClock,
};
use gotoes_sqlite::{Error, OpenError, OpenOptions, QueryStream, SqliteStore, StartError};

#[derive(serde::Serialize)]
struct QuoteReceived {
    carrier: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// How long the test waits for a stream's item: a stream on a database in
/// memory delivers in microseconds once the event is appended, so a second
/// is chosen, not measured, and a read still waiting has failed.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(1);

/// `future`'s output, or the failure of a wait past [`DEADLINE`].
async fn within<F: std::future::Future>(
    future: F,
) -> Result<F::Output, tokio::time::error::Elapsed> {
    tokio::time::timeout(DEADLINE, future).await
}

fn quote(id: &str) -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        carrier: "acme".to_owned(),
    };
    EventParams::new("delivery", "delivery-1", payload)
        .with_namespace("quotes")
        .with_id(id)
}

/// The kind of each variant, so that a variant cannot stop being public
/// or change shape unseen.
fn kind(error: &Error) -> StoreErrorKind {
    match error {
        Error::Prepare(prepare) => prepare_kind(prepare),
        Error::SeqRef {
            position: _,
            source,
        } => source.kind(),
        Error::PatchedData {
            position: _,
            detail: _,
        }
        | Error::SequenceNotAvailable { seq: _ }
        | Error::SequencesExhausted
        | Error::Storage { detail: _ } => StoreErrorKind::Other,
        Error::EventAlreadyExists(gotoes::EventAlreadyExists { seq: _seq, .. }) => {
            StoreErrorKind::EventAlreadyExists
        }
        Error::IdempotencyConflict(gotoes::IdempotencyConflict {
            seq: _seq,
            reason: _reason,
            ..
        }) => StoreErrorKind::IdempotencyConflict,
        Error::EventNotFound(gotoes::EventNotFound { seq: _seq, .. }) => {
            StoreErrorKind::EventNotFound
        }
        Error::SequenceNotCommitted(gotoes::SequenceNotCommitted {
            wanted: _wanted,
            highest: _highest,
            ..
        }) => StoreErrorKind::SequenceNotCommitted,
        Error::StoreNotStarted => StoreErrorKind::StoreNotStarted,
        Error::StoreClosed => StoreErrorKind::StoreClosed,
        Error::StreamClosed => StoreErrorKind::StreamClosed,
        Error::NotSupported(gotoes::NotSupported {
            operation: _operation,
            ..
        }) => StoreErrorKind::NotSupported,
        _ => error.kind(),
    }
}

fn prepare_kind(error: &PrepareError) -> StoreErrorKind {
    error.kind()
}

fn start_error_text(error: StartError) -> &'static str {
    match error {
        StartError::AlreadyStarted => "already started",
        StartError::Closed => "closed",
        StartError::NoRuntime => "no runtime",
        _ => "other",
    }
}

#[tokio::test]
async fn given_the_public_items_then_a_store_appends_reads_streams_erases_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    let store: SqliteStore<SystemClock> = SqliteStore::open_in_memory()?;
    store.start()?;
    assert_eq!(
        start_error_text(store.start().unwrap_err()),
        "already started"
    );

    let mut live: QueryStream = store
        .query_events(
            Vec::new(),
            QueryOptions::default().with_delivery(Delivery::Live),
        )
        .await;
    let seqs = store
        .add_event_batch(EventBatch::from_iter([quote("quote-1"), quote("quote-2")]))
        .await?;
    assert_eq!(seqs, [Seq::try_from(1)?, Seq::try_from(2)?]);
    assert_eq!(
        within(live.next())
            .await?
            .ok_or("no event")??
            .event
            .metadata
            .id,
        "quote-1"
    );

    let retry = store.add_event(quote("quote-1")).await.unwrap_err();
    assert_eq!(kind(&retry), retry.kind());
    assert_eq!(store.event_by_seq(seqs[1]).await?.metadata.id, "quote-2");
    store.wait_for_sequence(seqs[1]).await?;

    snapshot_erase_and_close(&store, live).await
}

fn snapshot_store_error(error: SnapshotError<Error, Infallible>) -> Error {
    match error {
        SnapshotError::Store(error) => error,
    }
}

async fn snapshot_erase_and_close(
    store: &SqliteStore,
    mut live: QueryStream,
) -> Result<(), Box<dyn std::error::Error>> {
    let built = store
        .append_event_from_snapshot(Vec::new(), |_| async {
            Ok::<_, Infallible>(quote("rollup-1"))
        })
        .await;
    assert_eq!(built.map_err(snapshot_store_error)?, Seq::try_from(3)?);
    let scope = EraseScope::new("default", "quotes", "delivery", "delivery-1")?;
    let erased = store.erase_aggregate_events(&scope).await?;
    let health = store.health().state;
    assert_eq!((erased, health), (3, HealthState::Ok));

    store.close();
    assert_eq!(
        within(live.next()).await?.ok_or("ended")?.map(|_| ()),
        Err(Error::StreamClosed)
    );
    assert_eq!(kind(&Error::StreamClosed), StoreErrorKind::StreamClosed);
    Ok(())
}

/// The text of each variant, so that a variant cannot stop being public or
/// change shape unseen.
fn open_error_text(error: &OpenError) -> String {
    match error {
        OpenError::Storage { detail } => format!("storage: {detail}"),
        OpenError::SeedMismatch { seed, stored } => format!("seed {seed}, stored {stored:?}"),
        _ => error.to_string(),
    }
}

#[test]
fn given_the_public_items_then_a_store_opens_seeded_and_an_open_is_refused()
-> Result<(), Box<dyn std::error::Error>> {
    let options: OpenOptions = OpenOptions::default().seeded_after(Seq::try_from(40)?);
    let store: SqliteStore<SystemClock> = options.clone().clock(SystemClock).open_in_memory()?;
    let _copy: SqliteStore = store.clone();
    assert_eq!(format!("{store:?}"), "SqliteStore { .. }");

    let missing = std::env::temp_dir().join("gotoes-sqlite-public-api-missing");
    let refused = OpenOptions::new()
        .open(missing.join("quotes.db"))
        .unwrap_err();
    assert!(
        open_error_text(&refused).starts_with("storage: "),
        "{refused}"
    );
    let refused = SqliteStore::open(missing.join("quotes.db")).unwrap_err();
    let _boxed: Box<dyn std::error::Error> = Box::new(refused);
    let mismatch = OpenError::SeedMismatch {
        seed: Seq::try_from(40)?,
        stored: None,
    };
    assert_eq!(open_error_text(&mismatch), "seed 40, stored None");
    Ok(())
}
