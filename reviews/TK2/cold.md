Commit: f068323d69ac1347a3752cfd86d7aa7471e60099
Verdict: fail

Cold review of slice TK2 (founder decision 73; finding 128), branch `slice-TK2`, base b761659 (origin/main). Go reference: `gotoesdev/gotoes` d9c89c7. Rows: `MAPPING.md`, end of Area T, "The all-stores suite and the next item within a deadline (slice TK2)". The rows review (`reviews/TK2/rows.md`, pass at a40e4cb) was read; its two notes for the code are checked below.

`scripts/check full` at f068323: exit 0 (2575 tests passed, the PostgreSQL setup ran, doc tests, docs and dependencies passed). HEAD was f068323 before and after the run.

## Findings

### 1. A comment says the suite runs no writer beside its reader. It does.

`crates/gotoes-testkit/tests/memory_store.rs:40-41`, added by this slice:

    // The suite of Go's tests of every store needs no second thread: no case
    // runs a writer beside its reader.

This is false. `TestStreaming` (`crates/gotoes-testkit/src/contract/all_stores.rs:197-219`) spawns `write_streamed` with `tokio::spawn` at `:205` and reads the live stream beside it at `:207`. That is Go's goroutine (`internal/testutil/eventstore_test.go:247-268`), and it is the change the rows review required (finding 1 there). The suite passes on `current_thread` because the spawned writer runs while the reader awaits, which is what the doc comment of `assert_all_stores` (`all_stores.rs:45-47`) and the `MAPPING.md` row ("Runs on either flavour of the Tokio runtime: the writer task runs while the reader awaits") both say. The rows review's closing note asked the cold review to check for exactly this wording ("the doc comment there that once said 'no case runs a writer beside its reader'"). It is gone from `all_stores.rs`, but this slice wrote it again into the test that calls the suite on one thread.

Fix: say what the test shows, for example that the suite runs on a current-thread runtime because `TestStreaming`'s spawned writer runs while the reader awaits.

### 2. A copy of "the next item within a deadline" in `gotoes-memorystore` is neither replaced nor listed as left, so two statements are untrue.

`crates/gotoes-memorystore/src/traits/tests.rs:95-97` (unchanged since b761659):

    let item = tokio::time::timeout(DEADLINE, events.next())
        .await
        .expect("in time");

`events` is an `ErrorBackoff<QueryStream, SystemClock>` (`:69-78`), a `Stream + Unpin`. The read fails when nothing comes within `DEADLINE`, so it means the same as `next_within(&mut events, DEADLINE)`. This is the same inline form the slice replaced in `gotoes-postgres` (for example `read_tests/contract_tests.rs`, `seam_tests.rs`, `selection_tests.rs`). The read is not replaced, and it is not among the copies left in `TIDY.md` "2026-12-10, slice TK2" item 3. That makes these untrue:
- the `MAPPING.md` `next_within` row: "Replaces the copies of 'the next item of a stream within a deadline' in the tests of `gotoes-memorystore`, ...";
- `TIDY.md:998` (finding 128 entry 6, "**Done**"): "`next_within` ... replace the copies whose meaning is the same (`TIDY.md` '2026-12-10, slice TK2' lists those left)".

A smaller case has the same meaning: `crates/gotoes-client/tests/client/query.rs:310-312`, `tokio::time::timeout(Duration::from_secs(1), next_item(&mut stream)).await.expect(...)`, wraps the client's `next_item`, which now calls `next_within` with 5 s, in a second, shorter deadline. That is `next_within(&mut stream, Duration::from_secs(1))`.

Fix: replace these copies, or list them under item 3 with the reason they stay.

## Checked and found sound

- **Public surface.** It is `assert_all_stores<F: StoreFactory>(factory: &F)` (an `async fn`), `next_within<S: Stream + Unpin + ?Sized>(&mut S, Duration) -> NextWithin<'_, S>` with `#[track_caller]`, and `NextWithin<'a, S: ?Sized>`. `NextWithin` has private fields, `#[must_use = "futures do nothing unless awaited"]`, `Future<Output = Option<S::Item>>`, an automatic `Unpin` (all its fields are `Unpin`), and a `Debug` that shows `within` and `caller` and needs no `S: Debug`. All of this matches the rows, and `public-items.txt` and `public-surface.txt` match the code. No item is outside the rows. The dependency row is true: `futures-core`, and `tokio` with `rt` and `time`, are already in `crates/gotoes-testkit/Cargo.toml`.
- **`next_within` behaviour** (`crates/gotoes-testkit/src/next_within.rs:75-95`). It polls the stream first and makes the `Sleep` at the first poll, so `within` counts from the first poll as the row says. It panics with `within` and `Location::caller()` (file:line:column). It returns `None` at the stream's end. The tests in `next_within/tests.rs` cover a ready item, the end, a late item, the panic message, the caller's line, and `Debug`.
- **`assert_all_stores` against Go.**
  - `TestAddEvent`: rising sequences.
  - `TestIdempotency`: success with the first sequence, or `EventAlreadyExists` with `seq` and `existing_seq()` equal to the first. Go checks `eventErr.Sequence` and `seq2`.
  - `TestQueryEvents`: five IDs in order, each in namespace `query-test`.
  - `TestQueryWithFilters`: three events, each of type `order`.
  - `TestWaitForSequence`: Go `:217-229`. The 2 s on the first wait and the 100 ms on the wait for `seq + 1000` are in the row. `kept!(waits_wait_for_the_sequence_1000_later ...)` shows the case waits on exactly `+1000`.
  - `TestStreaming`: Go `:233-297`.
  - `TestExample_NewStyle`: an event with no ID, schema `example_event_v1`.
  
  Payload schema types and IDs match Go.
- **The rows review's note on order** (`all_stores.rs:204-216`). The reading ends first: three reads, a stream error, the stream's end, or one 2 s deadline set by `timeout_at` from the start of the reading. Then the writer is joined within 2 s. Then a panic of the writer, then its refusal with its cause (`append stream-event-N: ...`, Go's wording), then the stream error, then the comparison. `streamed_reports_a_refused_append_with_its_cause` covers the order of the refusal. Rust's stream yields only events, each with `Seq >= 1`, so Go's `Seq > 0` filter has nothing to drop.
- **The failure names.** Each case is named by its Go test (`all_stores_runs_each_case`).
- **Library code outside the kit.** None changed: every other file in the diff is a test file (`*_tests.rs`, `tests.rs`, `tests/`). The renamed `gotoes-postgres` `next_if_within` keeps its meaning, and the copies changed to `gotoes_testkit::next_within` keep theirs. Their old `.expect("in time")` becomes the panic of `next_within`.
- **Commit 1b9bb8e.** Its `Cargo.lock` diff is identical to 8e750e3's.
- No new `#[expect]` or `#[allow]`.
