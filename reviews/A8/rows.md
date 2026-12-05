Commit: 69b3add4828c8c2b05818e3dbb3f6a81d79e7f91
Verdict: fail

Rows-first review (founder decision 24) of slice A8's proposed rows: `git diff 69b3add~1 69b3add -- MAPPING.md`, the section "Store and stream traits, and the clock (slice A8)" (`MAPPING.md:125-165`), the changed `HealthReporter` row (`MAPPING.md:114`) and the `StreamState`, `StreamPosition` row of slice A2 (`MAPPING.md:30`). Go reference: `/home/user/gotoes` at `d9c89c7`. No code exists; the gate was not run, as instructed. Line numbers below are of `MAPPING.md` at 69b3add.

## Findings

1. **`SnapshotEventBuilder` / `ConsistentSnapshotStore` (`MAPPING.md:155-156`): `FnOnce` cannot express Go's PostgreSQL store, which calls the builder up to five times.** `postgresstore/snapshot_append.go:20-24,33-44` retries the whole attempt, re-reading the snapshot and calling `build` again, when a gap marker takes the built event's sequence, at most `maxSequenceAttempts` (= 5, `postgresstore/sequence_taken.go:20`) times. A `B: FnOnce(...)` builder can be called once, so a Rust PostgreSQL store held to this row cannot do what Go's store does. The bound has to be `FnMut` (Go's builder is a plain func value that can be called more than once), and the row should say that a store may call it more than once, each time with a new snapshot.

2. **The builder row (`MAPPING.md:155`) says something that is not true.** The row says "The builder owns the snapshot's stream and drops it when it returns, so Go's rule that it consumes the stream before returning holds by construction." `Self::EventStream` is `Send + 'static` (row `MAPPING.md:137`). This means the builder, or the future it returns, can move the stream into a spawned task, or return it inside `E` or `P`, and keep reading it after the builder has returned. Go closes the stream after `build` returns (`postgresstore/snapshot_append.go:71-72`; `memorystore/snapshot_append.go:20-21`). After that close, `Next` returns `ErrStreamClosed` (`internal/stream/slice_stream.go:59-61`). Nothing in the Rust signature stops the stream from outliving the builder. Either change the claim to "the rule is kept as documentation", as the row already does for the other rule, or give the builder a stream it cannot keep. One way to do that is a borrowed stream (`&mut Self::EventStream`), but with an async builder that needs a higher-ranked bound, so weigh it against keeping the claim as documentation only.

3. **`EventStore.WaitForSequence` (`MAPPING.md:142`): the deadline claim contradicts Go, and the row leaves out a CLAUDE.md rule.** The row says "It has no deadline of its own, as Go's has none but its context's; the caller bounds it". Go's PostgreSQL store has its own 5-second deadline: `postgresstore/wait_for_sequence.go:9-13` (`waitForSequenceDeadline = 5 * time.Second`), returning `timeout waiting for sequence %d to become visible on %s` at line 52. Go's memory store does not wait at all: it returns `sequence %d not yet available` at once (`memorystore/store.go:151-161`). So the trait cannot promise "waits until visible, with no deadline of its own". The row should state what the trait guarantees (it returns `Ok` once the sequence is visible to queries, or an error). It should say that each store bounds its own wait, as Go's PostgreSQL store does with 5 s and as CLAUDE.md requires ("Every wait has a deadline"), and that dropping the future stops it earlier.

4. **`EventStore` (`MAPPING.md:137-138`): code that is generic over the store cannot read the sequence that `ErrEventAlreadyExists` and `ErrIdempotencyConflict` carry.** Row 138 says the existing sequence "is carried only by the store's error". The `StoreError` row (`MAPPING.md:81`) says a caller reads that data "from the concrete error". But the section's own design (`MAPPING.md:132`) makes callers generic (`S: EventStore`), and then there is no concrete error to read from. `type Error: StoreError + Send + Sync + 'static` gives `kind()` and `is_*()` only. Go's generic callers do read the sequence through the interface:
   - `workflows/append_result.go:30-34` (`exists.Sequence`, `conflict.Sequence`), which then calls `GetEventBySeq` on it;
   - `coordination/attempt_holder.go:51-56`;
   - both stores' snapshot appends (`postgresstore/snapshot_append.go:55-57`).

   As specified, `gotoes-workflows` and `gotoes-coordination` cannot be ported over a generic store. The trait's error bound needs an accessor that gives the stored event's sequence. For example, provided methods on `StoreError`, `fn existing_seq(&self) -> Option<Seq>` and `fn idempotency_conflict(&self) -> Option<(Seq, IdempotencyConflictReason)>`, or a required accessor. It needs its own row; it touches the `StoreError` row of slice I1.

5. **`EventStore.QueryEvents` (`MAPPING.md:140`): "as in Go, the stream is returned at once" is not true for Go's stores, and a non-async `query_events` moves work from the call to the first poll.**
   - Go's `QueryEvents` takes a context and does its work before it returns. The PostgreSQL store runs `resolveLatestSchemaBoundaries` against the database before it returns the historical stream (`postgresstore/store.go:208-211`).
   - The memory store copies the matching events under its lock at the call (`memorystore/store.go:108-127`), so an event appended after `QueryEvents` returns is not in a historical result.
   - Both resolve the time start at the call (`ResolveTimeStart(options, time.Now())`).

   A synchronous `fn query_events` can do the memory store's copy at the call, but it cannot do the PostgreSQL boundary query then. That query would run at the first poll, which changes which events a historical latest-of-schema query returns when appends happen between the call and the first poll. Either make it `fn query_events(...) -> impl Future<Output = Self::EventStream> + Send` (the refusal can still be the stream's first item), or record the moved instant as a difference from Go and send it to the founder. The row must not decide it silently.

6. **`ErrorBackoff` (`MAPPING.md:147`): `BackoffError<E>` is used but has no row (item 3).** The adapter's item is `Result<StreamEvent, BackoffError<E>>` and names `BackoffError::RetriesExceeded`, but no row gives the type's variants (presumably the passed-on `E` and `RetriesExceeded`), its `#[non_exhaustive]` status (decision 19: an error type), its derives, `Display`, `source()` or `StoreError` kind. Two points of behaviour also need stating:
   - Go replaces the error with `errors.New("max error retries exceeded")` (`internal/stream/channel.go:51-57`), dropping the original. The row must say whether `RetriesExceeded` holds the last error and what its text is.
   - Whether the passed-on variant is transparent (decision 43).

   Add the row.

7. **`ErrorBackoff` (`MAPPING.md:147`): "implements `Unpin`" and "`Debug`" are stated without bounds, and as stated they conflict with the store's stream type.**
   - The adapter holds a pending `C::Sleep`. For `SystemClock` that is `tokio::time::Sleep`, which is `!Unpin`. The adapter also holds `S`, and `EventStore::EventStream` is not bounded `Unpin` (row 137). An unconditional `Unpin` therefore means boxing the sleep and either boxing `S` or requiring `S: Unpin`. The second choice would stop a store's stream from being wrapped directly.
   - Likewise, `Debug` with no bound on `S`, `C` or `C::Sleep` needs a hand-written impl.
   - The row should state the bounds, or the boxing. Separately, consider bounding `type EventStream: ... + Unpin` on `EventStore`: `StreamExt::next()` and `ErrorBackoff` both then work on a store stream with no `pin!`. That is the usual shape of a returned stream type.

8. **`BackoffOptions` (`MAPPING.md:148`): reading a zero duration as zero is a difference from Go that decision 23 (b) does not give.**
   - Go reads a zero `InitialBackoff` or `MaxBackoff` as its default (`internal/stream/channel.go:20-26`).
   - Decision 23 (b) (`PLAN.md` section 10) says, for settings made inside the program, that the field's type cannot be zero ("the limit fields have types that cannot be zero"). It does not say that zero means zero.
   - The row picks a third behaviour. With `max_backoff` of zero, a persistent error is retried with no back-off at all, which is the tight loop Go's back-off is there to prevent (`internal/stream/stream.go:22-25`).

   Either give the two fields a type that cannot be zero, or keep Go's reading. Either way, say how the doubling saturates: Go computes `initial x 2^(n-1)` in `float64` and caps it with `math.Min` (`channel.go:61-66`), so an unlimited count never overflows. A `Duration` multiplication must saturate to `max_backoff`.

9. **`StreamPosition` (`MAPPING.md:152`): "every Go store sets the position of a delivered event to a sequence from 1" is false.** The PostgreSQL store's snapshot stream is `stream.NewSliceStream(snapshot)` (`postgresstore/snapshot_append.go:71`). That constructor leaves `IncludePosition` false (`internal/stream/slice_stream.go:31-39`), so every state it gives has `Position.Sequence == 0` (`slice_stream.go:73-75`). With `seq: Seq`, a Rust PostgreSQL snapshot stream must report a sequence where Go reports 0. This difference is not recorded. Record it, or make `seq` an `Option<Seq>` (decision 25: "Where Go uses 0 for 'no sequence', Rust uses `Option<Seq>`"), and correct the sentence.

10. **`StreamPosition` (`MAPPING.md:152`) and `EraseScopeError` (`MAPPING.md:160`) cite `TIDY.md` entries that do not exist.** At 69b3add, `TIDY.md` has no entry asking the founder about `StreamPosition.Timestamp` (searched for `StreamPosition` and `Timestamp`), and none planning the replacement of `gotoes-postgres`'s `EraseScopeError` (searched for `EraseScopeError` and "erase scope"). Add both entries with the slice, or reword the rows. This affects the truth of a statement only.

11. **`EraserStore` and erasure rows: the new rows conflict with existing rows the commit did not update (item 3).**
    - `MAPPING.md:359` still maps `gotoes.EraserStore` as "with the stores' erasure, phase E slice 7 and phase A slice 7 ... not yet mapped", while `MAPPING.md:158` now maps it to `gotoes::EraserStore` as proposed. One Go item has two rows with different statuses.
    - `MAPPING.md:346-347` and `:352` keep `gotoes-postgres`'s `validate_erase_scope(owner, namespace, aggregate_type, aggregate_id)` and `erase_aggregate_statement(table_name, owner, ...)` on four loose strings, although `EraseScope` now carries that rule.

    Update row 359 to point to the A8 section, and say in rows 346-347 and 352 what replaces them, or that they stay until named slices.

12. **`SnapshotError` (`MAPPING.md:157`): reporting kind `Other` for every builder error is a difference from Go that the row does not record (item 2).** Go returns the builder's error unchanged (`memorystore/snapshot_append.go:22-24`), so `errors.Is(err, gotoes.ErrStreamClosed)` and `gotoes.IsEventAlreadyExists(err)` see through anything the builder wrapped. The projection builder, for example, wraps errors it reads from the snapshot stream. Here `StoreError::kind()` on `SnapshotError::Build(_)` is always `Other`, and `is_stream_closed()` is false even when the builder returned the store's own `StreamClosed` error. Record it as a difference, or bound `E: StoreError` and pass its kind through.

13. **`Clock` (`MAPPING.md:161`) and `ErrorBackoff::new` (`MAPPING.md:147`): the clock is taken by value, and no row gives `Clock` for a shared clock (item 4, ownership).** A store holds one clock and hands it to the reader, to `ErrorBackoff` and to the stores' back-off. With no `impl<C: Clock + ?Sized> Clock for Arc<C>` (and for `&C`), every clock that is not `Copy`, such as a test clock that holds state, must implement `Clone` itself, and `ErrorBackoff<S, C>` must own its own copy. `SystemClock` is `Copy`, so it is not affected. State the blanket impls in the `Clock` row (the usual form for a service trait), or say why there are none.

## Observations, not findings

These are answers to the brief's questions.

- **Stream form.** `futures_core::Stream` as an associated type, with `Result<StreamEvent, Self::Error>` items and `None` for Go's `Done`, is the idiomatic form, and `futures-core` is the stable crate to depend on publicly. Subject to findings 5, 7 and 9.
- **`Send` futures.** `-> impl Future<...> + Send` in the trait (return-position `impl Trait` in traits, stable on toolchain 1.97, edition 2024), written as `async fn` in impls, is right. `EventStore: Send + Sync` is needed, because each future borrows `&self`.
- **Dyn compatibility.** Not making the store traits dyn-compatible is acceptable: generic methods over `P: Payload` already rule it out, and decision 4's associated error type does too. Keeping `HealthReporter` dyn-compatible with `Send + Sync` (row 114) answers idiom finding A-11 correctly.
- **Clock shape.** A trait with an associated `Sleep` future is the right shape, because `ErrorBackoff` must name the pending wait. "Dyn-compatible for a given `Sleep`" holds. Mapping `After`, `NewTimer` and `Timer` to the `Sleep` future, and leaving the mock out of library code, follow CLAUDE.md.
- **GetChannel's back-off as `ErrorBackoff`.** The rules and their order match `internal/stream/channel.go:31-90`: count; terminal check; retry limit; back-off before delivery; `CloseOnError` after delivery. This is subject to findings 6 to 8.
- **`EraseScope`.** A validated type is the idiomatic replacement for `ValidateEraseScope`. The order and texts match `internal/store/erase.go:8-21`, and both Go stores call it first (`memorystore/erase_aggregate.go:19`, `postgresstore/erase_aggregate.go:42`).
- **`EventBatch`.** It is the right answer to mixed payload types. Its fields are private, so decision 45's encoded-payload constructor can add to it later. That constructor is how the server will hand a batch to `add_event_batch`, which may be worth a sentence in row 143.
