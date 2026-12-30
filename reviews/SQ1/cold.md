Commit: 6bc26f545ffdccef4df25d98666e63936c7c9c69
Verdict: fail

Cold review of slice SQ1 (round 1): the crate `gotoes-sqlite`, its store, constructors and errors. Base `f85d753`, Go `d9c89c7`. Go has no SQLite store, so the behaviour reference was the store contract and the memory store (`gotoes-memorystore`, ported from Go's `memorystore/`).

## Gate

`scripts/check full`, run in a scratch worktree with its own target directory, `CARGO_BUILD_JOBS=2`:

- Run 1: exit 1. Format, structure and lints passed. The test stage reached its 30 s limit (`Summary [29.387s] 3211/3334 tests run`). The 9 tests counted as failed were all ended by SIGTERM from the timeout; no test reported a failed assertion. Two other reviewers were building at the time (load average 4.4 on 4 cores).
- Run 2, once the build was done: exit 0, `3334 tests run: 3334 passed` in 29.0 s, and doc tests, docs and dependencies passed. On this host the suite is about 1 s inside its limit.

The probes below were run in the same scratch worktree, which has been removed.

## Findings

1. **rusqlite sets a 5 s busy timeout on every connection it opens. The approved row says a lock held by another writer makes a statement fail at once, and the code does not say where the 5 s wait comes from.** `MAPPING.md` line 351 (the `SqliteStore` row) says: "Until slice SQ3 sets `busy_timeout`, a statement that meets such a writer's lock fails at once with `Error::Storage` (`OpenError::Storage` while opening)". rusqlite 0.44 calls `sqlite3_busy_timeout(db, 5000)` in `InnerConnection::open_with_flags` (`rusqlite-0.44.0/src/inner_connection.rs:91`). That is the path behind `Connection::open` and `Connection::open_in_memory` at `crates/gotoes-sqlite/src/open.rs:140` and `:161`. Probe: a store on a file, with a second `rusqlite::Connection` holding `BEGIN IMMEDIATE` on the same file. `add_event` returned `Err(Storage { detail: "database is locked" })` after 5.01 s, not at once. The store holds its own `Mutex<Connection>` for those 5 s, at `append.rs:71`, `erasure.rs:49` and `open.rs:183`. So:
   (a) the row's statement is false;
   (b) the store has a 5 s wait whose number the code does not give or explain (CLAUDE.md: "Every wait has a deadline, and the code says where the number came from");
   (c) the reason the row gives for the store-lock wait having no deadline ("held only while SQLite runs one statement or one transaction on a local database") leaves out that a statement can sleep for up to 5 s in SQLite's busy handler. `TIDY.md` item 5 under "2026-12-30, slice SQ1" carries the same gap ("SQ3's `busy_timeout` bounds a wait for another connection's lock") as if no timeout were set now.
   Either set the timeout on purpose (0, to match the row, or a stated value), or correct the row, and send it to the founder.

2. **After `close`, an unresolved live stream yields `Error::StoreClosed`, not `Error::StreamClosed`.** This happens to a live query whose first reads failed (`query.rs:65` makes it `Inner::Unresolved`). Each poll makes the query again (`stream.rs:162-173`, then `query.rs:60`, then `live.rs:95`). Once the store is closed, `live_refusal` refuses the new query with `StoreClosed`, and the stream becomes `Refused(StoreClosed)`. Probe: a started store with one unreadable row, and a live `LatestN(1)` query that yields `Storage`. After `store.close()` the next poll gives `Ready(Some(Err(StoreClosed)))`.
   - The memory store's live streams yield `StreamClosed` once the store is closed. So does this crate's own doc: `stream.rs:35`, "once the store is closed it yields [`Error::StreamClosed`] on every poll".
   - `gotoes::ErrorBackoff` ends at once at `StreamClosed` (`gotoes/src/backoff.rs:120`). On `StoreClosed` it backs off and retries until `max_error_retries`. A consumer reading through it therefore keeps waiting on a closed store.
   - The `QueryStream` row says how an unresolved query is retried. It does not say what happens when the store closes before a retry succeeds, so the slice has settled that case itself (review item 2).

3. **An append whose metadata cannot be written as JSON is refused with `Error::Storage`; the memory store accepts it.** `sql.rs:162` encodes the metadata with `serde_json::to_string` and maps a failure to `Storage`. `EventMetadata.created` and `erasure.expires_at` are written as RFC 3339 (`gotoes/src/rfc3339.rs:73-79`). `time` cannot write a year below 0, or an offset with seconds, in that format.
   - Probe: `ErasureConfig::at(datetime!(-0001-06-01 0:00 UTC))`. On `SqliteStore` the append gave `Err(Storage { detail: "The year component cannot be formatted into the requested format." })`. On `MemoryStore` it gave `Ok(Seq(1))`.
   - A `Clock` whose `now` has an offset with seconds would make every append fail in the same way. That case was not probed; it follows from the same formatter.
   - The rows say each method behaves as the memory store's, "with `Error::Storage` added to each method's errors where a statement can fail". The `Error` row says `Storage` is "a statement SQLite failed, or a stored row it could not read back". An encoding failure before any statement runs is neither. This is a refusal the slice has chosen itself where the reference accepts the event: report it to the founder (review items 1 and 2).

4. **The read-back event differs from the memory store's for an empty agent.** An event appended with `origin.agent == Some("")` (the field is public) reads back as `agent: None`, because the metadata goes through JSON and `Origin`'s serde drops an empty agent. The memory store gives back `Some("")`. Probe: `event_by_seq` on each store, with the same params. Go cannot tell the two apart (`Agent` is a string), so this is minor. But the crate says it has the memory store's behaviour (`store.rs` doc, "with the same behaviour"), and here it does not. Either record the difference or normalise. Report it rather than settle it.

5. **The `Debug` shape of an unresolved stream is not in its approved row.** `stream.rs:243` writes `QueryStream { unresolved: <failure> }`. The `QueryStream` row (`MAPPING.md`, Area Q) lists `Debug` as "a refusal, how many historical events are left, a live position, or ended". `TIDY.md` item 6 records this for the founder, but the public behaviour still differs from its approved row (review item 3). The `#[expect(clippy::missing_fields_in_debug)]` reason at `stream.rs:234` says the shape is "as its row in MAPPING.md says", which is not wholly true until the row is changed.

6. **Counter values the store did not write are accepted without being recognised.**
   - `sql.rs:133` reads a `last_seq` that is not a valid `Seq` as "nothing given". Probe: after two appends, the rows deleted and `last_seq` set to -7, the next append was given sequence 1 again. That breaks "never given again", which the open check of a database with events and no counter exists to protect.
   - `open.rs:204` reads a stored seed that is not a valid `Seq` (for example 0) as no seed. Probe: the open was refused with the text "sqlite: the database was created without a seed, not seeded after 5", which is false for that database.
   - Both cases need a database changed by hand, so the impact is low. Still, the open should refuse a counter row it cannot read as this store's (`OpenError::Storage`) rather than default it (review item 5).

7. **Statements in names and comments that the code does not bear out.**
   - `lifecycle.rs:212`: `let _rolled_back = crate::erasure::erase_expired_at(...)` binds the run's `Result<u64, Error>`. A run that succeeds is committed, not rolled back. A name like `_run` says what the binding holds.
   - `sql.rs:2`: "Nothing else in the crate names a table or a column." The crate's tests do: `fixture_tests.rs` (`set_highest`, `stored_ids`, `stored_keys`), `storage_tests.rs` and `open/tests.rs`. "No library code outside this module" would be true.

## Checked and found as the rows and the memory store say

- The append (`append.rs`) is the memory store's `append.rs`, with the stored-key lookup and the commit replaced by SQL in one `BEGIN IMMEDIATE` transaction. The counter, not `max(seq)`, gives the sequences.
- The historical read, start resolution, live registration, wake, close and lock order (lifecycle, database, subscribers) match the memory store's. I found no lock cycle.
- The seed rules match the row: `event_by_seq`, `wait_for_sequence`, at-least, `AfterSeq` below S, and `Now` and an empty `LatestN` starting after S. So do the reopen check and the refusal of a database with events and no counter row.
- Every item in `public-surface.txt` is in the approved rows, and `#[non_exhaustive]` is on `Error`, `OpenError` and `StartError`. rusqlite is the only new direct dependency, and only in `gotoes-sqlite`. `gotoes::query_rules` is unchanged.
- The ported test copies (`append/tests.rs`, `erasure/expired_tests.rs`, `lifecycle/tests.rs`) keep every test of the memory store's files; two are renamed. `tests/contracts.rs` runs the same ten kit suites as the memory store's.
