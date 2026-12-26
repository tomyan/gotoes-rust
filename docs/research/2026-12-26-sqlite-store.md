# Spike SQ0: a SQLite store, and readiness for a Cloudflare Durable Object

Date: 2026-12-26. Branch `spike-sqlite`, from `main` at `d7b0ab9`. Go reference: `gotoesdev/gotoes` at `d9c89c7`. This is a spike: the code is a prototype that will not be merged, and this report is its output.

## Summary

- **Sequences from a counter row work, and need none of the PostgreSQL ordering machinery.** The prototype store (`crates/gotoes-sqlite`, on rusqlite 0.44 with SQLite bundled) passes all eleven contract suites the memory store and the PostgreSQL store run, at the first attempt, the memory store's own unit tests ported to it, and four tests of its own for the counter; the mutation gate passes on it. Its rules are the memory store's: one writer, sequences given and published under one lock, so it is contiguous by construction (Go design doc, "Stream ordering invariant", "Memory store"). No gap markers, watermark, checkpoints, append retry or LISTEN/NOTIFY.
- **The contract suites alone do not pin a store down.** On the prototype with the suites only, the mutation gate missed 56 of 247 mutants, among them a live stream never woken by an append, a snapshot append handed an empty snapshot, and `SequenceNotCommitted` never returned. The memory store's unit tests catch them; a new store needs its own unit tests, or the kit needs more cases.
- **The crates build for `wasm32-unknown-unknown` with a small patch, but do not run there.** `gotoes`, the memory store, the kit, the protocol, the authoriser and the projection need only getrandom's `wasm_js` feature. The server and the client need Tokio's networking left out. Every crate that reads the clock or waits would panic at run time on Workers. `Clock::instant()` returns `std::time::Instant`, which cannot be made on wasm32 at all.
- **The store traits cannot be implemented by a Durable Object type as they stand**, because of their `Send` bounds. `SendWrapper` around the JS handles fixes that without changing the traits. The `Clock::instant` signature needs a change to approved public surface.
- **Estimates:** a real SQLite store (native, rusqlite), about 2 to 3 weeks of slices. A Durable Object adapter on top of it, about 3 to 5 weeks, most of it in the clock, timers, transactions and the test harness rather than in SQL.

## Step 1: wasm readiness

Each crate was built with `cargo build --target wasm32-unknown-unknown -p <crate>` in a separate worktree of `main` (`d7b0ab9`). Each blocker was fixed in the smallest way to find the next. The experimental patch is `docs/research/2026-12-26-wasm-experiment.patch` (7 files, +80/−3, `Cargo.lock` included). It was not applied to this branch's crates: it is kept as a file so that the gate on this branch runs on `main`'s crates unchanged. Native `cargo build --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass with it applied.

### Compile blockers per crate

| Crate | Blockers, in order | Fix used | Size |
|---|---|---|---|
| `gotoes` | getrandom 0.3.4 `compile_error!` on wasm32-unknown-unknown (direct dependency, and through `ulid`) | `getrandom` with `features = ["std", "wasm_js"]` under `[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]`. With 0.3.4 the feature alone is enough; the `--cfg getrandom_backend` flag the error text asks for is not needed (checked by a clean rebuild). It uses `crypto.getRandomValues`, which Workers provide. | 3 lines |
| `gotoes-memorystore`, `gotoes-testkit`, `gotoes-protocol`, `gotoes-authorise`, `gotoes-projection` | Only getrandom, through `gotoes`. Tokio with `rt`, `sync` and `time` compiles on wasm32 (no `net`). | none beyond `gotoes` | — |
| `gotoes-server` | 1. mio, through axum's `tokio` feature (`axum/tokio` → `hyper-util/tokio` → `tokio/net`). 2. With that feature off: `axum::serve`, `tokio::task::Id` in the write timeout (`write_timeout.rs`, `server.rs`). | axum's `tokio` feature only off wasm; `mod write_timeout`, its `pub use` and `Server::write_timeout_listener` left out on wasm, with a stub `take_timed_out() -> false`. On Workers there is no listener to time out. | ~21 lines, 3 files; removes public items on wasm (a `MAPPING.md` question) |
| `gotoes-client` | 1. mio, through hyper-util's `client-legacy` and `tokio` features. 2. With those off: `hyper_util::client` and `TokioExecutor` in `client.rs`. | features only off wasm; a stub transport that always fails to connect. Compiles; does nothing. | stub ~57 lines; a real `worker::Fetch` transport is medium to large: `Response<hyper::body::Incoming>` runs through 5–6 files, and `Incoming` cannot be made outside hyper |

With the patch all eight crates build for wasm32, alone and together, in dev and release. The baseline failure and the patched build were both run again by the lead to confirm.

### Run-time hazards (compile, then panic on Workers)

On wasm32-unknown-unknown `std::time::Instant::now()` and `SystemTime::now()` panic, and Tokio's `sleep`, `timeout`, `interval` and `spawn` panic with no Tokio runtime, which a Worker does not have. `tokio::sync` works without a runtime.

- `gotoes`: `SystemClock::now` (`clock.rs:65`) panics unless the `time` crate's `wasm-bindgen` feature is on (then it uses `js_sys::Date`; small fix). `SystemClock::instant` (`clock.rs:69`) and `SystemClock::sleep` (`clock.rs:73`) panic.
- `gotoes-memorystore`: defaults to `SystemClock`; `start()` returns `StartError::NoRuntime` (`lifecycle.rs:127`), and live queries need `start()`. The erasure loop is a spawned Tokio task; on Workers it would be a Durable Object alarm, or `wasm_bindgen_futures::spawn_local`.
- `gotoes-server` (`longest_wait.rs`, `routes/read.rs`, `routes/stream.rs`, `routes/stream/frames.rs`) and `gotoes-client` (`exchange.rs`, `stream/body.rs`, `stream/historical.rs`, `stream/live.rs`) call Tokio's timers and `Instant::now` directly, not through `Clock`. Moving those waits behind `Clock` is medium work in each crate (4–5 files).
- `gotoes-testkit`: `tokio::spawn`, Tokio timeouts, `Handle::current()` and `SystemTime::now()` throughout the suites. Running the suites inside a Worker would need a different harness (large); running them natively against the same SQL is the practical route (see step 2).

What a Workers build would use instead: getrandom `wasm_js` for randomness; time's `wasm-bindgen` feature or `worker::Date` for the wall clock (note that `Date.now()` in Workers does not advance during synchronous execution, only across I/O); `web_time::Instant` (the same type as `std::time::Instant` on native) for monotonic time; `worker::Delay` for waits; Durable Object alarms for the erasure of expired events; `spawn_local` or `ctx.wait_until` in place of `tokio::spawn`; `tokio::sync` or `futures-channel` for channels; axum's `Router` as a `tower::Service` for HTTP in; `worker::Fetch` for HTTP out.

### Can the store traits be implemented in a single-threaded wasm Durable Object?

Not as they stand. `EventStore: Send + Sync`, `HealthReporter: Send + Sync` and `Clock: Send + Sync`; every async method returns `impl Future + Send`; `EventStream: Send + 'static`; `Error: Send + Sync`; `Clock::Sleep: Send`; `ConsistentSnapshotStore` asks `B: Send`, `F: Send`. workers-rs handles (`State`, `Storage`, `SqlStorage`, `Env`, `JsValue`, and the `JsFuture`s their methods await) are `!Send` and `!Sync`, so a type holding one meets none of these.

Options:

- **(a) Wrap the JS handles, futures and streams in `SendWrapper`** (the `send_wrapper` crate; workers-rs has its own in `worker::send`, not checked in this run). `SendWrapper<T>` is `Send + Sync` and panics only when touched from another thread, which cannot happen on single-threaded wasm. The `unsafe impl` is in the dependency; `unsafe_code = "forbid"` applies to this workspace's crates only. The traits do not change, so the server's axum handlers and the generic code keep working. Boilerplate in the adapter crate: medium.
- (b) `?Send` variants of the traits: doubles the public trait surface and breaks the server and the kit, which spawn tasks and need `Send`. Large.
- (c) `unsafe impl Send`: forbidden.

Recommended: (a). Separately, **`Clock::instant() -> std::time::Instant` cannot be implemented on wasm32**: `Instant::now()` is the only way to make one, and it panics there. Changing the return type to `web_time::Instant` keeps native code unchanged, but it is a change to approved public surface and goes to the founder.

On a Durable Object the store's own lock is not needed for thread safety (one thread), but it still marks what must not interleave: an append's statements must not be split by an `await` (see "Transactions" below).

## Step 2: the SQLite prototype

### What was built

`crates/gotoes-sqlite`, 2302 lines of library code and about 5 600 of tests, adapted from the memory store (`crates/gotoes-memorystore`): the selection rules, start positions, windows, sequence-reference patching, idempotency classification, live streams and lifecycle are the memory store's code, with its in-memory `State` replaced by SQLite. Commits `e9b21f9` (the store) and `cb1118c` (the ported tests and two fixes they forced) on this branch.

- **Schema** (`src/sql.rs`): one table `events` with `seq INTEGER PRIMARY KEY` (the row id, no `AUTOINCREMENT`), the five key columns under a `UNIQUE` constraint, `schema_type`, `has_expiry`, the metadata as JSON text and the payload as JSON text. A one-row table `sequence_counter (only INTEGER PRIMARY KEY CHECK (only = 1), last_seq INTEGER NOT NULL)`, holding the highest sequence given (0 before the first). It held the next sequence at first; the memory store's tests give `i64::MAX` and expect the next append refused as exhausted, and the next after `i64::MAX` cannot be stored.
- **Append** (`src/append.rs`): under the store's one lock, one transaction reads the counter, prepares the batch through `gotoes::EventBatch::prepare` (so reserved keys and sequence references are handled as in the memory store, `EventSeqRef` patched with `patch_seq_ref_markers` from the counter's sequences), looks each key up in the table for duplicate and conflict classification, inserts the rows, sets the counter to the last of them, and commits. A refused batch drops the transaction, which rolls back, so it takes no sequence. After the commit, still under the lock, the appended events wake every live stream whose selection accepts one.
- **Sequences**: gap-free and in order, because only the counter gives them and only under the lock. Erasing the newest event does not let its number be given again (`max(seq) + 1` would): `tests/sequences.rs` checks this, also across a database file closed and opened again.
- **Reads**: a read by sequence is one indexed `SELECT`. A live stream's poll reads `WHERE seq > position ORDER BY seq` with a lazy cursor and stops at the first event its selection accepts. Opening a query resolves its start with the memory store's code over the rows it needs (`State::resolve` in `src/store.rs`): a `LatestN(n)` start reads the rows from the newest back until it holds n + 1 selected events (enough to know where the last n begin and which stored event comes before them); a live stream from the beginning, a sequence or a time reads none; a historical read and any `LatestOfSchemaType` start read every row. The filters are applied in Rust, not in SQL. This is the prototype's main shortcut (see "Work for a real store").
- **What the ported tests found.** At first every query opened read the whole table. Go's `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock`, ported with the memory store's tests (3000 appends on one thread while `LatestN` streams are opened on another), then overran its 8 s bound: not a deadlock, but quadratic work, each opening decoding every row of a growing table. With the backward read it takes 0.3 s.
- **Erasure**: of an aggregate, one `DELETE`; of expired events, every minute between `start` and `close`, a transaction that reads the rows with `has_expiry = 1` and deletes those past the margin. A failed run is dropped and retried at the next; a real store would report it.
- **Lock**: `Mutex<rusqlite::Connection>`. Lock order: lifecycle, database, subscribers.

### Contract suite results

All suites the memory store runs, run from `crates/gotoes-sqlite/tests/contracts.rs` with the same factory shape (`NowStart::AfterNewest`, no buffer, `caught_up` returning at once):

| Suite | Result |
|---|---|
| `assert_all_stores` | pass |
| `assert_query_start` | pass |
| `assert_start_position` | pass |
| `assert_time_erasure` | pass |
| `assert_latest_schema_type` | pass |
| `assert_reserved_keys` | pass |
| `assert_seq_ref_encoding` | pass |
| `assert_snapshot_append` | pass |
| `assert_store_lifecycle` | pass |
| `assert_behind_consumer` | pass |
| `assert_stream_ordering` | pass |

None failed; nothing was changed in the kit or in the suites to make them pass.

The memory store's unit tests (about 5 300 lines in its `tests.rs` and `*_tests.rs` files, Go's `memorystore` tests among them) were then ported, with the fixtures changed where they read the in-memory state: the stored ids and keys are read from the table, and the highest sequence is set by an `UPDATE` of the counter written in the test fixture, not in `src/sql.rs`, since no library code needs it. All pass after the two fixes above. The crate has 189 tests, which take about 2.2 s in all (the slowest, eight readers at different speeds, 2.0 s). The fast gate's whole run on this branch: 3197 tests, 17.2 s, under the 30 s budget.

The mutation gate (`scripts/mutation-gate`, every mutant in the lines changed since `main`):

| Tests present | Mutants | Caught | Unviable | Missed |
|---|---|---|---|---|
| contract suites and the 4 counter tests | 247 | 79 | 112 | 56 |
| with the memory store's unit tests ported | 252 | 137 | 114 | 1 |
| after the backward read was rewritten | 250 | 136 | 114 | 0 |

The 56 misses with the suites alone fell in: the expired-erasure loop and its arithmetic (`erasable`, `erasable_before`, `next_due`, `run_if_started`), the live streams' wake-up (`Subscribers::wake` and `Subscription::wait_with` replaced by nothing), whether an event is online, a stream's deregistration on drop, `refuse_uncommitted`, the snapshot's contents (an empty snapshot), the counts erasure returns, `Error::source` and `batch_position`, `Debug`, `FusedStream` and `size_hint`. The suites' polling with deadlines hides a missing wake-up. The one miss after porting was an equivalent mutant: `<` to `<=` in the backward read's stopping test reads one more row and gives the same answers; the loop was rewritten so that its stopping test has no equivalent mutant.

### Rough measurements

Release build, database in memory, one run each on the 4-core container, by a throwaway test not committed: 2000 single-event appends 31 ms (about 15 µs each); 80 batches of 100 events 89 ms; a historical read filtered to one aggregate over 10 000 events 14 ms (100 hits; it decodes all 10 000 rows); opening a live `LatestN(1)` stream filtered to one aggregate and reading its first event over 10 000 events 1.2 ms (12 ms before the backward read); an append and its live delivery 0.17 ms. A historical read's cost grows with the table, because filters are applied in Rust after a full scan.

### Where rusqlite and the Durable Object `SqlStorage` API differ

| Matter | rusqlite (prototype) | Durable Object `SqlStorage` | What the shared SQL module needs |
|---|---|---|---|
| Transactions | `Connection::transaction()` sends `BEGIN`; commit or roll back on drop | `sql.exec()` refuses `BEGIN` and `SAVEPOINT`; transactions through `ctx.storage.transactionSync(fn)` (synchronous) or `transaction(fn)` (async). workers-rs 0.10 exposes the async `transaction()` only. | A trait over "run this closure in a transaction" with two implementations. For the Durable Object, call `transactionSync` through `js-sys` on the storage object if workers-rs still lacks it: an append's statements are all synchronous, so the synchronous form fits, and it keeps any `await` out of the append. |
| Cursors | `Statement::query` with a lazy `Rows`; prepared statements cached (`prepare_cached`) | `exec()` returns a `SqlStorageCursor`, iterated lazily, or `toArray()`, `one()`, `raw()`; no prepared statements in the API | The module should hand back rows through an iterator of decoded values and keep statement text constant, so neither side depends on caching. |
| Numbers | `i64` both ways | INTEGER columns cross into JavaScript as `number`, exact only to 2^53 − 1 | Sequences must stop at 2^53 − 1 on a Durable Object (`SequencesExhausted` there, not at `i64::MAX`). The sequence-reference markers are already in [10^15, 2^53 − 1], chosen for JavaScript clients. Times are kept inside the metadata JSON text, not as integer nanoseconds, so they do not cross as numbers. |
| Text and blobs | `String`, `Vec<u8>` | `string`, `ArrayBuffer` | Payloads as JSON text, as now. |
| Limits | none that matter here | 8 MB per row or string, 100 KB per statement, 100 bound parameters, 100 columns, 10 GB per object | The insert binds 10 parameters per row, one statement per row: within limits. Payloads arrive as bound parameters, not statement text, so the 100 KB limit applies to the SQL only. A payload near 8 MB (metadata and data are two strings, each under 8 MB, but the row under 8 MB too) needs a refusal of its own with a clear error. A filter translated to SQL `IN (...)` lists must stay under 100 parameters, or be split. |
| Errors | `rusqlite::Error` | a thrown JS exception (`worker::Error` holding a `JsValue`, `!Send`) | The store's error carries the message as text (`Error::Storage { detail }` in the prototype). |
| Threads | `Connection` is `Send`, not `Sync`; hence the `Mutex` | one thread; handles `!Send` | `SendWrapper`, as in step 1. |

## Work for a real store, and estimates

A real native SQLite store (crate `gotoes-sqlite`, rusqlite), in slices, assuming the memory store's code is shared rather than copied:

1. Factor the memory store's selection, start and window rules so that they work over a source of events rather than a `Vec` (they are copied in the prototype). 2–3 days. This also stops two stores drifting.
2. Push the filters, `to_seq` and the start into SQL: indexes on the key columns and on `schema_type`; `LatestN` as `ORDER BY seq DESC LIMIT n`; `LatestOfSchemaType` boundaries as one query per filter branch, as the PostgreSQL store does. 4–6 days, with the filter-to-SQL translation the largest part and the one to test hardest (the kit's suites and the memory store's unit tests both apply).
3. Keep the memory store's unit tests running on it (done in the spike by copying; a real slice would share them, or the fixtures, between the two stores). 1–2 days.
4. Report failures of the expired-erasure run through the store's health, as the PostgreSQL store does. 1 day.
5. File-backed use: journal mode (WAL), `busy_timeout` if another process may open the file, and the schema's version. 1–2 days.

Total about 2 to 3 weeks of slices through the factory's loop, reviews included.

A Durable Object adapter on top:

1. A database trait under the SQL module with a rusqlite and a `SqlStorage` implementation (transactions, cursors, numbers as above). 3–4 days.
2. The clock: `Clock::instant` on `web_time::Instant` (founder decision), a Workers clock on `js_sys::Date`/`performance.now()` and `worker::Delay`, and `SendWrapper` around its sleep. 2–3 days.
3. The erasure loop as a Durable Object alarm in place of a spawned task, and the live streams' wake-up across the object's requests. 3–5 days.
4. The getrandom and `time` wasm features in `gotoes` (small), and the server's and client's direct Tokio timers moved behind `Clock` if they are to run in a Worker (medium each; not needed for a store-only Durable Object reached through the server elsewhere).
5. A test route: the contract suites run natively on the rusqlite implementation of the same SQL module; a smaller set run under Miniflare or `wrangler dev` against a real object. 4–6 days, the least certain part.

Total about 3 to 5 weeks. The SQL itself is the small part.

## What a real slice would need the founder to approve

Dependencies:

- `rusqlite` with `bundled` (MIT), which brings `libsqlite3-sys` (MIT) and builds SQLite's C source with `cc`. rusqlite 0.41 or later is needed (the prototype uses 0.44, the current release): cargo-deny refuses 0.37 (`RUSTSEC-2026-0459`, CVE-2026-119375 in SQLite up to 3.53.2; `libsqlite3-sys` 0.39 and later bundle the fix). The prototype was first written on 0.37 and moved to 0.44 when the full gate refused it.
- For the Durable Object adapter: `worker` (workers-rs), `wasm-bindgen`, `js-sys`, probably `send_wrapper` (or workers-rs's own), and `web-time`. getrandom's `wasm_js` feature and time's `wasm-bindgen` feature, on wasm targets only.

Public surface (proposed; none of it is in `MAPPING.md`, and none of it has a Go counterpart, since Go has no SQLite store):

| Rust item | Form in the prototype | Notes |
|---|---|---|
| `gotoes_sqlite::SqliteStore<C = SystemClock>` | `open_in_memory() -> Result<Self, Error>`, `with_clock(C) -> Result<Self, Error>` (in memory), `open(&Path, C) -> Result<Self, Error>`, `start`, `close`, `Clone`, `Debug`; implements `EventStore`, `ConsistentSnapshotStore`, `EraserStore`, `HealthReporter` | The constructors are fallible, unlike `MemoryStore::new`, so there is no `Default`. A builder may fit better once there are options (journal mode, path). |
| `gotoes_sqlite::Error` | the memory store's `Error` plus `Storage { detail: String }` | `#[non_exhaustive]`; `From<rusqlite::Error>` is public, which puts rusqlite in the public API; a real slice should keep it private. |
| `gotoes_sqlite::StartError` | the memory store's | Could be shared with the memory store's. |
| `gotoes_sqlite::QueryStream<C>` | the memory store's | Same. |
| `gotoes::Clock::instant` return type | unchanged in the prototype | `web_time::Instant` for wasm; a change to an approved row. |

## Commits and gates

- `e9b21f9 slice(SQ0): prototype a SQLite store with a sequence counter row`. Fast gate passed in the pre-commit hook (3023 tests, 15.4 s).
- `d40df24 docs: report spike SQ0 on a SQLite store and wasm readiness`.
- `cb1118c slice(SQ0): port the memory store's unit tests to the SQLite prototype`. Fast gate passed (3197 tests, 17.2 s).
- A `docs:` commit bringing this report up to date.
- `scripts/check full` passed on the prototype once rusqlite was 0.44 (format, structure, lints, tests, doc tests, docs, dependencies); its first run, on 0.37, failed at the dependency check as above. The mutation gate failed on `e9b21f9` (56 missed) and passed on `cb1118c` (0 missed), as in the table above. The push of the branch runs `scripts/check deep` in the pre-push hook: full, the commit rules, and the mutation gate.
- No `MAPPING.md` rows were added: the gate does not require them (the structure check reads `public-items.txt` and `public-surface.txt`, which the crate has), and the rows above are proposals only.
- Tools: cargo-nextest, cargo-deny and cargo-mutants were not installed in the container and were installed with `cargo install --locked`. The `wasm32-unknown-unknown` target was added with rustup.
- Changes to other crates: none on this branch. The step 1 experiment changed `gotoes`, `gotoes-server` and `gotoes-client` in a separate worktree; the patch file holds it.

## Open questions

### Forks of a document

Each Durable Object would hold one document's events. A copy is a new object seeded with a snapshot of the document's state and a record of where it came from: the source object and the sequence the snapshot was taken at. History before the fork stays in the source.

- **Sequences in a fork: continue from the source sequence.** If the fork was taken at source sequence S, the fork's counter starts at S + 1, and the seed snapshot is its first event at S + 1 (or the fork records "base S" and its first own event is S + 1). Then a sequence names one point in the document's history in both objects: a reader that holds position S in the source can go on in the fork without translation, `AfterSeq(n)` for n ≤ S means "from the source", and a client's `EventSeqRef` values written before the fork still name the same events. Restarting at 1 would make every sequence ambiguous between objects and need a translation table. The counter row makes either choice one `UPDATE` at creation; continuing needs nothing else in the store. The cost: a fork's sequences do not start at 1, which the store must accept (the prototype's counter can be seeded; `Seq` allows it), and `wait_for_sequence` and `SequenceNotCommitted` must treat 1..=S as "before this object" rather than "not yet assigned".
- **Reaching the history before the fork.** The fork's store needs a record of its origin (source object id, base sequence S), readable through the store, and a query that starts at or below S must either be refused with an error that names the source and S, or be served by reading the source object up to S and then the fork from S + 1. The second is a composite stream across two objects, which the store traits do not have; it belongs above the store (in the server or a client library), since a Durable Object should not block on another object for each read. A fork of a fork chains: each object records only its parent and base, and a reader walks the chain. Which events the snapshot holds (one rolled-up event or the latest event per aggregate) is the application's choice through `append_event_from_snapshot`.
- **Erasure in the source.** Erasing an aggregate in the source deletes its rows there only. A fork's seed snapshot was built from them and may contain the erased data, and so may any event the fork appended that copied it; the Go design already says erasure does not touch derived data ("Erasure and snapshot appends"). For erasure to reach forks, the source would need the list of its forks and send each an erasure request, and each fork would then decide what to do with its seed (rebuild it from the source, which no longer has the data, or drop the erased aggregate's part). A reader of a fork who walks back into the source after an erasure sees the source's history with the aggregate gone, which is the same as any reader of the source. Expiry-based erasure has the same shape: a fork's seed should carry the earliest expiry of what it was built from, or the application must not fold expiring events into a seed. This needs a founder decision before forks are built.

### Other questions

1. Should the rules the prototype copies from the memory store (selection, start, window, sequence-reference acceptance) move into a shared crate, so that the memory and SQLite stores share one implementation (and the memory store could become the SQLite store held in memory)?
2. Should `Clock::instant` move to `web_time::Instant`, or should the clock trait stop exposing an instant at all (the stores use it only for the erasure cadence)?
3. On a Durable Object, how do live streams wait? An object handles one request at a time per input gate; a live stream held open across requests (a WebSocket, or a long response) is woken by the append request that commits. The in-memory wake-up of the prototype fits, but its lifetime is the object's: when Cloudflare evicts an idle object its streams end. Is "a live stream ends when the object is evicted, and the client reconnects with `AfterSeq`" acceptable?
4. Should the expired-erasure run on a Durable Object be an alarm, set to the earliest expiry plus the margin, rather than a fixed minute cadence? That would differ from Go's cadence but would not wake an idle object every minute.
5. Is a size limit per event, below the Durable Object's 8 MB per string, to be part of the store's contract (it is not in Go's)?
6. Do the server's and the client's timers need to run inside a Worker, or only the store? If only the store, the server and client wasm work in step 1 is not needed.
