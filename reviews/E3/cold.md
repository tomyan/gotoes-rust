Commit: 0353d0bf57a559318dca0a22d01319d9b6418f5a
Verdict: fail

Cold review of slice E3 (`gotoes-postgres`: historical reads, gap fill, the
query SQL, `event_by_seq`, `wait_for_sequence`, the snapshot append, and
`EventStore` and `ConsistentSnapshotStore` on `PostgresStore`). I read
`git diff cf56590 0353d0b` (cf56590 is the merge base with origin/main),
the E3 rows in `MAPPING.md` (`git diff 6a5cd28 HEAD -- MAPPING.md`),
`TIDY.md` "2026-12-05, slice E3", `reviews/E3/rows.md`, and the Go files
the rows name at `/home/user/gotoes` d9c89c7 (`historical_stream.go`,
`ordered_reader.go`, `ordered_reader_refusals.go`,
`ordered_reader_unfilled.go`, `contiguity.go`, `gap_fill.go`,
`query_builder.go`, `latest_schema.go`, `event_scan.go`,
`wait_for_sequence.go`, `at_least_sequence.go`, `snapshot_append.go`,
`store.go`, `watermark_checkpoint.go`, `query_match.go`).

`scripts/check full` with `CARGO_BUILD_JOBS=4`: exit 0 (1705 tests run,
1705 passed, 0 skipped; the database tests ran against the run's cluster).

## Findings

1. **A row that does not scan, met as the first row of a batch, ends the
   stream with no error.** Rust `src/ordered_reader.rs:211-216` returns
   `Ok(events)` with `events` empty when the first row of the batch fails
   to scan. `next_batch` (`src/ordered_reader.rs:111-121`) treats that as
   "nothing below the watermark":
   - with `to_seq` reached, it returns `Ok(Vec::new())` at line 115-117;
   - otherwise it runs `advance()`, which returns `Advanced::Ended` when
     nothing above the watermark is visible (the usual case, since the bad
     row is at or below it), and line 118-120 returns `Ok(Vec::new())`.

   `QueryStream::first_of` (`src/query_stream.rs`, "none ends the stream")
   then yields `None` and the state is `Ended`. The failure kept in
   `self.failure` is never returned; `is_terminated()` becomes true. If
   something above the watermark is visible, an advance runs first, which
   can fill gaps or wait on a held sequence, before the failure is
   returned.

   Go returns the failure at once. `nextBatchBelow`
   (`ordered_reader.go:226-239`) loops after a `readMatching` that
   returned no events and no error. It returns `r.failure` on the next
   turn (`:228-229`) before `nextBatch` can stop or advance
   (`ordered_reader.go:189-220`). `readMatching` sets `r.failure` at
   `:259`.

   So a read whose first matching event (or 101st, 201st, and so on) does
   not scan returns fewer events and no error. This is a swallowed
   failure, and it contradicts the `QueryStream` row and doc ("a row that
   does not read is every item once the events before it have been
   given"). No test covers it (finding 2).

2. **The stream's error rules, which the rows review made the row's
   (rows review finding 1), have no test.**
   - No test reads a row that does not scan through a stream, checks that
     the events before it are given and then the error on every poll, or
     checks that `is_terminated` stays false.
   - No test checks that any other failure is given once and that the
     next poll reads again from where the read was.
   - `src/query_stream/tests.rs` covers only the refused stream and the
     snapshot's events. `src/database_tests/read_tests/` never polls a
     stream after an error: `rg "Some\(Err|expect_err"` finds only call
     results and whole-read failures.

   Finding 1 is how the first rule can break unseen. A scan failure can be
   made, for example a row with `created = 'infinity'`, which `PgTimestamp`
   refuses (`src/event_row.rs:278-283`).

3. **A connection the source does not give loses Go's text for every
   read.**
   - `PostgresStore::rows_in` (`src/store/read.rs:203-214`) adds the
     context only to `Failure::Statement`. `Failure::Connection` is written
     `take a connection: <cause>` (`src/error/read.rs:120`).
   - The fill (`src/store/contiguity.rs:320-326`) and the identity name
     read (`src/store/read.rs:344-356`) are written the same way.

   In Go, `database/sql` takes the connection inside
   `QueryContext`/`ExecContext`, so the failure carries each call's text:
   - `get event by sequence: %w` (`store.go:177`);
   - `failed to check sequence visibility: on primary: %w`
     (`wait_for_sequence.go:46,95`);
   - `read sequences above %d: %w` (`contiguity.go:206`);
   - `resolve latest schema boundary for branch %d: %w`
     (`latest_schema.go:43`);
   - `resolve LatestN start: %w` (`ordered_reader.go:175`);
   - `fill gap at sequence %d: %v` (`gap_fill.go:47,84`);
   - `read the highest sequence assigned on primary, ...`
     (`at_least_sequence.go:202`).

   The crate already follows Go's rule for the checkpoint insert
   (`src/persisted_watermark/error.rs:66-68`: "Go's `database/sql` takes
   the connection inside `ExecContext`, so its failure has the insert's
   text"). The `event_by_seq` row says "a failure is `Error::Read` with
   Go's text `get event by sequence: <cause>`", which is false for this
   failure.

4. **`#[expect(dead_code)]` reasons that no longer hold after this slice**
   (`src/lib.rs`).
   - `mod system` (`:167-174`, "used by the store, which later slices add;
     until then only its tests use it"): `gap_fill.rs` now uses
     `GapMarker` and `EncodeError`, and no item in `system.rs` is dead in
     the library build. I removed the attribute in a scratch copy:
     `cargo check -p gotoes-postgres --lib` gives no `dead_code` warning
     in `system.rs` at 0353d0b, against 5 at cf56590. The expectation is
     unfulfilled, and the gate does not report it.
   - `mod persisted_watermark` (`:125-132`, "used by the store's readers,
     slices E3 and E5; until then only its tests use it"): E3's readers
     now use it, and nothing in it is dead.
   - `mod filter_sql` (`:75-82`), `mod error_class` (`:66-73`) and
     `mod reader_problem` (`:146-153`) are now used by the store:
     `query_sql`, `gap_fill`/`ordered_reader` and `store/read.rs`
     (`Timestamp`). Their reason "until then only its tests use it" is
     false, though some items in each are still dead (`filters_condition`;
     `classify_reader_error` and others; `ReaderProblem` and others).
     These attributes should be removed, or narrowed to the dead items
     with a true reason.

5. **`wait_for_sequence` checks less often than Go when a check takes
   time, and its doc says otherwise.**
   - Go uses a `time.NewTicker(10 * time.Millisecond)`
     (`wait_for_sequence.go:30,37-41`): a check starts every 10 ms,
     however long the last one took.
   - Rust sleeps 10 ms after each check (`src/store/read.rs:365-366`), so
     the checks are a check's time plus 10 ms apart.
   - The impl doc (`src/store/traits.rs:56-57`, "looking every 10 ms"),
     the method doc (`src/store/read.rs:358`) and the row ("every 10 ms")
     state Go's cadence.

   Minor: on a local cluster a check takes well under 1 ms. Either match
   the ticker (for example `tokio::time::interval` with
   `MissedTickBehavior::Delay` on the store clock), or say "10 ms between
   checks" and record the difference.

6. **The at-least check runs again when a later step of the start fails.**
   Go keeps the outcome of `awaitAtLeast` (`atLeastOutcome`,
   `at_least_sequence.go:41-47`, "kept so a Next retried after a later step of
   its start failed does not wait again (review finding M4)"). After a
   success, `refuseUncommitted` is not run again. Rust's `start`
   (`src/ordered_reader/start.rs:256-274`) calls `refuse_uncommitted` on
   every attempt until `started`. So after a failed boundary read, LatestN
   read or watermark load, the next poll sends the bounds query again. If
   that query now fails, it returns a different error from Go's. Minor,
   but it differs from Go's outcome.

7. **Documentation that the slice made untrue (`src/store.rs`).**
   - Lines 37-40 and 88-91: "The store is not `Clone`: it keeps one cache
     of statement shapes and one copy of the names read from the table's
     catalogue, so share it by reference or in an `Arc`." Since this
     slice the caches are in `Arc<Shared>`, and the crate-private
     `handle()` makes a second store that shares them. That one copy is
     the reason the store is not `Clone` no longer holds. The statement
     that it is not `Clone` is still true; the reason given is not.
   - Line 2: the module is "as far as its append needs it". It now holds
     the state the readers and streams share.
   - Line 104: `listen_config` "until then only
     [`PostgresStore::with_clock`] moves it". `StoreParts::handle` now
     clones it for every stream.

## Checked and found consistent

- The SQL text (select, batched, `LatestN`, boundary, `event_by_seq`,
  visible sequences, fill, bounds, exists) against `query_builder.go`,
  `latest_schema.go`, `store.go`, `contiguity.go`, `gap_fill.go`,
  `at_least_sequence.go` and `wait_for_sequence.go`.
- The advance, `persistedBound`, the waiting and no-wait fills,
  `refusedFill`, the 100 ms wait at a refused fill, `recordIfAnchored` and
  the once-per-store warning. `startWatermark` on the primary.
  `roundFromTime` (a half up), and the order of `QueryEvents` (live
  refusal, time start, deferred boundaries for `at_least`, a failed
  boundary read as the stream's refusal, `FromNow`).
- The snapshot append: 5 attempts, one statement each, rebuild from a new
  read, Go's error texts, no positions on the builder's stream.
- `FusedStream::is_terminated` (the rows review's note), on the code: it
  is true only in `State::Ended`. That state is reached after a
  historical read's empty batch or after the last of the events already
  read (`Start::Now`, the snapshot). It is never true for a refused
  stream, or after an error that is not a scan failure. The scan failure
  is the exception in finding 1. The row still does not state when it is
  true, as the memory store's row does; worth adding with finding 1's fix.
- The public items in `public-surface.txt` match the approved rows.
  `Warning`, `FillRefusal` and `CheckpointRefusal` are `#[non_exhaustive]`.
  `ReadError` and `QueryStream` have private fields. `add_event` and
  `add_event_batch` are now crate-private. The new `#[expect(dead_code)]`
  on `cached_persisted_watermark` (slices E5/E6) and
  `observe_persisted_watermark` (phase G) have true reasons.
- The open points sent to the founder (`TIDY.md` E3 items 1 and 2: the
  `Clone` bounds, and dropped reads and the unbounded waits of a read)
  are recorded and are not settled in the code.
