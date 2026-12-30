Commit: 602ce2877f548b7b06669def4821a78887a19eb5
Verdict: pass

## Confirm pass (round 3) at 602ce28

Changes reviewed: `git diff b8aeba4 602ce28` (`sql.rs`, `stream.rs`, `open/tests.rs`, the new `open/tests/lock_tests.rs`, `TIDY.md` "2026-12-30, slice SQ1" items 13 and 14). Go `d9c89c7`; the behaviour reference is still the store contract and `gotoes-memorystore`. No public item, and no row of `MAPPING.md`, changed.

### Gate

`scripts/check full`, in a scratch worktree with its own target directory, `CARGO_BUILD_JOBS=2`: exit 0 on the first run. `3349 tests run: 3349 passed (3 slow)` in 25.7 s; format, structure, lints, doc tests, docs and dependencies passed. The worktree has been removed.

### Round-2 findings

A. Counter whose seed is above its highest sequence: fixed. `sql.rs:121-126` (the `seed > last` arm at line 124) refuses `Some(Counter { last, seed: Some(seed) })` with `seed > last` with `Storage` ("the sequence counter holds {last}, below its seed {seed}"). The check is in `counter`, so it applies at `open` (through `prepare`, `open.rs:193`, mapped to `OpenError::Storage`) whether or not a seed is asked for, and on every append through `highest`. The earlier arms catch `last < 0` and `seed < 1` first, so each case gets its own text. A database created without a seed (`seed` NULL, `last_seq` 0 or above) and one the store wrote with a seed (`last_seq` starts at the seed and only moves up, `insert_counter` and `MOVE_COUNTER`) are both still taken. The doc comment at `sql.rs:97-101` says what the code does. `open/tests.rs` `given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` now has the case `last_seq = 4` under seed 5, and runs every case with and without `seeded_after(5)`.

B. Doc of `QueryStream`'s `Debug::fmt`: fixed. `stream.rs:244-246` now lists the unresolved query's last failure, and "that it has ended", which matches `ended: true` at `stream.rs:254`.

### Checked in the changes and found sound

- `lock_tests.rs` moves the append-under-lock test unchanged and adds an open-under-lock test and a `PRAGMA busy_timeout` read of 0 for both constructors. They use `SqliteStore::database`, which library code already uses (`traits.rs`, `query.rs`, `erasure.rs`), so no test-only item was added. Each file test deletes its database.
- `TIDY.md` item 13 describes the fixes and tests as they are at this commit. Item 14 records for the founder the two behaviours no row states: the store's own text in `OpenError::Storage` for a counter it did not write (the row says `detail` is SQLite's message), and `StreamClosed` from an unresolved live query on a closed store. These are held for the founder, as the rules ask, and are not findings of this pass.

### New findings

None.

---


## Confirm pass (round 2) at b8aeba4

Changes reviewed: `git diff 6bc26f5 b8aeba4` (crate code, tests, `TIDY.md` "2026-12-30, slice SQ1" items 5 and 9 to 12, `public-surface.txt`). Go `d9c89c7`; the behaviour reference is still the store contract and `gotoes-memorystore`.

### Gate

`scripts/check full`, in a scratch worktree with its own target directory, `CARGO_BUILD_JOBS=2`: exit 0 on the first run. `3347 tests run: 3347 passed (3 slow)` in 26.1 s; format, structure, lints, doc tests, docs and dependencies passed. The worktree has been removed.

### Round-1 findings

1. Busy timeout: fixed. `open.rs:171-177` sets `busy_timeout(Duration::ZERO)` before `prepare`, and the comment says where the 5 s came from and why it is turned off. In rusqlite 0.44 this calls `sqlite3_busy_timeout(db, 0)`, which clears the busy handler (`busy.rs:24-32`, `inner_connection.rs:88-97`). `open/tests.rs` `given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once` checks for a refusal within 1 s. `TIDY.md` item 5 now states this.
2. Unresolved live stream after `close`: fixed. `stream.rs:173-179` turns a `Refused(StoreClosed)` from the query made again into `Refused(StreamClosed)`. `live_refusal` (`lifecycle.rs:96`) is the only source of `StoreClosed` on that path. An unresolved live query was made after `live_refusal` passed, so the store was started then, and `StoreClosed` can only mean it has been closed since. A historical query made again does not check the phase, so the mapping does not touch it. `poll_next` and the three `QueryStart` methods both go through `resolve`, and the `QueryStart` doc (`stream/start.rs:25-27`) already names `StreamClosed`. Tested by `storage_tests::given_an_unresolved_live_query_when_the_store_is_closed_then_the_stream_is_closed`.
3. Metadata that cannot be written as JSON: recorded for the founder in `TIDY.md` item 9, and a test pins the current behaviour. Not changed, as asked.
4. Empty agent: recorded for the founder in `TIDY.md` item 10. Not changed, as asked.
5. Unresolved `Debug` shape: recorded in `TIDY.md` item 6, and the `#[expect]` reason at `stream.rs:238-241` now names the unresolved shape. But the doc comment on the `fmt` method itself was not updated; see new finding B.
6. Counter values: the two cases are fixed. `sql.rs:100-121` refuses a `last_seq` below 0 and a seed below 1 with `Storage`; `prepare` maps that to `OpenError::Storage` at open. `given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` and the seed-of-1 test check them. A third counter state the store never writes is still accepted; see new finding A.
7. Names and comments: fixed. `lifecycle.rs:212` binds `_unreported`; `sql.rs:2-3` says "Nothing else in the library code names a table or a column; the tests do."

### New findings

A. **A counter whose seed is above its highest sequence is accepted, and the store then gives sequences at or below the seed.** The store writes `last_seq = seed` when it creates the counter (`sql.rs:124-131`, `insert_counter`) and only ever moves `last_seq` up (`MOVE_COUNTER`). So `seed > last_seq` is a row the store did not write. Neither `counter` (`sql.rs:100-121`) nor `check_seed` (`open.rs:204-215`) refuses it. Probe (a test added in the scratch worktree): open a file with `seeded_after(5)`, set `last_seq = 0` through a second `rusqlite::Connection`, and open it again with `seeded_after(5)`. The open succeeded, and `add_event_now` returned `Ok(Seq(1))`. The approved `seeded_after` row (`MAPPING.md` line 353) says "a store seeded after S gives S + 1 to its first event" and "no read returns an event at or below S", and the store now does neither. This is the same class as round-1 finding 6 (a database changed by hand, so low impact). The fix there added a rule for "a counter ... the store did not write" (`sql.rs:98-99`) that leaves this case out. Refusing `seed > last` in `counter` with `Storage` would close it.

B. **`stream.rs:243-244`: the doc comment on `QueryStream`'s `Debug::fmt` says it writes "a refusal, how many historical events are left, a live position, or nothing once it has ended".** The match below it also writes `unresolved` with the last failure (`stream.rs:249`). The round-1 fix corrected the `#[expect]` reason above it but left this comment. It says something the code does not do (review item 7). `TIDY.md` item 6 is the record for the founder about the row, not for this comment.

### Checked in the fixes and found sound

- No public item was added or changed. The only change to `public-surface.txt` is the `#[expect]` reason.
- `TIDY.md` items 9 to 12 describe the code and tests as they are at this commit. Go's `time.Time.MarshalJSON` refuses years outside 0 to 9999, as item 9 says.
- The new tests do not add test-only behaviour to library code. Each file test deletes its database when it ends.

---

# Round 1 report (at 6bc26f5), kept as written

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
