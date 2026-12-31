---
name: gotoes
description: Load when building an application on the GoToES Rust event store (crates gotoes, gotoes-memorystore, gotoes-sqlite): defining payloads, appending events or batches, querying or streaming them live, resuming streams from a saved sequence, erasing aggregates or expiring events, testing against an in-memory store, and later running the store inside a Cloudflare Durable Object.
---

# Using the GoToES Rust event store

This skill is for writing application code that uses GoToES as a library. It is
not about changing the port itself (for that, read `CLAUDE.md`, `PLAN.md` and
`FACTORY.md` in the repository).

Every code block below was compiled and run as a test against the crates at
commit `1ead00c`. `reference.md` beside this file has the tables (start
positions, error variants, error kinds) and more examples that were checked
in the same way. Each block shows only the `use` lines it adds; the later
blocks also use `std::time::Duration`,
`gotoes::{Delivery, QueryStart, Seq, Start}`, `gotoes_memorystore::MemoryStore`
and the payload types defined below.

## What GoToES is

GoToES is an append-only event store. Each event has a key: **owner**,
**namespace**, **aggregate type**, **aggregate ID** and **event ID**, plus a
**schema type** that names its payload's shape (for example
`quote_requested_v1`). The store gives every event a **sequence** (`Seq`), from
1 upwards, in order, with no gaps and never reused. You read events with
**filters** (by owner, namespace, aggregate type, aggregate IDs, schema types)
and **query options** (where to start, where to stop, how many). A query is
either **historical** (what is stored now; the stream ends) or **live** (what
is stored, then each new event as it is appended; the stream does not end by
itself). Events can be erased per aggregate, or expire at a time you set.

## Getting it

The crates are not published to crates.io. Depend on them by git. Pin `rev`
to a full commit hash for reproducible builds (a `branch = "main"`
dependency moves every time `cargo update` runs):

```toml
[dependencies]
gotoes = { git = "https://github.com/tomyan/gotoes-rust", rev = "1ead00c6fef4c8e432339ce2b5a8c8697e3b73eb" }
gotoes-sqlite = { git = "https://github.com/tomyan/gotoes-rust", rev = "1ead00c6fef4c8e432339ce2b5a8c8697e3b73eb" }
gotoes-memorystore = { git = "https://github.com/tomyan/gotoes-rust", rev = "1ead00c6fef4c8e432339ce2b5a8c8697e3b73eb" }
futures-util = { version = "0.3", default-features = false }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
time = { version = "0.3", features = ["macros"] }
tokio = { version = "1.54", features = ["macros", "rt-multi-thread", "time"] }

[dev-dependencies]
gotoes-testkit = { git = "https://github.com/tomyan/gotoes-rust", rev = "1ead00c6fef4c8e432339ce2b5a8c8697e3b73eb" }
```

- To follow the branch instead, write `branch = "main"` in place of `rev = ..`
  (the same for every GoToES crate, so they stay at one commit).
- The repository may be private: the build then needs GitHub access (for
  example `CARGO_NET_GIT_FETCH_WITH_CLI=true` and git credentials).
- The crates pin **tokio to exactly `=1.54.1`**; a requirement that needs a
  later tokio will not resolve.
- Build with **Rust 1.97** or later (the repository's `rust-toolchain.toml`).
- Crate names: `gotoes` (types and traits), `gotoes-memorystore`
  (`MemoryStore`), `gotoes-sqlite` (`SqliteStore`), `gotoes-postgres`
  (`PostgresStore`), `gotoes-projection` (folds and rollups over a stream; see
  its crate docs), `gotoes-testkit` (test support, dev-dependency only).

## Choosing a store

| Store | Use it for | Make it |
|---|---|---|
| `gotoes_memorystore::MemoryStore` | tests, prototypes; no C dependency | `MemoryStore::new()`, `MemoryStore::with_clock(clock)` |
| `gotoes_sqlite::SqliteStore` | one process, one file; also in-memory | `SqliteStore::open(path)`, `SqliteStore::open_in_memory()`, `OpenOptions::new().clock(c).seeded_after(seq).open(path)` |
| `gotoes_postgres::PostgresStore` | several processes on one database | see that crate's docs (builder, schema migration, read replicas) |

Write application code against the **traits** in `gotoes`, not a store type:

- `EventStore`: `add_event`, `add_event_batch`, `query_events`, `event_by_seq`,
  `wait_for_sequence`.
- `ConsistentSnapshotStore: EventStore`: `append_event_from_snapshot` (build an
  event from a consistent read, then append it).
- `EraserStore: EventStore`: `erase_aggregate_events`.
- `HealthReporter`: `health()`.

All three stores implement all four. The traits are **not dyn-compatible**
(their methods return `impl Future`), so take a store as a generic parameter
(`S: EventStore`), never `Box<dyn EventStore>`. A clone of `MemoryStore` or
`SqliteStore` is another handle to the same events: clone it into tasks.

**Lifecycle.** Appends, historical reads, `event_by_seq` and erasure work on a
store that was never started. **Live queries need `store.start()`**, which
must be called inside a Tokio runtime with its timer enabled (it spawns the
erasure of expired events); outside one it returns `StartError::NoRuntime`.
`store.close()` ends every live stream (their next item is
`Error::StreamClosed`), stops the erasure loop, and refuses later live queries
with `Error::StoreClosed`; appends and historical reads still work after it.
A closed store cannot be started again.

## Payloads

A payload is any `serde::Serialize` type with a schema type. Version the name
(`_v1`) and add a new type for an incompatible change.

```rust
use gotoes::Payload;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuoteRequested {
    pub weight_kg: u32,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuoteAccepted {
    pub price_pence: u64,
}

impl Payload for QuoteAccepted {
    const SCHEMA_TYPE: &'static str = "quote_accepted_v1";
}
```

The store keeps the payload as the JSON serde wrote and decodes nothing.
`event.data` is a `Box<serde_json::value::RawValue>`: decode it with
`serde_json::from_str(event.data.get())`, or, for a stream of several types,
with `gotoes::Registry` (example in `reference.md`).

## Quick start

```rust
use futures_util::StreamExt;
use gotoes::{EventParams, EventStore, Filter, QueryOptions};
use gotoes_sqlite::SqliteStore;

#[tokio::test]
async fn quick_start() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open_in_memory()?;

    let seq = store
        .add_event(
            EventParams::new("quote", "quote-1", QuoteRequested { weight_kg: 12 })
                .with_namespace("carrier_a"),
        )
        .await?;

    let filter = Filter::default()
        .with_namespace("carrier_a")
        .with_aggregate_type("quote")
        .with_aggregate_ids(["quote-1"]);
    // Historical by default: the stream ends after the last stored match.
    let mut stream = store
        .query_events(vec![filter], QueryOptions::default())
        .await;
    while let Some(item) = stream.next().await {
        let item = item?; // an error item does not end the stream
        assert_eq!(item.event.metadata.seq, seq);
        assert_eq!(item.event.metadata.schema_type, "quote_requested_v1");
        let payload: QuoteRequested = serde_json::from_str(item.event.data.get())?;
        assert_eq!(payload, QuoteRequested { weight_kg: 12 });
    }
    Ok(())
}
```

## Appending

`EventParams::new(aggregate_type, aggregate_id, payload)` with optional
`.with_owner(..)`, `.with_namespace(..)`, `.with_id(..)` (the idempotency
key), `.with_erasure(ErasureConfig::at(time))` and `.with_origin(Origin::new(actor).with_agent(agent))`.
Defaults: owner `"default"`, namespace `"default"`, ID a new ULID. The store
sets `created` from its clock; you cannot set it.

**Idempotency.** The event key is (owner, namespace, aggregate type, aggregate
ID, event ID). Appending a key that is already stored returns an error:

- same schema type and the same JSON value (key order and spacing do not
  matter): **`EventAlreadyExists`**, an identical retry. `error.existing_seq()`
  is the stored event's sequence. Treat it as success.
- otherwise: **`IdempotencyConflict`**, with `error.conflict_reason()` =
  `SchemaTypeDiffers` or `PayloadDiffers`. Nothing is stored. This is a bug in
  the caller (one ID used for two different events).

Without `.with_id(..)` every append gets a new ULID, so retries are not
detected. Give an ID whenever a request can be retried. Generic code tests
errors through the `gotoes::StoreError` trait, which every store error
implements:

```rust
use gotoes::{EventParams, EventStore, Origin, Seq, StoreError};

/// Records that carrier_a accepted a quote. `request_id` is the caller's
/// idempotency key: the same request sent twice stores one event.
pub async fn accept_quote<S: EventStore>(
    store: &S,
    quote_id: &str,
    request_id: &str,
    price_pence: u64,
) -> Result<Seq, S::Error> {
    let params = EventParams::new("quote", quote_id, QuoteAccepted { price_pence })
        .with_namespace("carrier_a")
        .with_owner("tenant:demo")
        .with_id(request_id)
        .with_origin(Origin::new("user:alice").with_agent("quotes-web"));
    match store.add_event(params).await {
        Ok(seq) => Ok(seq),
        // An identical retry: the event is already stored, at this sequence.
        Err(error) if error.is_event_already_exists() => match error.existing_seq() {
            Some(seq) => Ok(seq),
            None => Err(error),
        },
        // The same key with a different payload or schema type is
        // `error.is_idempotency_conflict()`: a caller bug, passed on.
        Err(error) => Err(error),
    }
}
```

`existing_seq()` is `None` when the repeat is of an earlier event in the
**same batch** (it has no sequence yet).

**Batches** are atomic: all events are stored, in order, or none.
`add_event_batch` returns their sequences in batch order. A payload field of
type `EventSeqRef` refers to an earlier event of the same batch by position;
the store writes that event's sequence in its place (example in
`reference.md`, "A batch with a sequence reference").

A reference to the event's own position or a later one is refused (kind
`InvalidSeqRef`, `error.batch_position()` names the event). A batch can hold
payloads of different types; it also collects from an iterator of
`EventParams` of one type.

**Append errors** (table in `reference.md`): `EventAlreadyExists` (success),
`IdempotencyConflict` (caller bug), `Prepare` (invalid event: empty aggregate
type or ID, the reserved namespace `system` with aggregate type `system` or
`watermark`, a payload serde cannot encode, a bad reference),
`SequencesExhausted`, and SQLite's `Storage { detail }` (nothing stored).
Match on `error.kind()` in generic code.

## Querying

`store.query_events(filters, options).await` returns a stream of
`Result<StreamEvent, S::Error>`. Read it with `futures_util::StreamExt::next`.
The concrete stores' streams are `Unpin`; **`S::EventStream` in generic code is
not**, so pin it first with `std::pin::pin!(stream)` (shown in the snapshot
example in `reference.md`).

**Filters.** Every field set on one `Filter` must match; a `Vec<Filter>` matches
an event that **any** filter matches; an empty `Vec` matches every event.
Build with `Filter::default()` and `with_owners(Owners::Only(vec![..]))`,
`with_namespace`, `with_aggregate_type`, `with_aggregate_ids([..])`,
`with_schema_types([..])`.

**Options.** `QueryOptions::default()` is a historical read from the
beginning with no bound. Change it with:

- `.with_start(Start::..)`: where it starts. In short (details in `reference.md`):
  `Beginning` (default); `AfterSeq(seq)` (exclusive); `Time(t)` (created at or
  after `t`); `Interval(d)` (the last `d` before the query); `Now` (after the
  current end: a historical read returns nothing, a live one only new events);
  `LatestN(n)` (the last `n` matching events, oldest first);
  `LatestOfSchemaType(s)` (from the newest event of schema type `s` that any
  filter accepts with its schema types ignored: one boundary for the whole
  filter list; the boundary event itself is delivered only if the filters
  accept it; with no such event, from the beginning).
- `.with_to_seq(seq)`: stop after this sequence (inclusive), live or historical.
- `.with_limit(NonZeroU32)`: at most this many events, then the stream ends
  (live too). With `LatestN`, the oldest `limit` of the latest `n`.
- `.with_delivery(Delivery::Live)`: live. `Delivery::Historical(HistoricalRead)`
  (the default) also carries `from_primary` and `at_least`, which only matter
  on PostgreSQL with replicas.

Each item is a `StreamEvent { event, state }`. `event.metadata` has `seq`,
`id`, `owner`, `created`, `schema_type`, `aggregate_type`, `aggregate_id`,
`namespace`, `erasure`, `origin`. `state.online` is `false` for an event read
from storage and `true` for one appended after the live stream opened;
`state.position.seq` is the sequence to resume after.

**Where a stream starts** (`gotoes::QueryStart`, on every stream):
`start_after().await` is the sequence it starts after (`None` = before 1);
`window().await` is a `LatestN` query's `StartWindow` (count, first, last);
`start_time().await` is the instant a `Time` or `Interval` start resolved to.

**Live streams** need a started store. A live query on an unstarted store
returns a stream whose first item is `Error::StoreNotStarted`. Dropping the
stream releases it. Example in `reference.md`, "A live stream, from storage to
online to closed".

## Resuming

Save the sequence of the last event you have handled, with your own state.
Reopen with `Start::AfterSeq(saved)` and the **same filters** to get exactly
the events you have not seen, then live ones. This is how a process restart,
a dropped connection, or a Durable Object woken from hibernation picks up
where it was.

```rust
/// Reopens a live stream after the last sequence the caller handled.
/// `last_seen` is `None` when it has handled nothing yet.
async fn reopen<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    last_seen: Option<Seq>,
) -> S::EventStream {
    let start = match last_seen {
        Some(seq) => Start::AfterSeq(seq),
        None => Start::Beginning,
    };
    let options = QueryOptions::default()
        .with_start(start)
        .with_delivery(Delivery::Live);
    store.query_events(filters, options).await
}

#[tokio::test]
async fn resume_after_last_seen() -> Result<(), Box<dyn std::error::Error>> {
    let store = MemoryStore::new();
    store.start()?;
    let carrier_a = || vec![Filter::default().with_namespace("carrier_a")];
    let request = |weight_kg| {
        EventParams::new("quote", "quote-5", QuoteRequested { weight_kg })
            .with_namespace("carrier_a")
    };

    store.add_event(request(1)).await?;
    let mut stream = reopen(&store, carrier_a(), None).await;
    let first = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await?
        .expect("open")?;
    let last_seen = first.event.metadata.seq; // persist this with your own state
    drop(stream); // e.g. the process stops, or a Durable Object hibernates

    store.add_event(request(2)).await?; // appended while nobody was listening

    let mut stream = reopen(&store, carrier_a(), Some(last_seen)).await;
    assert_eq!(stream.start_after().await?, Some(last_seen));
    let next = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await?
        .expect("open")?;
    assert_eq!(next.event.metadata.seq.get(), last_seen.get() + 1);
    store.close();
    Ok(())
}
```

Also on `EventStore`: `event_by_seq(seq)` reads one visible event
(`EventNotFound` if it was never stored, was erased or has expired), and
`wait_for_sequence(seq)` waits until `seq` is visible to queries. On the memory
and SQLite stores an append is visible when it returns, so `wait_for_sequence`
returns at once (or `SequenceNotAvailable` for a sequence not yet assigned);
on PostgreSQL it really waits, with a deadline (`WaitTimeout`). Call it after
an append when the next read may go to another store handle or a replica.

## Erasure

**Per aggregate:** `store.erase_aggregate_events(&EraseScope::new(owner,
namespace, aggregate_type, aggregate_id)?)` deletes every event of that one
aggregate and returns how many. Every value must be non-empty and exact (no
wildcards); use `"default"` for an owner or namespace you did not set. The
events' idempotency keys go too, so the same IDs can be appended again; they
take new sequences. Erasure does not recall events already delivered to live
streams, and sends nothing for the erasure itself. Example in
`reference.md`, "Erasing one aggregate".

**Expiry:** append with `.with_erasure(ErasureConfig::at(expires_at))`. From
`expires_at` on, no read returns the event (`metadata.is_expired(now)`). It is
deleted later by the erasure run that `start()` schedules: every
`gotoes::expired_erasure::INTERVAL` (one minute) on the store's clock, it
deletes events whose expiry is before `expired_erasure::erasable_before(now)`,
that is more than `expired_erasure::MARGIN` (five minutes) ago
(`metadata.is_erasable(now)`), with their idempotency keys. A store that is
never started hides expired events but never deletes them. Example in
`reference.md`.

## Cloudflare Durable Objects (coming)

The Durable Object adapter is **not built yet**. The design is fixed by
founder decisions 95 to 111 in `PLAN.md` section 13. What it will be:

- A store opened from the Durable Object's own SQL storage (Cloudflare's
  `SqlStorage`), implementing the same traits as `gotoes-sqlite` and running the
  same SQL statements. Your Durable Object code calls the traits directly and
  exposes its own API; `gotoes-server` does not run inside it (decision 101).
- Live streams that the object drops on hibernation and reopens cheaply from a
  stored sequence: keep each client's last sequence (for example in its
  WebSocket attachment) and reopen with `Start::AfterSeq`, as in "Resuming".
  The WebSocket transport is the application's (decisions 98, 101).
- Erasure of expired events as an **alarm entry point** that the application
  calls from its `alarm()` handler; the alarm is set to the earliest expiry
  plus the margin, so an object with nothing due is not woken (decision 99).
- Events whose encoded size exceeds Cloudflare's 8 MB row limit refused with
  their own error naming the batch position, the size and the limit; nothing
  of the batch is stored (decision 100). Only the Durable Object store has
  this limit.
- Sequences capped at 2^53 − 1 (the largest integer a JavaScript number holds
  exactly).
- A fork of a document is a new object seeded with `seeded_after(S)`, so its
  first event is S + 1 (decision 97, already in `gotoes_sqlite::OpenOptions`).
  Erasure in the source does not reach forks (decision 102).
- `Clock::instant` will return `web_time::Instant` (decision 95). This matters
  only if you implement `gotoes::Clock` yourself.

Until it exists, build and test the application against `SqliteStore` or
`MemoryStore` behind the traits (`S: EventStore + EraserStore`). Moving to the
adapter is then a change of constructor. Do not depend on SQLite-only items
(`SqliteStore::open(path)`, `gotoes_sqlite::Error::Storage`) outside the code
that makes the store.

## Testing an application

- Use `MemoryStore::new()` or `SqliteStore::open_in_memory()` per test; both
  are empty and independent. Run the same test on both when the application
  will ship on SQLite.
- `#[tokio::test]` gives a runtime with the timer enabled, which `start()`
  needs.
- For time: `gotoes_testkit::ManualClock` (dev-dependency) is a `Clock` that
  stands still at 2026-12-03 09:30 UTC (`ManualClock::DEFAULT_START`) until
  `clock.advance(d)` or `clock.advance_to(t)`. Give it to
  `MemoryStore::with_clock(clock.clone())` or
  `OpenOptions::new().clock(clock.clone()).open_in_memory()`. Event `created`
  times, expiry and the erasure loop all follow it. The test kit is test
  support: it panics on failure, and it is not for production code.
- Bound every wait on a live stream with `tokio::time::timeout`.

## Pitfalls

- **Generic streams need pinning**: `S::EventStream` is not `Unpin`; call
  `std::pin::pin!(stream)` before `next()`.
- **An error item does not end a stream.** A refused query (not started,
  closed, unsupported option) yields its refusal on every poll, so a loop that
  logs errors and continues spins for ever. Stop on errors you do not expect.
- **Live streams never end by themselves** (unless `limit` or `to_seq` is
  reached, or the store is closed). Use `timeout`, `select!` or drop the stream.
- **Live needs `start()` inside a Tokio runtime**; historical reads do not.
- **Defaults are real values**: no owner means owner `"default"`, no namespace
  means namespace `"default"`. A filter's `with_namespace("")` means *every*
  namespace, but `Owners::Only(vec![])` matches *no* owner.
- **No ID, no idempotency**: without `.with_id(..)` a retried append stores a
  second event.
- **Types are `#[non_exhaustive]`**: `EventParams`, `Filter`, `QueryOptions`,
  `Start`, the error enums. Build with `new`/`default` and the `with_*`
  methods; keep a `_` arm when matching.
- **Sequences are `Seq`, not integers**: `Seq::try_from(i64)?` refuses 0 and
  negatives; `seq.get()` gives the `i64`. "None" is `Option<Seq>`.
- **Payload JSON is your schema.** Renaming a field changes stored events'
  meaning; old events keep the old JSON. Add a new schema type instead.
- **One SQLite file, one store.** Share one `SqliteStore` by cloning it. A
  second connection to the same file (another process, or a second `open`) is
  not supported: at this commit a statement that meets the other connection's
  lock fails at once with `Storage`, and live streams see only appends made
  through their own store. Statements run on the thread that polls the
  future, so a file store's disk work blocks that thread.
- **Erasure and expiry are not hidden from live consumers**: events already
  delivered stay delivered. Keep personal data in aggregates you can erase,
  and out of snapshot and rollup events (which erasure of the source does not
  touch).
- **`seeded_after` on an existing database is checked, not applied**
  (`OpenError::SeedMismatch`).
