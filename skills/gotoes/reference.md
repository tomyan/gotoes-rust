# GoToES reference for application code

Tables and further examples for `SKILL.md`. Every code block here was compiled
and run as a test against the crates at commit `1ead00c`, in the same scratch
crate as `SKILL.md`'s blocks (the payload types `QuoteRequested` and
`QuoteAccepted`, and `accept_quote`, are defined there). Each block shows only
the `use` lines it adds to the blocks before it, here and in `SKILL.md`.

## Start positions (`gotoes::Start`)

| Variant | Historical read | Live read |
|---|---|---|
| `Beginning` (default) | every matching event | every matching event, then new ones |
| `AfterSeq(seq)` | matching events with sequence above `seq` | the same, then new ones; the resume start |
| `Time(t)` | events created at or after `t` | the same, then new ones; `start_time()` is the instant compared |
| `Interval(d)` | events created within `d` before the query was made (fixed when it is made) | the same, then new ones |
| `Now` | nothing | only events appended after the query; `start_after()` is the store's end when it opened |
| `LatestN(n)` | the last `n` matching events, oldest first; `window()` gives count, first and last | those, then new ones |
| `LatestOfSchemaType(s)` | from the newest event of schema type `s` (at or below `to_seq`) that any filter accepts with its schema types ignored: one boundary for the whole filter list. Every event from the boundary on, the boundary included, is delivered only if the filters accept it. No boundary: from the beginning | the same, then new ones |

`to_seq` bounds every start; `limit` takes the first `limit` events selected and
then ends the stream, live or historical.

## Store errors (`gotoes_memorystore::Error`, `gotoes_sqlite::Error`)

Both enums have the same variants (SQLite adds `Storage` and `Unusable`). `kind()` is from the
`gotoes::StoreError` trait.

| Variant | When | `kind()` | What the application does |
|---|---|---|---|
| `EventAlreadyExists(e)` | identical retry of a stored key, or of an earlier event of the same batch | `EventAlreadyExists` | success; `existing_seq()` is the stored sequence (`None` within a batch) |
| `IdempotencyConflict(e)` | same key, different schema type or payload | `IdempotencyConflict` | caller bug; `conflict_reason()` says which |
| `Prepare(e)` | invalid event: empty aggregate type or ID, reserved key, payload that does not encode, reference not to an earlier position | `ReservedKey`, `InvalidSeqRef` or `Other` | fix the input; `batch_position()` names the event; `e.cause()` is a `PrepareCause` |
| `SeqRef { position, .. }` | a reference refused while sequences were written in | from the source (`InvalidSeqRef`) | as `Prepare` |
| `PatchedData { .. }` | internal check after writing sequences in | `Other` | report; not expected |
| `SequencesExhausted` | no sequence left below `i64::MAX` | `Other` | report |
| `EventNotFound(e)` | `event_by_seq` of a sequence never stored, erased, expired, or at or below a seed | `EventNotFound` | treat as absent |
| `SequenceNotCommitted(e)` | historical read with `at_least` above the highest sequence | `SequenceNotCommitted` | wait or retry |
| `SequenceNotAvailable { seq }` | `wait_for_sequence` of a sequence not yet assigned | `Other` | do not wait for sequences you did not get back from an append |
| `StoreNotStarted` | live query before `start()` (first stream item) | `StoreNotStarted` | call `start()` at startup |
| `StoreClosed` | live query after `close()` | `StoreClosed` | shutting down |
| `StreamClosed` | live stream's item after `close()` | `StreamClosed` | stop reading |
| `NotSupported(e)` | a start or delivery this store does not know | `NotSupported` | |
| `Storage { detail }` (SQLite only) | SQLite failed, or a row could not be read back | `Other` | a failed append stored nothing and took no sequence; a failed read is tried again at the next poll |
| `Unusable(reason)` (SQLite only) | the sequence counter was changed or deleted by another writer after `open` (`UnusableDatabase::NoCounter`, `CounterBelowZero`, `SeedBelowOne`, `CounterBelowSeed`) | `Other` | stop writing to the file and find the other writer; nothing was stored, and a read is tried again at the next poll |

Other errors: `StartError` (`AlreadyStarted`, `Closed`, `NoRuntime`) from
`start()`; `gotoes_sqlite::OpenError` (`Storage { detail }`,
`Unusable(reason)`, `SeedMismatch { seed, stored }`) from opening, where
`Storage` is a failure of SQLite and `Unusable` holds a
`gotoes_sqlite::UnusableDatabase` naming why the file is not one this store
wrote: `UnknownSchemaVersion { found }` (a later store's file, or a version
below 1), `MissingColumn { table, column }` (a table without a column the store
uses), `EventsWithoutCounter`,
or a counter the store did not write. `gotoes_durableobject` has the same
`OpenError::Unusable` and `UnusableDatabase`, its tables named `gotoes_events`
and so on; `gotoes::EraseScopeError` from
`EraseScope::new` with an empty value; `gotoes::SnapshotError::{Store, Build}`
from `append_event_from_snapshot`.

## `StoreErrorKind` values you may see from other stores

`PrimaryUnavailable`, `ReplicaBehind` (PostgreSQL with replicas),
`StoreReadOnly`, `EventEvicted`, `WaitTimeout` (PostgreSQL's
`wait_for_sequence` deadline). `StoreErrorKind` is `#[non_exhaustive]`.

## Duplicate and conflict, step by step

```rust
use gotoes::{IdempotencyConflictReason, StoreError, StoreErrorKind};
use gotoes_memorystore::MemoryStore;

#[tokio::test]
async fn duplicate_and_conflict() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    let accepted = |price_pence| {
        EventParams::new("quote", "quote-1", QuoteAccepted { price_pence })
            .with_namespace("carrier_a")
            .with_id("accept-req-77")
    };

    let first = store.add_event(accepted(1250)).await?;

    // Same key, same schema type, same JSON value: an identical retry.
    let retry = store.add_event(accepted(1250)).await.unwrap_err();
    assert_eq!(retry.kind(), StoreErrorKind::EventAlreadyExists);
    assert_eq!(retry.existing_seq(), Some(first));

    // Same key, different payload: a conflict. Nothing is stored.
    let conflict = store.add_event(accepted(1300)).await.unwrap_err();
    assert!(conflict.is_idempotency_conflict());
    assert_eq!(conflict.existing_seq(), Some(first));
    assert_eq!(
        conflict.conflict_reason(),
        Some(IdempotencyConflictReason::PayloadDiffers)
    );
    Ok(())
}
```

## A batch with a sequence reference

```rust
use gotoes::{EventBatch, EventSeqRef, Payload};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct QuoteSent {
    price_pence: u64,
    /// Written as a batch position; stored as the sequence of that event.
    request: EventSeqRef,
}

impl Payload for QuoteSent {
    const SCHEMA_TYPE: &'static str = "quote_sent_v1";
}

#[tokio::test]
async fn batch_with_reference() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open_in_memory()?;

    let mut batch = EventBatch::new();
    batch.push(
        EventParams::new("quote", "quote-2", QuoteRequested { weight_kg: 3 })
            .with_namespace("carrier_a"),
    );
    batch.push(
        EventParams::new(
            "quote",
            "quote-2",
            QuoteSent {
                price_pence: 899,
                request: EventSeqRef::new(0),
            },
        )
        .with_namespace("carrier_a"),
    );
    let seqs = store.add_event_batch(batch).await?; // all or nothing
    assert_eq!(seqs.len(), 2);

    let sent = store.event_by_seq(seqs[1]).await?;
    let sent: QuoteSent = serde_json::from_str(sent.data.get())?;
    assert_eq!(sent.request.seq(), Some(seqs[0]));
    Ok(())
}
```

## A live stream, from storage to online to closed

```rust
use std::time::Duration;

use gotoes::QueryStart;

#[tokio::test]
async fn live_stream() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open_in_memory()?;
    store.start()?; // live queries need a started store, inside a Tokio runtime

    store
        .add_event(
            EventParams::new("quote", "quote-4", QuoteRequested { weight_kg: 2 })
                .with_namespace("carrier_a"),
        )
        .await?;

    let carrier_a = Filter::default().with_namespace("carrier_a");
    let live = QueryOptions::default().with_delivery(Delivery::Live); // from the beginning, then live
    let mut stream = store.query_events(vec![carrier_a], live).await;
    assert_eq!(stream.start_after().await?, None); // starts before sequence 1

    // A live stream does not end by itself: bound every wait.
    let stored = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await?
        .expect("open")?;
    assert!(!stored.state.online); // read from storage

    store
        .add_event(
            EventParams::new("quote", "quote-4", QuoteAccepted { price_pence: 450 })
                .with_namespace("carrier_a"),
        )
        .await?;
    let appended = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await?
        .expect("open")?;
    assert!(appended.state.online); // appended after the stream opened
    assert_eq!(
        appended.state.position.seq,
        Some(appended.event.metadata.seq)
    );

    store.close(); // ends live streams: their next item is Error::StreamClosed
    let closed = stream.next().await.expect("an item");
    assert!(closed.unwrap_err().is_stream_closed());
    Ok(())
}
```

## Erasing one aggregate

```rust
use gotoes::{EraseScope, EraserStore};

#[tokio::test]
async fn erase_one_quote() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open_in_memory()?;
    let request = EventParams::new("quote", "quote-8", QuoteRequested { weight_kg: 9 })
        .with_namespace("carrier_a")
        .with_id("req-8");
    let seq = store.add_event(request).await?;

    // Every value is exact: the owner is "default" when none was given.
    let scope = EraseScope::new("default", "carrier_a", "quote", "quote-8")?;
    assert_eq!(store.erase_aggregate_events(&scope).await?, 1);
    assert_eq!(
        store.event_by_seq(seq).await.unwrap_err().kind(),
        StoreErrorKind::EventNotFound
    );

    // The idempotency key went with it: the same ID can be appended again,
    // and takes a new sequence (sequences are never reused).
    let again = EventParams::new("quote", "quote-8", QuoteRequested { weight_kg: 9 })
        .with_namespace("carrier_a")
        .with_id("req-8");
    assert!(store.add_event(again).await? > seq);
    Ok(())
}
```

## Decoding several payload types with `Registry`

```rust
use gotoes::{Decoded, Registry};

#[derive(Debug)]
enum QuoteEvent {
    Requested(QuoteRequested),
    Accepted(QuoteAccepted),
}

impl From<QuoteRequested> for QuoteEvent {
    fn from(event: QuoteRequested) -> Self {
        Self::Requested(event)
    }
}

impl From<QuoteAccepted> for QuoteEvent {
    fn from(event: QuoteAccepted) -> Self {
        Self::Accepted(event)
    }
}

#[tokio::test]
async fn decode_with_registry() -> Result<(), Box<dyn std::error::Error>> {
    let mut registry = Registry::<QuoteEvent>::new();
    registry.register::<QuoteRequested>()?;
    registry.register::<QuoteAccepted>()?;

    let store = MemoryStore::new();
    store
        .add_event(
            EventParams::new("quote", "quote-3", QuoteRequested { weight_kg: 5 })
                .with_namespace("carrier_a"),
        )
        .await?;
    store
        .add_event(
            EventParams::new("quote", "quote-3", QuoteAccepted { price_pence: 700 })
                .with_namespace("carrier_a"),
        )
        .await?;

    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let (mut total_weight, mut price) = (0, None);
    while let Some(item) = stream.next().await {
        match registry.decode(item?.event)? {
            Decoded::Known(event) => match event.data {
                QuoteEvent::Requested(requested) => total_weight += requested.weight_kg,
                QuoteEvent::Accepted(accepted) => price = Some(accepted.price_pence),
            },
            Decoded::Unknown(event) => {
                // A schema type this build does not know: skip or log it.
                let _ = event.metadata.schema_type;
            }
        }
    }
    assert_eq!((total_weight, price), (5, Some(700)));
    Ok(())
}
```

A registered type whose JSON does not decode is an error (`DecodeError`, naming
the sequence and schema type); an unregistered schema type is
`Decoded::Unknown`, not an error.

## Filters, `LatestN`, `AfterSeq`, `to_seq` and `limit`

```rust
use std::num::NonZeroU32;

use gotoes::{Delivery, Owners, Seq, Start};

#[tokio::test]
async fn query_options() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    for weight_kg in 1..=5 {
        store
            .add_event(
                EventParams::new(
                    "quote",
                    format!("quote-{weight_kg}"),
                    QuoteRequested { weight_kg },
                )
                .with_namespace("carrier_a")
                .with_owner("tenant:demo"),
            )
            .await?;
    }

    // Filters: every set field must match; a list of filters is OR.
    let requests = Filter::default()
        .with_owners(Owners::Only(vec!["tenant:demo".to_owned()]))
        .with_namespace("carrier_a")
        .with_aggregate_type("quote")
        .with_schema_types(["quote_requested_v1"]);

    // The two most recent, oldest first.
    let latest_two =
        QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(2).unwrap()));
    let mut stream = store.query_events(vec![requests.clone()], latest_two).await;
    let mut seen = Vec::new();
    while let Some(item) = stream.next().await {
        seen.push(item?.event.metadata.seq.get());
    }
    assert_eq!(seen, [4, 5]);

    // After sequence 1, up to and including 4, at most 2 events.
    let page = QueryOptions::default()
        .with_start(Start::AfterSeq(Seq::try_from(1)?))
        .with_to_seq(Seq::try_from(4)?)
        .with_limit(NonZeroU32::new(2).unwrap())
        .with_delivery(Delivery::default()); // historical: the default
    let mut stream = store.query_events(vec![requests], page).await;
    let mut seen = Vec::new();
    while let Some(item) = stream.next().await {
        seen.push(item?.event.metadata.seq.get());
    }
    assert_eq!(seen, [2, 3]);
    Ok(())
}
```

## `LatestOfSchemaType`

```rust
#[tokio::test]
async fn latest_of_schema_type() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    let on_quote = |id: &str| {
        Filter::default()
            .with_namespace("carrier_a")
            .with_aggregate_ids([id])
    };
    let request = |weight_kg| {
        EventParams::new("quote", "quote-9", QuoteRequested { weight_kg })
            .with_namespace("carrier_a")
    };
    store.add_event(request(1)).await?; // seq 1
    store
        .add_event(
            EventParams::new("quote", "quote-9", QuoteAccepted { price_pence: 500 })
                .with_namespace("carrier_a"),
        )
        .await?; // seq 2: the boundary
    store.add_event(request(2)).await?; // seq 3

    // Everything from the latest acceptance on.
    let options = QueryOptions::default()
        .with_start(Start::LatestOfSchemaType("quote_accepted_v1".to_owned()));
    let mut stream = store
        .query_events(vec![on_quote("quote-9")], options.clone())
        .await;
    let mut seen = Vec::new();
    while let Some(item) = stream.next().await {
        seen.push(item?.event.metadata.seq.get());
    }
    assert_eq!(seen, [2, 3]);

    // A filter that does not accept the boundary event's schema type still
    // starts at the boundary, but the boundary event is not delivered.
    let requests_only = on_quote("quote-9").with_schema_types(["quote_requested_v1"]);
    let mut stream = store.query_events(vec![requests_only], options).await;
    let mut seen = Vec::new();
    while let Some(item) = stream.next().await {
        seen.push(item?.event.metadata.seq.get());
    }
    assert_eq!(seen, [3]);
    Ok(())
}
```

## The window of a `LatestN` stream

```rust
use gotoes::StartWindow;

#[tokio::test]
async fn latest_n_window() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    for weight_kg in 1..=3 {
        store
            .add_event(
                EventParams::new("quote", "quote-6", QuoteRequested { weight_kg })
                    .with_namespace("carrier_a"),
            )
            .await?;
    }
    let options = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(2).unwrap()));
    let mut stream = store.query_events(Vec::new(), options).await;
    let window = stream
        .window()
        .await?
        .expect("a LatestN query has a window");
    assert_eq!(window.count(), 2);
    assert_eq!(window.first().map(|end| end.seq.get()), Some(2));
    assert_eq!(stream.start_after().await?, Some(Seq::try_from(1)?));
    assert!(matches!(window, StartWindow::Events { .. }));
    Ok(())
}
```

## `wait_for_sequence` and `event_by_seq`

```rust
#[tokio::test]
async fn wait_and_read() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    let seq = store
        .add_event(
            EventParams::new("quote", "quote-7", QuoteRequested { weight_kg: 4 })
                .with_namespace("carrier_a"),
        )
        .await?;
    store.wait_for_sequence(seq).await?; // memory and SQLite: returns at once
    let event = store.event_by_seq(seq).await?;
    assert_eq!(event.metadata.aggregate_id, "quote-7");
    assert_eq!(event.metadata.owner, "default"); // no owner given

    let missing = store.event_by_seq(Seq::try_from(99)?).await.unwrap_err();
    assert_eq!(missing.kind(), StoreErrorKind::EventNotFound);
    let unassigned = store
        .wait_for_sequence(Seq::try_from(99)?)
        .await
        .unwrap_err();
    assert_eq!(unassigned.kind(), StoreErrorKind::Other); // SequenceNotAvailable
    Ok(())
}
```

## Expiry on a manual clock

```rust
use gotoes::{ErasureConfig, expired_erasure};
use gotoes_testkit::ManualClock;

#[tokio::test]
async fn quote_expires() -> Result<(), Box<dyn std::error::Error>> {
    let clock = ManualClock::default(); // 2026-12-03 09:30 UTC, moves only when told
    let store = MemoryStore::with_clock(clock.clone());
    let expires_at = ManualClock::DEFAULT_START + Duration::from_secs(15 * 60);
    let seq = store
        .add_event(
            EventParams::new("quote", "quote-10", QuoteRequested { weight_kg: 1 })
                .with_namespace("carrier_a")
                .with_erasure(ErasureConfig::at(expires_at)),
        )
        .await?;
    assert!(store.event_by_seq(seq).await.is_ok());

    clock.advance(Duration::from_secs(15 * 60)); // now == expires_at
    // Expired: no read returns it, though it may still be stored.
    assert_eq!(
        store.event_by_seq(seq).await.unwrap_err().kind(),
        StoreErrorKind::EventNotFound
    );

    // The erasure run started by `start()` deletes it once its expiry is
    // before `now - MARGIN` (five minutes).
    let now = expires_at + expired_erasure::MARGIN;
    assert_eq!(expired_erasure::erasable_before(now), expires_at);
    Ok(())
}
```

On a started store with a `ManualClock`, advancing the clock past
`expiry + MARGIN` and past the next whole minute lets the erasure task delete
the event (and its idempotency key) once the task is polled.

## SQLite files, clocks and seeds

```rust
use gotoes_sqlite::{OpenError, OpenOptions};

#[tokio::test]
async fn sqlite_file_and_seed() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!("quotes-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("quotes.sqlite");
    let _ = std::fs::remove_file(&path);

    {
        let store = SqliteStore::open(&path)?; // created when missing
        store
            .add_event(
                EventParams::new("quote", "quote-11", QuoteRequested { weight_kg: 1 })
                    .with_namespace("carrier_a"),
            )
            .await?;
    }
    let reopened = SqliteStore::open(&path)?;
    assert!(reopened.event_by_seq(Seq::try_from(1)?).await.is_ok());

    // A fork of a document taken at sequence 120: its first event is 121.
    let fork = OpenOptions::new()
        .clock(gotoes::SystemClock)
        .seeded_after(Seq::try_from(120)?)
        .open_in_memory()?;
    let seq = fork
        .add_event(
            EventParams::new("quote", "quote-11", QuoteRequested { weight_kg: 1 })
                .with_namespace("carrier_a"),
        )
        .await?;
    assert_eq!(seq.get(), 121);

    // A seed is checked, not applied, on an existing database.
    let refused = OpenOptions::new()
        .seeded_after(Seq::try_from(5)?)
        .open(&path)
        .unwrap_err();
    assert!(matches!(refused, OpenError::SeedMismatch { .. }));
    drop(reopened);
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}
```

## A service generic over the store, tested on both stores

```rust
use gotoes::{EraserStore, Filter, QueryOptions};

/// Application code holds any store that offers what it needs.
pub struct Quotes<S> {
    store: S,
}

impl<S: EraserStore> Quotes<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn quote_filter(quote_id: &str) -> Filter {
        Filter::default()
            .with_namespace("carrier_a")
            .with_aggregate_type("quote")
            .with_aggregate_ids([quote_id])
    }

    pub async fn history(&self, quote_id: &str) -> Result<Vec<gotoes::Event>, S::Error> {
        use futures_util::StreamExt;
        let stream = self
            .store
            .query_events(vec![Self::quote_filter(quote_id)], QueryOptions::default())
            .await;
        // `S::EventStream` is not `Unpin`: pin it before calling `next`.
        let mut stream = std::pin::pin!(stream);
        let mut events = Vec::new();
        while let Some(item) = stream.next().await {
            events.push(item?.event);
        }
        Ok(events)
    }
}
```

```rust
#[tokio::test]
async fn created_time_comes_from_the_clock() -> Result<(), Box<dyn std::error::Error>> {
    let clock = ManualClock::default();
    let memory = MemoryStore::with_clock(clock.clone());
    let sqlite = OpenOptions::new().clock(clock.clone()).open_in_memory()?;

    let quotes = Quotes::new(memory);
    accept_quote(quotes.store(), "quote-12", "req-12", 1000).await?;
    let created = quotes.history("quote-12").await?[0].metadata.created;
    assert_eq!(created, ManualClock::DEFAULT_START);

    clock.advance(Duration::from_secs(60));
    let seq = accept_quote(&sqlite, "quote-12", "req-12", 1000).await?;
    let event = sqlite.event_by_seq(seq).await?;
    assert_eq!(
        event.metadata.created,
        ManualClock::DEFAULT_START + Duration::from_secs(60)
    );
    Ok(())
}
```

## Appending an event built from a consistent snapshot

`append_event_from_snapshot` reads every event matching the filters, passes the
stream to your builder, and appends the event it returns. The builder may be
called more than once (PostgreSQL retries it), must read the stream before its
future completes, and must not call the store. Other appends are not held off,
so record what the built event covers.

```rust
use gotoes::{ConsistentSnapshotStore, SnapshotError};

#[derive(Serialize)]
struct QuotesSummarised {
    requests: u32,
    /// The highest sequence the summary covers: events appended while it
    /// was built can take lower sequences than the summary's own.
    covers_to: Option<Seq>,
}

impl Payload for QuotesSummarised {
    const SCHEMA_TYPE: &'static str = "quotes_summarised_v1";
}

async fn summarise<S: ConsistentSnapshotStore>(
    store: &S,
) -> Result<Seq, SnapshotError<S::Error, S::Error>> {
    let requests = Filter::default()
        .with_namespace("carrier_a")
        .with_schema_types(["quote_requested_v1"]);
    store
        .append_event_from_snapshot(vec![requests], |snapshot| async move {
            let mut snapshot = std::pin::pin!(snapshot);
            let (mut count, mut covers_to) = (0, None);
            while let Some(item) = snapshot.next().await {
                count += 1;
                covers_to = Some(item?.event.metadata.seq);
            }
            let summary = QuotesSummarised {
                requests: count,
                covers_to,
            };
            Ok(EventParams::new("summary", "carrier_a", summary).with_namespace("carrier_a"))
        })
        .await
}

#[tokio::test]
async fn snapshot_append() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    for weight_kg in 1..=3 {
        store
            .add_event(
                EventParams::new("quote", "quote-13", QuoteRequested { weight_kg })
                    .with_namespace("carrier_a"),
            )
            .await?;
    }
    let seq = summarise(&store).await?;
    let summary = store.event_by_seq(seq).await?;
    assert_eq!(summary.data.get(), r#"{"requests":3,"covers_to":3}"#);
    Ok(())
}
```

## Health

```rust
use gotoes::{HealthReporter, HealthState};

#[test]
fn health() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open_in_memory()?;
    let health = store.health();
    assert_eq!(health.state, HealthState::Ok);
    Ok(())
}
```

`Health` has `state` (`Ok`, `Degraded`, `Failed`), `reasons` (one per condition
that holds) and `since`. Asking runs no query.

`SqliteStore` reports failed runs of its erasure of expired events here, as
the PostgreSQL store does: `Degraded` with the reason
`HealthCondition::ErasureOverdue` from a failed run at which this run and the
failed run before it both found the oldest event due for erasure due for over
an hour (or, when the age could not be measured, the runs have failed for over
an hour). It clears at the next run that succeeds and at `close()`. The
reason's `since` is the first failed run, and its `detail` names the ages.
`MemoryStore` and `DurableObjectStore` are always `Ok`; a Durable Object's
failed erasure is the `Err` of `run_alarm`, which your `alarm()` handler
should log.
