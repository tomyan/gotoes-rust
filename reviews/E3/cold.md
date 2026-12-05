Commit: f27d751c119625d5b4571bf9d7026122b1824db1
Verdict: fail

Confirm pass of slice E3 at f27d751. I read `git diff 0353d0b f27d751`
for `crates/gotoes-postgres`, `MAPPING.md`'s E3 section and `TIDY.md`'s E3
and B1 entries. The rest of the diff is main's, merged at 1372901 (slice
B1).

`scripts/check full` (`CARGO_BUILD_JOBS=4`): exit 0, with 1844 tests run,
1844 passed and 0 skipped (the database tests ran).

## Round 1 findings (0353d0b), checked at f27d751

1. **Resolved.** A first row that does not scan returned no error.
   `next_batch_below` (`src/ordered_reader.rs:212-219`) now returns the
   failure at once when no event came before the row, and keeps it for
   every later poll, as Go's `nextBatchBelow` loop does.
2. **Resolved.** The stream's error rules had no test.
   `read_tests/stream_error_tests.rs` adds three tests:
   - the events before the row, then the error on two polls;
   - a first row that does not read, with its error on two polls;
   - a failure given once, after which the next poll reads again and the
     stream ends.
3. **Resolved in part.** A missing connection lost Go's text.
   - `ReadError::connection` now takes the call's text: `rows_in`
     (`src/store/read.rs:51-69`), the fill
     (`src/store/contiguity.rs:163-165`) and the identity read
     (`src/store/read.rs:199-206`) each pass theirs.
   - The new cause text has a defect: see finding 1 below.
4. **Resolved.** Some `#[expect(dead_code)]` reasons were false.
   - The expectations on `system`, `persisted_watermark`, `go_json_string`
     and `go_time` are removed.
   - The rest now say "some of its items are used only by its tests until
     later slices use them". That holds for each: at 0353d0b, removing
     them in a scratch copy left dead items in each of those modules, and
     the library code is unchanged in that respect since.
5. **Resolved.** The `wait_for_sequence` cadence.
   - The impl and method docs now say "waiting 10 ms before each look".
   - The row states the difference from Go's ticker, and `TIDY.md` E3
     item 8 records it.
6. **Resolved.** The at-least check ran again. `refuse_uncommitted`
   (`src/ordered_reader/start.rs:42-54`) clears `selection.at_least` once
   the check passes, so it is not made again, as Go keeps
   `atLeastOutcome`. `at_least` has no other reader.
7. **Resolved.** The `src/store.rs` docs: the module doc, the two
   `PostgresStore` docs and the `listen_config` field doc now say what
   the code does.

Note: the rows review asked when `is_terminated` is true. The
`QueryStream` row now states it, and the code matches.

New since round 1, and consistent with its row and with
`gotoes_memorystore::Error`:
- `Error::conflict_reason` and `Error::batch_position`
  (`src/error.rs:208-225`);
- `AppendError::batch_position` (`src/error/append.rs:46-52`).

Also checked: the from-time parameter is now sent in UTC
(`src/query_sql.rs:90-98`, Go's `FromTime.UTC()`).

## Findings

1. **A missing connection from the default source writes its cause
   twice.** `ReadError`'s `Display` now writes a `Connection` failure's
   cause with `chain_text` (`src/error/read.rs:109-120,137-139`). That
   writes the error's own text, then the text of each `source()` in turn.

   The default source's error is `deadpool::managed::PoolError` (0.13.1,
   `src/managed/errors.rs:96-123`). `PoolError::Backend(e)` already
   writes `e` in its own text ("Error occurred while creating a new
   object: {e}") and also returns `e` from `source()`.
   `PoolError::PostCreateHook(e)` does the same. So with the server down,
   `event_by_seq` writes:

   `get event by sequence: Error occurred while creating a new object:
   error connecting to server: error connecting to server: <io error>`

   The `tokio_postgres::Error` text appears twice. Go's text has each
   cause once (`get event by sequence: %w`, `store.go:177`). The text
   under `Failure::Connection` is therefore not "the text of the call
   that needed it" followed by the cause, as the `event_by_seq` row now
   says.

   No test makes the source fail: `rg` over `src/database_tests/read_tests/`
   finds no assertion on a connection failure's text. So the defect is
   not caught.

   Fix: write the cause once, for example the source's error as it is,
   or a chain that skips a cause whose text the error before it already
   holds. Then add a test with a source that refuses, for example a pool
   on a closed port or a `ConnectionSource` that returns an error with a
   cause, asserting the whole text.

   (`Scan` gains `chain_text` too. That is right there: a
   `tokio_postgres::Error`'s text does not include its cause, and
   `stream_error_tests.rs` relies on the cause being written.)
