Commit: d4ad068e3ee6cf696c5b722064f2bfc2038bb78d
Verdict: fail

Rows review of slice E3 (founder decision 24). It covers the section
"Historical reads, gap fill and the store traits (slice E3)" of `MAPPING.md`
and the rows that `git diff 6a5cd28 d4ad068 -- MAPPING.md` changes elsewhere.
The Go reference is `/home/user/gotoes` at d9c89c7. No code is built for
these rows, so `scripts/check` was not run. The uncommitted files in the
working tree were not reviewed.

## Findings

1. **Row `postgresHistoricalStream, stream.ErrorStream, stream.SliceStream`
   (`QueryStream`), and row `Store.QueryEvents for a live query`: an error
   ends the stream. This differs from Go, and the row describes Go wrongly.**
   - The row says Go's stream "returns the same error from every later
     `Next` (`orderedReader.failure`)". That holds only for a row that does
     not scan. `orderedReader.failure` is set only in `readMatching`
     (`postgresstore/ordered_reader.go:252-262`) and is returned from then on
     (`:225-231`).
   - Every other error is returned once, and the next `Next` tries the step
     again:
     - a failed query or `rows.Err` (`:246-249`, `:264-266`);
     - a failed advance or fill (`:203-208`);
     - a failed checkpoint (`:209-216`);
     - a failed start: `started` stays false (`:77-79`), so the at-least
       check, `SequenceNotCommitted` included, runs again.
   - Go keeps the outcome of the at-least wait so that "a Next retried after
     a later step of its start failed does not wait again"
     (`at_least_sequence.go:38-41`, review finding M4). Go's design expects
     the stream to be read after an error. `gotoes::ErrorBackoff` (slice A8)
     depends on this too: it backs off and polls again.
   - Go's refusals are `stream.ErrorStream`, which returns the same error
     from every `Next` (`internal/stream/error_stream.go:21-23`). These are
     the live refusal (`store.go:191-193`) and a failed latest-schema
     boundary (`store.go:208-211`). The live row's "one item ..., then its
     end" differs from this.
   - Which way a Rust stream goes after an error is an open founder question
     (`TIDY.md`, "2026-12-05, slice M2", item 1). The memory store follows
     Go until it is answered (`reviews/M2/rows.md`, finding 1). This row
     answers the question itself, the other way.
   - Change: follow Go.
     - A row that does not scan is yielded on every later poll.
     - Any other error is yielded once, and the next poll tries the failed
       step again, keeping what earlier steps settled.
     - A refusal, and a failed boundary read, are yielded on every poll.
     - Correct the description of Go, and leave the convention to TIDY M2
       item 1.

2. **Row `Store.AppendEventFromSnapshot`: the builder's stream carries
   positions. This contradicts slice A8's approved row and settles a founder
   question.**
   - The row gives "positions as a query's". Go hands the builder a
     `SliceStream` with no position (`postgresstore/snapshot_append.go:69-71`;
     `internal/stream/slice_stream.go`).
   - The row itself says Go's `SliceStream` has none.
   - Slice A8's `StreamPosition` row says that the PostgreSQL snapshot stream
     leaves Go's 0, "which is `None` here (decision 25)".
   - `TIDY.md`, "2026-12-05, slice A8", item 2, asks the founder whether the
     snapshot stream should carry positions.
   - Change: give `StreamState::default()` (no sequence, no timestamp), as
     Go does, until the founder decides.

3. **Row `Store.AppendEventFromSnapshot`: "appends the built event as
   `add_event` does" is not what Go does.**
   - Each of Go's attempts runs the append statement once, through
     `appendBatchStatement` with its notification
     (`snapshot_append.go:50-63`). The 5-attempt retry is `AddEvent`'s own
     loop (`append.go:44-55`), and the snapshot path does not use it.
   - If the row is built through `add_event`:
     - each attempt retries a taken sequence up to 5 times with the same
       built event, instead of reading and building again;
     - a run where every attempt fails gives `append failed: ...` and not
       `snapshot append failed: ...`.
   - Change: state that each attempt runs the append statement once, with
     its notification and its `Warning::NotifyFailed`, and does not use
     `add_event`'s retry.
   - Also name the variant of a failed read. Is `read snapshot events:
     <cause>` an `Error::Read`?

4. **Row `Store as gotoes.EventStore` (and the `ConsistentSnapshotStore`
   impl "with the bounds of `EventStore`'s impl"): the bounds `S: Clone` and
   `C: Clone` are a cost of the layout, not of the API (item 4, signature).**
   - The stream already shares the store's caches through an `Arc`.
   - If the source and the clock go into that `Arc` too, a store's inner
     state shared by its streams, the impls need only
     `S: ConnectionSource + 'static` and `C: Clock + 'static`. The memory
     store's impl needs only `C: Clock + 'static` (slice M2's row).
   - As written, "a `ConnectionSource` that is not `Clone` cannot read
     through the trait". That limit on the public trait impl can be avoided.
   - Change: one `Arc` for the shared state, and drop the `Clone` bounds and
     the `TIDY.md` note about them.

5. **Row `Store as gotoes.EventStore`: the public inherent `add_event` and
   `add_event_batch` of slice E2c stay beside the trait methods (items 3
   and 4).**
   - The same operation then has two public paths.
   - Slice M2 removed `MemoryStore`'s inherent methods when it implemented
     the traits, so that "a call on a `MemoryStore` and a call through the
     traits are the same call".
   - Here, the inherent methods are the only way a source that is not
     `Clone` can append (finding 4).
   - Change: make the inherent methods crate-private once the trait is
     implemented (with finding 4), and update the E2c rows. Otherwise state
     in the row why both stay public.

6. **Row `QueryStream`: no `#[must_use]` and no `FusedStream` (item 4,
   standard traits).**
   - The memory store's `QueryStream` has both (slice M2's row;
     `reviews/M2/rows.md`, finding 6).
   - Change: `#[must_use]` ("a stream does nothing unless it is polled").
   - Change: `FusedStream`, terminated once a historical stream has ended
     (after its last event, or at once for `Start::Now`), and never while it
     repeats a refusal (finding 1).

7. **Rows `Store.QueryEvents for a historical query` and `for a live
   query`: nothing says what the store does with a `Start` or `Delivery`
   variant it does not know (items 2 and 5).**
   - Both enums are `#[non_exhaustive]` in `gotoes`, so this crate's match
     needs a wildcard arm.
   - The memory store refuses such a variant with `Error::NotSupported`
     (kind `NotSupported`, Go's `ErrNotSupported` text). The E3 `Error`
     rows add no such variant.
   - Change: add `Error::NotSupported { operation: &'static str }` (kind
     `NotSupported`), as `gotoes_memorystore::Error` has, and state the
     refusal. It must not be read as another start.

8. **Rows `QueryStream`, `fillMissing ...`, `Store.WaitForSequence` and the
   test row for `context_error_test.go`: nothing says what a dropped read
   does with its statement and its connection, and two waits have no stated
   bound (items 1 and 5; `CLAUDE.md`, "Every wait has a deadline").**
   - **What Go does.** Go's `Close` and the end of a context cancel the read
     context (`stream_gate.go:27-31,103-110`), and lib/pq cancels the
     running statement.
   - **The waiting fill.**
     - The waiting fill is an `INSERT` that waits for an open transaction.
       It is "bounded only by ctx" (`contiguity.go:62-66`,
       `gap_fill.go:31-48`).
     - The row says that after a drop the statement runs to its end on the
       server "as with the persisted watermark's load". That comparison
       holds for a short read, but not for a write that waits on a lock.
     - Unless the connection is cancelled or discarded, deadpool takes the
       connection back while the statement is still in flight. The next
       caller's statements then queue behind the `INSERT` for as long as the
       transaction stays open.
   - **The `context_error` test row** says "the store reads again", but not
     on which connection or when.
   - **`WaitForSequence`.** The row says "after 5 s ... `Error::Read`". The
     deadline is checked only between checks (`wait_for_sequence.go:43-52`),
     so a check blocked on a lock waits past 5 s, bounded only by the
     caller.
   - Change, in the rows:
     - Say what a dropped read and a dropped fill do with their connection.
       Either apply slice E2c's cancel request and discard (decision 7) to
       the reader's statements, or record the gap for the founder with
       `TIDY.md`, "2026-12-05, slice E4", item 3, and "2026-12-05, slice
       E2b", item 4.
     - State, for the waiting fill, the refused-fill retry every 100 ms and
       each check of `wait_for_sequence`, that the only bound is the
       caller's (dropping the future or the stream, or
       `tokio::time::timeout`), as Go's is the context.

9. **Rows `Store as gotoes.EventStore`, `new dependencies` and `QueryStream`
   cite `TIDY.md`, "2026-12-05, slice E3". No such section exists at
   d4ad068 (item 7).**
   - The section is cited for:
     - the `Clone` bounds;
     - the ULID without Go's monotonic entropy;
     - the after-error convention ("recorded there").
   - At d4ad068, `TIDY.md` has no E3 section.
   - Change: add the entries with the rows, or drop the citations.

10. **Row `slog.Warn in warnFillRefusedOnce and warnCheckpointRefusedOnce`:
    the names `RefusedFill` and `RefusedCheckpoint` do not follow the
    crate's names for the same kind of record (item 4, names).**
    - The crate's existing records are `NotifyFailure` (in
      `Warning::NotifyFailed`) and `ReaderFailure`: the subject, then a noun
      for what happened.
    - Change: `FillRefusal` and `CheckpointRefusal`, in
      `Warning::FillRefused(FillRefusal)` and
      `Warning::CheckpointRefused(CheckpointRefusal)`.

11. **The section's opening paragraph: the persisted watermark's methods
    "keep their crate-private `now` argument, which their tests drive".**
    - `TIDY.md`, "2026-12-05, slice E2c", item 11, plans the opposite for
      the slice that adds the first caller: read the store's clock and have
      the tests set a clock.
    - An argument kept so that tests can drive it is close to the
      test-only seam `CLAUDE.md` rules out.
    - Change: follow item 11, or update item 11 with the reason it is not
      followed.

12. **Row `eventColumns, excludeInternalRows, ... (query_builder.go)`:
    `ReadQuery::batched(&self, &TableName, usize)` has no return type, and
    `ReadQuery`'s field types are not given.**
    - Both items are crate-private, but the row is the plan the code is
      checked against.
    - Change: give `-> (String, QueryArgs)` and the field types (for
      example `after: Option<Seq>`, `from_time: Option<OffsetDateTime>`,
      `latest_n: Option<NonZeroU32>`, `boundaries: Option<Vec<Option<Seq>>>`).

## Checked and consistent with Go

- `GetEventBySeq`: the query, the not-found text and the
  `get event by sequence:` wrap (`store.go:156-180`).
- `WaitForSequence`: the 10 ms first wait, the 5 s figure and the texts with
  `primary` (`wait_for_sequence.go`, `endpoints.go:187`). The deadline wording
  is in finding 8.
- The order in `QueryEvents`: live refusal, time start, at-least deferral,
  boundaries, `FromNow` (`store.go:183-218`); and `roundFromTime`.
- `refuseUncommitted` and `readSequenceBounds`, and the error texts and kinds
  of `EventNotFound`, `SequenceNotCommitted` and `StoreNotStarted`
  (`errors.go:123-168`, `internal/store/lifecycle.go:12`).
- The query text, the order of conditions and the `LatestN` sub-select
  (`query_builder.go`); the boundary query (`latest_schema.go`).
- The rule of `advanceWatermark` (`contiguity.go`); the fill statements, the
  `55P03` rule and the gap marker id (`gap_fill.go`).
- The refused-fill wait (100 ms, `livePollInterval`) and the two warnings'
  attributes and once-rules (`ordered_reader_refusals.go`,
  `ordered_reader_unfilled.go`).
- `ReadError` as an opaque struct, as `AppendError` is. The `#[non_exhaustive]`
  on the two warning records and on `Warning` (decision 19).
