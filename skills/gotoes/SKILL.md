---
name: gotoes
description: Load when building an application on the GoToES Rust event store (crates gotoes, gotoes-memorystore, gotoes-sqlite, gotoes-durableobject): defining payloads, appending events or batches, querying or streaming them live, resuming streams from a saved sequence, erasing aggregates or expiring events, testing against an in-memory store, and running the store inside a Cloudflare Durable Object.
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
tokio = { version = "1.55", features = ["macros", "rt-multi-thread", "time"] }

[dev-dependencies]
gotoes-testkit = { git = "https://github.com/tomyan/gotoes-rust", rev = "1ead00c6fef4c8e432339ce2b5a8c8697e3b73eb" }
```

- To follow the branch instead, write `branch = "main"` in place of `rev = ..`
  (the same for every GoToES crate, so they stay at one commit).
- The repository may be private: the build then needs GitHub access (for
  example `CARGO_NET_GIT_FETCH_WITH_CLI=true` and git credentials).
- The crates pin **tokio to exactly `=1.55.1`**; a requirement that needs
  another tokio will not resolve.
- Build with **Rust 1.97** or later (the repository's `rust-toolchain.toml`).
- Crate names: `gotoes` (types and traits), `gotoes-memorystore`
  (`MemoryStore`), `gotoes-sqlite` (`SqliteStore`), `gotoes-postgres`
  (`PostgresStore`), `gotoes-durableobject` (`DurableObjectStore`, inside a
  Cloudflare Durable Object), `gotoes-projection` (folds and rollups over a stream; see
  its crate docs), `gotoes-testkit` (test support, dev-dependency only).

## Choosing a store

| Store | Use it for | Make it |
|---|---|---|
| `gotoes_memorystore::MemoryStore` | tests, prototypes; no C dependency | `MemoryStore::new()`, `MemoryStore::with_clock(clock)` |
| `gotoes_sqlite::SqliteStore` | one process, one file; also in-memory | `SqliteStore::open(path)`, `SqliteStore::open_in_memory()`, `OpenOptions::new().clock(c).seeded_after(seq).open(path)` |
| `gotoes_postgres::PostgresStore` | several processes on one database | see that crate's docs (builder, schema migration, read replicas) |
| `gotoes_durableobject::DurableObjectStore` | one Cloudflare Durable Object, one document | `DurableObjectStore::open(state.storage())`; see "Cloudflare Durable Objects" |

Write application code against the **traits** in `gotoes`, not a store type:

- `EventStore`: `add_event`, `add_event_batch`, `query_events`, `event_by_seq`,
  `wait_for_sequence`.
- `ConsistentSnapshotStore: EventStore`: `append_event_from_snapshot` (build an
  event from a consistent read, then append it).
- `EraserStore: EventStore`: `erase_aggregate_events`.
- `HealthReporter`: `health()`.

All four stores implement all four traits. The traits are **not dyn-compatible**
(their methods return `impl Future`), so take a store as a generic parameter
(`S: EventStore`), never `Box<dyn EventStore>`. A clone of `MemoryStore` or
`SqliteStore` is another handle to the same events: clone it into tasks.

**Lifecycle.** (Not for `DurableObjectStore`, which has no `start` or `close`:
see "Cloudflare Durable Objects".) Appends, historical reads, `event_by_seq`
and erasure work on a store that was never started. **Live queries need `store.start()`**, which
must be called inside a Tokio runtime with its timer enabled (it spawns the
erasure of expired events); outside one it returns `StartError::NoRuntime`.
`store.close()` ends every live stream (their next item is
`Error::StreamClosed`), stops the erasure loop, and refuses later live queries
with `Error::StoreClosed`; appends and historical reads still work after it.
A closed store cannot be started again. A `SqliteStore` whose erasure runs keep
failing reports it through `health()` (`reference.md`, "Health").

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
`SequencesExhausted`, and SQLite's `Storage { detail }` and `Unusable(reason)`
(nothing stored).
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

## Cloudflare Durable Objects

`gotoes-durableobject` is an event store in a Durable Object's own SQLite
storage (Cloudflare's `SqlStorage`), built for `wasm32-unknown-unknown` with
`worker` 0.10.0 (workers-rs). `DurableObjectStore` implements the same traits
as `SqliteStore` and runs the same SQL statements, so code written against the
traits (`S: EventStore + EraserStore`) moves to it with a change of
constructor. Your Durable Object calls the traits directly and exposes its own
API; `gotoes-server` does not run inside it (decision 101). One object holds
one document's events.

```toml
[dependencies]
gotoes = { git = "https://github.com/tomyan/gotoes-rust", rev = "6461f31f290ad49ac43bc4bd8ec8f6ff918053bc" }  # preview-3
gotoes-durableobject = { git = "https://github.com/tomyan/gotoes-rust", rev = "6461f31f290ad49ac43bc4bd8ec8f6ff918053bc" }  # preview-3
worker = "=0.10.0"
wasm-bindgen = "0.2"   # worker's #[durable_object] macro names it
```

The object's class must use SQLite storage: list it under
`new_sqlite_classes` in the migration of your Wrangler file. On a class with
the older key-value storage, `open` throws a JavaScript exception rather than
returning an error.

Open one store in the object's constructor and keep it; call `run_alarm` from
the object's `alarm()` handler:

```rust
use gotoes::{EventParams, EventStore, Payload};
use gotoes_durableobject::{DurableObjectStore, OpenError};
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object};

#[derive(serde::Serialize)]
struct QuoteReceived {
    carrier: String,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// One delivery's quotes: one object, one store.
#[durable_object]
pub struct Delivery {
    store: std::result::Result<DurableObjectStore, OpenError>,
}

impl Delivery {
    fn store(&self) -> Result<&DurableObjectStore> {
        self.store
            .as_ref()
            .map_err(|error| worker::Error::RustError(error.to_string()))
    }
}

impl DurableObject for Delivery {
    fn new(state: State, _env: Env) -> Self {
        Self { store: DurableObjectStore::open(state.storage()) }
    }

    async fn fetch(&self, _request: Request) -> Result<Response> {
        let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
        let seq = self
            .store()?
            .add_event(EventParams::new("delivery", "delivery-1", quote))
            .await
            .map_err(|error| worker::Error::RustError(error.to_string()))?;
        Response::ok(seq.to_string())
    }

    async fn alarm(&self) -> Result<Response> {
        self.store()?
            .run_alarm()
            .await
            .map_err(|error| worker::Error::RustError(error.to_string()))?;
        Response::ok("")
    }
}
```

What differs from `SqliteStore`:

- **No `start` and no `close`.** Live queries are served from `open` on.
  Nothing in the store holds a task or a timer, so it does not keep the object
  awake.
- **Erasure runs on the object's alarm, not on a loop** (decision 99). An
  append whose events carry an erasure time sets the alarm, before its
  transaction, to the first whole millisecond after the earliest expiry plus
  `gotoes::expired_erasure::MARGIN`, unless an earlier alarm is already set.
  `run_alarm` erases what is due in one transaction, sets the alarm for the
  next expiry and returns that time (`None` when nothing is left to expire).
  An object with nothing due is not woken. If the erasure fails, or the read
  of the next expiry after it, the alarm is set one `INTERVAL` (a minute) on
  and the call returns the error; `health()` stays `Ok`, so log that error
  in your `alarm()` handler. If the storage refuses the alarm, an
  append returns `Error::Storage` and stores nothing, and `run_alarm`
  returns `Error::Storage`.
- **Alarm times are kept within what workerd takes**: 1970-01-01
  00:00:00.001 to 2262-04-11 23:47:16.854 UTC (workerd's own error names
  2189, but the limit is a signed 64-bit count of nanoseconds). An expiry
  whose alarm would be later is stored as any other, with the alarm set at
  the latest time; when it fires, `run_alarm` erases only what is due and
  sets it there again, until the expiry is due. An alarm that would be
  before 1970 is set at the earliest time, and fires at once. `run_alarm`
  still returns the real next erasable time. Whether deployed Workers have
  the same limits has not been checked.
- **If you use the alarm yourself**, set your own time only after `run_alarm`
  returns, and keep the earlier of the two. If you delete the alarm, or set a
  later time, at any other moment, call `run_alarm` afterwards. The store only
  moves the alarm earlier and never deletes it.
- **An event's row is at most `EVENT_SIZE_LIMIT` (8,000,000) bytes**, measured
  as the bytes of its text columns plus 8 for each integer column (decision
  100). A larger event is refused with `Error::EventTooLarge { position, size,
  limit }`, and nothing of the batch is stored. Keep large documents out of
  events.
- **Sequences stop at `SEQ_LIMIT`, 2^53 − 1**, the largest integer a JavaScript
  number holds exactly: an append past it is `Error::SequencesExhausted`, and
  a seed above it is `OpenError::SeedOutOfRange` at open.
- **One store per object.** A second `open` on the same storage reads the same
  tables, but its appends do not wake the first store's live streams.
- **The tables are named `gotoes_events`, `gotoes_sequence_counter` and
  `gotoes_schema_version`**, beside your own; do not use those names.
- **`WorkersClock`** is the default clock: the time from JavaScript's `Date`,
  sleep on `setTimeout`. `Clock::instant` returns `gotoes::Instant`
  (`web_time::Instant` on wasm).

**Hibernation.** When the object hibernates, the store and its streams go with
its memory. The woken object's constructor opens the store again; reopen each
client's stream with `Start::AfterSeq` of the last sequence that client was
given (for example, kept in its WebSocket attachment), as in "Resuming":

```rust
use futures_util::StreamExt;
use gotoes::{EventStore, Filter, QueryOptions, Seq, Start};
use gotoes_durableobject::DurableObjectStore;

/// The quotes after `saved`, the last sequence a client was given.
async fn resume(store: &DurableObjectStore, saved: Seq) -> usize {
    let options = QueryOptions::default().with_start(Start::AfterSeq(saved));
    let filter = Filter::default().with_aggregate_ids(["delivery-1"]);
    store.query_events(vec![filter], options).await.count().await
}
```

The WebSocket transport is the application's (decisions 98 and 101).

**Forks.** A fork of a document is a new object whose store is opened with
`OpenOptions::new().seeded_after(s).open(storage)`, so its first event is
`s + 1` (decision 97). On storage that already holds events, the seed is
checked, not applied (`OpenError::SeedMismatch`). Erasure in the source does
not reach forks (decision 102).

**Testing.** No Durable Object storage exists natively, so test the
application's logic against `SqliteStore` or `MemoryStore` behind the traits,
and keep `gotoes-durableobject` for the object itself. Do not depend on
SQLite-only items (`SqliteStore::open(path)`) outside the code that makes the
store. Test the object itself in workerd under `wrangler dev --local`
(Miniflare), as this repository does: the gate's workers stage builds a test
Worker (`crates/gotoes-durableobject/tests/worker`) whose objects open the
store as above, and runs checks against it there. They cover appends and
batches with their retries, reads by sequence, queries with each `Start`,
the filters, `to_seq` and `limit`, live streams, reopening the store after
workerd restarts on the same storage, `seeded_after`, the 8 MB limit, the
sequence cap, the alarm (set by an append, moved only earlier, kept when your
own is earlier, `run_alarm` inside `alarm()`, the retry alarm after a
failed run, and workerd's limits on its time), erasure, a batch the storage refuses part way through (nothing
of it stored), and `WorkersClock`. Miniflare accepts rows larger than the production limit, so a
local test shows the store's own `EVENT_SIZE_LIMIT` but not Cloudflare's.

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
  not supported: a statement that meets the other connection's lock waits up
  to 1 s for it, then fails with `Storage`, and live streams see only appends
  made through their own store. Statements run on the thread that polls the
  future, so a file store's disk work blocks that thread.
- **A file is in WAL mode.** `open` sets it, and it stays in the file. SQLite
  keeps `{path}-wal` and `{path}-shm` beside the file while it is open, and
  committed appends may be only in the `-wal` file until a checkpoint, so
  copying the database file alone can lose them. Back up with SQLite's backup
  (`sqlite3 quotes.db ".backup copy.db"` or `VACUUM INTO`), or copy all three
  files with the store closed. A reader such as an operator's `sqlite3` shell
  does not block the store's writes in WAL mode.
- **Erasure and expiry are not hidden from live consumers**: events already
  delivered stay delivered. Keep personal data in aggregates you can erase,
  and out of snapshot and rollup events (which erasure of the source does not
  touch).
- **`seeded_after` on an existing database is checked, not applied**
  (`OpenError::SeedMismatch`).
