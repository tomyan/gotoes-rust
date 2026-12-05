Commit: 1d5ead0705930da614a39dd364e97a8a70e33b8d
Verdict: fail

Confirm pass of the rows-first review (founder decision 24) of slice A8. The rows are at 1d5ead0; the first round reviewed 69b3add4828c8c2b05818e3dbb3f6a81d79e7f91 (report committed at f73f537). Changes checked: `git diff 69b3add 1d5ead0 -- MAPPING.md TIDY.md`, including the new `TIDY.md` section "2026-12-05, slice A8". Go reference: `/home/user/gotoes` at `d9c89c7`. No code exists, so the gate was not run. Line numbers are of `MAPPING.md` at 1d5ead0.

## Earlier findings

1. **Builder called more than once.** Resolved. Row 155 now uses `B: FnMut(Self::EventStream) -> F` and cites the PostgreSQL store's retry of up to 5 attempts (`postgresstore/snapshot_append.go:20-44`).
2. **"Holds by construction".** Resolved. Row 155 now keeps both of Go's rules as documentation and says why a type cannot hold them.
3. **`wait_for_sequence` deadline.** Resolved. Row 142 now says each store states its own deadline: Go's PostgreSQL store waits at most 5 s (`wait_for_sequence.go:9-13`) and Go's memory store refuses at once (`memorystore/store.go:151-161`). `TIDY.md` A8 item 8 plans the per-store documentation.
4. **Sequence of a duplicate for code generic over a store.** Resolved. The `StoreError` row (`MAPPING.md:81`) gains the provided method `existing_seq(&self) -> Option<Seq>`, which gives `None` where Go's `Sequence` is 0. That case is real: within one batch, a repeated key gives `Sequence: 0` (`internal/testutil/seq_ref_encoding_contract.go:230-272`). `TIDY.md` A8 item 5 sends it to the founder with decision 4.
5. **`query_events` returned at once.** Resolved in the signature: row 140 now returns `impl Future<Output = Self::EventStream> + Send`. The new note has a statement that is not true; see new finding N1.
6. **`BackoffError<E>` had no row.** Resolved (row 150):
   - variants `Stream(E)` and `RetriesExceeded`;
   - `#[non_exhaustive]`;
   - `Stream` transparent, per decision 43;
   - `RetriesExceeded` has Go's text, `max error retries exceeded`, and drops the error it replaces, as Go does (`internal/stream/channel.go:51-57`).
7. **`Unpin` and `Debug` without bounds.** Resolved. Row 147 now says the wrapped stream and the pending sleep are held as `Pin<Box<_>>`, so the adapter is `Unpin` whatever `S` and `C::Sleep` are. `Debug` shows the options and the error count and needs no bound. `Send` holds when `S`, `C` and `E` are `Send`; `C::Sleep` is already `Send` by the bound on `Clock`.
8. **Zero back-off.** Resolved. Row 148 now has private fields, and `with_initial_backoff` and `with_max_backoff` return `Result<Self, ZeroBackoff>`. Row 147 states that the doubling saturates. The difference from Go goes to the founder in `TIDY.md` A8 item 4. Two new findings on these rows: N2 and N3.
9. **`StreamPosition` on a snapshot stream.** Resolved. Row 152 now has `seq: Option<Seq>` and cites `snapshot_append.go:71` and `slice_stream.go:31-39,73-75`. `StreamState` (row 151) gains `Default` and `with_position` and drops `new`; this is consistent, since a default position now exists. `TIDY.md` A8 item 2 asks Go.
10. **`TIDY.md` entries that did not exist.** Resolved. `TIDY.md` A8 item 1 holds the timestamp question and item 6 plans the replacement of `gotoes-postgres`'s `EraseScopeError`.
11. **Conflicting erasure rows.** Resolved:
    - row 359 now names "implemented by the PostgreSQL store" and points to the A8 section;
    - row 346 states its replacement.

    Row 352 (`erase_aggregate_statement` on four loose strings) is unchanged, but `TIDY.md` A8 item 6 names it, and row 346 says the statement will take `&EraseScope`. That is enough.
12. **Builder error kind.** Resolved. Row 157 records that `Build` has kind `Other`, a difference from Go, in `TIDY.md` A8 item 3.
13. **Clock taken by value.** Resolved. Row 161 now implements `Clock` for `&C` and `Arc<C>` where `C: Clock + ?Sized`. `Send + Sync` follows from `Clock`'s supertraits.

## New findings

**N1. Row 140 (`EventStore.QueryEvents`): "the events a query sees are fixed when it is called, not when it is first read" is not true of Go's PostgreSQL store.**

Go's PostgreSQL historical stream reads its rows in batches at each `Next`. In `postgresstore/historical_stream.go:36-46`, `next` calls `fetchNextBatch` when its batch is empty, and `createHistoricalStream` (`postgresstore/store.go:245-254`) reads no row.

What Go does fix at the call:
- the memory store's copy of the matching events (`memorystore/store.go:108-127`);
- the PostgreSQL store's latest-of-schema boundaries (`postgresstore/store.go:208-211`);
- the PostgreSQL live stream's open bound (`fixOpenBound`, `postgresstore/store.go:274`);
- in both stores, the time start (`ResolveTimeStart` with `time.Now()`).

These still justify making the method async. Reword the note to name what is fixed when the future completes, and leave out "the events a query sees". `TIDY.md` A8 item 9 ("reads the database before it returns a historical stream") is accurate and needs no change.

**N2. Row 148 (`stream.ChannelOptions`, `BackoffOptions`) has no Status cell.**

The row has four `|` separators where every other row of the table has five; it ends after the Notes cell (`... every wait is then the maximum. |`). Its "proposed" was lost in the edit. This matters to the approval process: a public row with no status cannot be approved or checked against. Restore `| proposed |`.

**N3. Row 149 (`gotoes::ZeroBackoff`) is an error type and exhaustive, and the reason the row gives is not one decision 19 accepts.**

Decision 19 (`PLAN.md` section 10) puts `#[non_exhaustive]` on every public error type by default. Its exceptions are a closed set or a plain value type, with the reason stated in the row. The row's reason, "a unit struct, which holds nothing to add to", describes the type today; it does not show that the type is closed. The error could later name the setting that was refused (initial or maximum), and an exhaustive unit struct can be built and matched as `ZeroBackoff` by callers, so adding a field would break them.

The workspace already has the same case decided the other way. `gotoes_server::ZeroDurationError` (`MAPPING.md:261`) is a `#[non_exhaustive]` unit struct with the same purpose, the refusal of a zero `Duration`. Make `ZeroBackoff` `#[non_exhaustive]` to match, and drop the "Exhaustive" sentence.

## Observations, not findings

- Row 148's fallible setters (`-> Result<Self, ZeroBackoff>`) on a `Copy` options type with private fields are an acceptable shape. `gotoes_server` takes a validated `NonZeroDuration` instead. If that type ever moves into `gotoes`, the two setters could take it and become infallible; that is for whoever unifies them, not this slice.
- The section's "Async methods" paragraph (`MAPPING.md:130`) describes outputs as `Result<T, Self::Error>`. `query_events` now returns a future whose output is the stream itself. Row 140 states this exactly, so the paragraph's shorthand does not contradict it.
