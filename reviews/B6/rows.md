Commit: 55c2e95685313a0252508b64ff06313da9b02acd
Verdict: pass

Rows review of slice B6 (founder decision 24), confirm pass: `git diff 8ebbe7b 55c2e95` (`MAPPING.md`, and `TIDY.md` "2026-12-12, slice B6"). Go reference: gotoesdev/gotoes `d9c89c7`. No code was built, so `scripts/check` was not run. This pass checks the rows at 55c2e95 only; it does not review the uncommitted code in the working tree.

## Round 2, at 55c2e95: each round-1 finding

- **R1, closed.** The PostgreSQL row now says that for `LatestN(n)` the start is one below the first of the at most `n` latest matching events, `None` only when none match or that first event is sequence 1. That is Go's `startBeforeLatestN` (`ordered_reader.go:167-178`) and the current `store/read.rs:176-185`. The row now includes the `to_seq` lowering (`live_start.go:83-86`). It lists `Interval` as resolved to a time at the open, which Go's `internal/store/query_options.go:55-58` confirms.
- **R2, closed.** The memory row now gives Go's `cursorBeforeLatestN` exactly (`memorystore/store.go:238-253`): `None` when `n` or fewer match, or when the first is the first stored event; otherwise the sequence of the stored event just before it. The row keeps the reading position separate from the reported start, and the trait's rule holds with Go's cursor:
  - Every delivered event is above the cursor.
  - Every selected event above the cursor is delivered, since none of the `n` lies at or below it.
  
  The disagreement between the two Go stores is now stated in the section's preamble and goes to the founder as `TIDY.md` "2026-12-12, slice B6" item 1.
- **R3, closed.**
  - The 200 is now sent once the live query's future completes. `start_after` is awaited in the body with heartbeats meanwhile, as Go's `sse/handler.go:83-87` flushes the 200 before the first `Next`.
  - On PostgreSQL, `Now` and `AfterSeq` are given at once, with no wait for the reader, as Go fixes both at the open (`live_start.go:47-63`).
  - Heartbeats before the start frame, and `gotoes.error` in its place, go to the founder as TIDY B6 item 3.
  - I checked the item's statement that `gotoes-client` accepts both. In `crates/gotoes-client/src/stream/live.rs:71-80`, `Live::open` keeps reading while no `id` has been received, so a heartbeat comment is passed over. A first `gotoes.error` becomes the stream's pending first item.
- **R4, closed.** The server row now states that a start of `None` is `id: 0`, which a client sends on reconnect as `Last-Event-ID: 0`, a resume from the first event. TIDY B6 item 2 puts the cost to the founder.
- **R5, closed.**
  - The trait row gives the operation `the start of a stream that is not live`.
  - The rows widen the documentation of both stores' `Error::NotSupported`, and of the client's `UnsupportedReason`, `UnsupportedQuery` and `Error::NotSupported`, to "an operation the client cannot carry out".
  - The text is now attributed to `UnsupportedQuery`'s `Display`.
  - Remark, not a finding: the type keeps the name `UnsupportedQuery` though it now also covers asking for the start of a query's stream that is not live. That is still a request about a query, so the name is not false.
- **R6, closed.**
  - The trait row gives the order of errors: refusal, whatever the delivery; then closed or failed, as the next poll yields; then a failure resolving the start, retried; then not live.
  - "Every call that succeeds gives the same sequence" no longer conflicts with `StreamClosed`, which is now an error and not a changed answer.
  - The PostgreSQL row says what happens when the read in progress ended in an error before the start was resolved.
- **R7, closed.** The "Start frame." and "Response" paragraphs of B3's row now both say: the start frame is the first frame that is not a heartbeat; a failed `start_after`, or a start above `MAX_SEQUENCE`, is a `gotoes.error` in its place. The remaining sentence on "an error that is the stream's first item" no longer conflicts with them. The C3 bullet was already consistent.

## New checks at 55c2e95

- The changed generic bounds match the `Stream` impls of each store's `QueryStream`:
  - memory: `impl<C: Clock>`, as in `crates/gotoes-memorystore/src/stream.rs:77`;
  - PostgreSQL: `impl<C: Clock + 'static>`, as in `crates/gotoes-postgres/src/postgres_store/stream.rs:54`.
- A memory refused stream does not record its delivery (`Inner::Refused`), so the trait row's "whatever its delivery" is the rule it can keep.
- The TIDY B6 items' Go references are accurate. Go closes an unstarted store's connection after a flush with no data (`sse/handler.go:85`, `handler_unstarted_store_test.go`).

No finding changes behaviour, public API or the truth of a statement.

# Round 1, at 8ebbe7be1dfd155c30ab9637eae762382358d24d (history)

Verdict at 8ebbe7b: fail.

Rows review of slice B6 (founder decision 24), `git diff c776911 8ebbe7b`, `MAPPING.md` only: area A, "Where a live stream starts (slice B6)", and the rows repointed to it (A8's `gotoes.EventStore`, B3's stream route, C3's `GET /v1/events/stream`). Go reference: gotoesdev/gotoes `d9c89c7`. No code was built, so `scripts/check` was not run.

## Findings

### R1. PostgreSQL `LatestN`: "`None` when fewer match" is not what Go or the current Rust code does (item 1, item 7)

`MAPPING.md:209` (the PostgreSQL `LiveStart` row) says that for `LatestN(n)` the start is "one below the n-th latest matching event at or below the open bound, `None` when fewer match". Go's `startBeforeLatestN` (`postgresstore/ordered_reader.go:167-178`) runs `SELECT seq FROM (<latest-n query>) ORDER BY seq LIMIT 1` and returns `first - 1` whenever at least one event matches. It returns 0 only for `sql.ErrNoRows`, that is when no event matches. So when between 1 and n-1 events match, Go starts one below the first of them, not at 0. The current Rust code does the same as Go (`crates/gotoes-postgres/src/store/read.rs:176-185`, `first_seq(..).map_or(0, |first| first.get() - 1)`). The row therefore states a number that neither Go nor the code gives. That number is now the start frame a client sees. The rule should be: one below the first of the at most n latest matching events, and `None` when none match or that first event is sequence 1.

The same row leaves out two things:
- The bound is the lower of `to_seq` and the open bound, not the open bound alone (`live_start.go:83-86`; `crates/gotoes-postgres/src/ordered_reader/live.rs:14-16`, `lowered`).
- The list "for `Beginning`, `Time` and `LatestOfSchemaType`, `None`" does not include `Start::Interval`. That variant exists (`crates/gotoes/src/query_options.rs:54`), and the memory row lists it.

### R2. Memory `LatestN`: the row calls the value "Go's cursor" but gives other numbers. The two Go stores also disagree with each other (item 1, item 2)

`MAPPING.md:208` says "Go's cursor ... for `LatestN(n)`, one below the first of the last `n` events the query selects, `None` when it selects fewer than `n` or the first is sequence 1 (Go's previous stored event's sequence, which delivers the same events)". Go's `cursorBeforeLatestN` (`memorystore/store.go:238-253`) does two things differently:
- It returns 0 when `len(matching) <= n`, so it also returns 0 when exactly `n` events match. The row gives one below the first of them.
- It returns `s.events[first-1].Metadata.Seq`, the sequence of the previous stored event. The row gives `first.seq - 1`.

Both pairs of values deliver the same events. But Go never exposes the cursor, and this slice makes it public as the start frame, so the reported number is now behaviour. Two numbers that "deliver the same events" are no longer interchangeable. The row should either give Go's number or record the difference as one.

Underneath this, Go's two stores disagree. For the same data, the memory store's cursor is 0 when at most n match, and the PostgreSQL store's is `first - 1` whenever any event matches. Through the server, the start frame for the same `latest_n` query would differ by store. Where Go is inconsistent, choosing one rule is not the port's to decide (CLAUDE.md). The rows should state the difference between the stores and send it to the founder, as a `GO-FINDINGS.md` candidate. They should not settle it quietly in one direction per store.

### R3. On PostgreSQL the 200 waits for the start. Go sends the 200 and heartbeats while it waits (item 1, item 2)

The B6 server row (`MAPPING.md:212`) and the repointed B3 paragraph (`MAPPING.md:433`) await `start_after` before the 200. The PostgreSQL row (`MAPPING.md:209`) says `start_after` "waits, as the first poll does, for the shared reader to be ready", for every start. In Go the handler writes the 200 and flushes it before the stream's first `Next` (`sse/handler.go:83-87`, `writeFrame(.., nil, ..)`), then runs the heartbeat ticker while `Next` waits in `awaitReader` and `startLive` (`postgresstore/live_stream.go:69-74`).

So a stream opened while the PostgreSQL reader is still starting (an endpoint down at `Start`) behaves differently in Rust:
- It gets no status and no heartbeat until the reader is ready.
- If `max_connection_duration` passes first, it gets a 500.
- The client applies its retry deadline before the first frame (decision 63), so it gives up. Under Go, the same connection would have received the 200 and heartbeats.

This also changes the server as B3 built it. For `since_sequence` and `Last-Event-ID` (`AfterSeq`), B3 answered at once. For `Now`, the PostgreSQL query future did not wait for the reader. Go fixes both values at the open: `AfterSeq` names its own position, and `fixOpenBound` sets `openBound` in `QueryEvents` (`live_start.go:47-63`). So for these starts the answer does not need the wait at all.

The rows choose to wait for every start, and to hold the 200 behind that wait. Go does neither. They should say why, or send the question to the founder.

### R4. A start frame of `id: 0` makes a resume replay events the original stream did not select (item 2, item 7)

The rows give `None` (start frame `id: 0`) for `Time`, `Interval` and `LatestOfSchemaType` on both stores, as Go's cursors are. The client records the start frame's `id` as its last `id` (`crates/gotoes-client/src/stream/live.rs:205`). On a reconnect it sends that `id` as `Last-Event-ID` (`live.rs:153-157`), including 0. The server reads `Last-Event-ID: 0` as "a resume from the first event" and replaces the start selector (`MAPPING.md:433`, Request). So a `from_time`, `from_interval` or `from_latest_schema_type` stream that is cut before its first event frame resumes from sequence 1. It then delivers every matching event before the time or boundary, none of which the original selected.

Under B3 the start frame was one below the first event selected, and the inexact resume of `TIDY.md` "2026-12-05, slice B3" item 2 was limited to edge cases (several latest-schema filters, timestamps out of sequence order). Go has no start frame, so a Go client in this position reconnects with no `Last-Event-ID` and its original options.

Decision 77 says "as it is", but neither it nor the rows state this consequence for section 7's resume promise. The server row should state it, and the founder should see it before the slice is built.

### R5. `NotSupported` used for "not a live stream" changes the meaning of existing items, and the rows do not say how (item 3, item 7)

- **Memory and PostgreSQL stores.** The rows return `Error::NotSupported` from `start_after` on a historical or snapshot stream. The existing variants' documentation (`crates/gotoes-memorystore/src/error.rs:96-99`: "A query option this store does not know ... The operation is `this start` or `this delivery`"; `crates/gotoes-postgres/src/error.rs:77-79`) and their rows would become untrue. The rows give neither the operation text that `NotSupported` will carry, nor the change to those variants' rows. The client row does give its text.
- **Client.** `UnsupportedQuery` is "a query the protocol cannot carry, refused before anything is sent" (`crates/gotoes-client/src/unsupported_query.rs:33-36`). `Error::NotSupported` is "A query the protocol cannot carry, so it was not sent" (`crates/gotoes-client/src/error.rs:43-44`). `UnsupportedReason` is "What makes a query one the protocol cannot carry" (`unsupported_query.rs:10`). `NotLive` is none of these: the historical query was carried and answered. Adding the variant without changing those three descriptions and their rows (`MAPPING.md:1139` and the `Error` row) makes them false. The other choice is a reason that is not about a query.
- **Client wording.** The row gives a "Display" for `UnsupportedReason::NotLive`, but `UnsupportedReason` has no `Display`. The text comes from `UnsupportedQuery`'s `Display`, through `operation` (`unsupported_query.rs:79-93`). The row should give the operation (`the start of a stream that is not live`) and say that this text is `UnsupportedQuery`'s.

### R6. The rows contradict each other on repeated calls and on the order of refusals (item 7)

- **After a close.** The trait row says "Every call gives the same answer once one has succeeded" and "a stream that has delivered events still reports where it started". The memory row says `start_after` gives "`Error::StreamClosed` once the store has closed the stream", with no condition. Both cannot hold for a memory stream whose start was already reported and which the store then closes.
- **A refused historical stream.** The rows do not say whether it gives its refusal or `NotSupported`. Both rules apply to it.
- **A read in progress that fails.** The PostgreSQL row says "A call while a poll's read is in progress completes that read first and keeps its item for the next poll". It does not say what `start_after` returns when that item is an error.

### R7. The repointed B3 row still says the start frame is always first (item 7)

The B6 row (`MAPPING.md:212`) and the new sentence in B3's "Start frame." paragraph say that when `start_after` fails, `gotoes.error` is the first frame and no start frame is sent. B3's **Response** paragraph in the same row is unchanged. It still says "The start frame `id: N` is the first frame", and it describes an error that is the stream's first item, "such as `store_not_started`", as following that frame. After B6 that case is exactly the `start_after` failure that has no start frame before it. The row now contradicts itself, so the Response paragraph needs the same change.

## Checked and not a finding

- `gotoes::LiveStart` as a trait beside `EventStore`, `fn start_after(&mut self) -> impl Future<Output = Result<Option<Seq>, Self::Error>> + Send`. `Option<Seq>` means "before the first sequence", with no sentinel 0. There is no stutter. The row justifies `&mut self` rather than `Pin`. "Not dyn-compatible" matches `EventStore`.
- Bounding the stream type by `LiveStart<Error = Self::Error>` follows from decision 48: a single associated stream type cannot tell live from historical at the type level. A runtime `NotSupported` for a stream that is not live is consistent with that. The unbounded `type Error;` is usable through that equality, because `EventStore::Error: StoreError`.
- Coverage: every non-test `EventStore` implementation is covered by a row: `MemoryStore`, `PostgresStore` (`QueryStream<C>`; `Store<S, C>` and its `StoreStream` are crate-private), and `Client`.
- Memory `Now` = the highest sequence assigned (`memorystore/from_now.go:18`, `nextSeq-1`). `AfterSeq(s)` = `s` (`store.go:230-231`). `LatestOfSchemaType` = 0 (`createLatestSchemaLiveStream`).
- PostgreSQL `Now` = the open bound (`live_start.go:48-63`, `:77-80`). `AfterSeq` = `s` and the others 0 (`ordered_reader.go:157-165`).
- The client row's behaviour for a first frame that is an event frame is consistent with the section 7 client row (`MAPPING.md:1134`).
- The unfiltered start for every caller, the removal of the historical reads and of C3's reads through the filter/map, and the resolution of TIDY B3 item 1, C3 item 5 (start-frame part), E9 item 1 and H3 item 1 follow decision 77.
- Go's `handler_unstarted_store_test.go` closes such a connection after the 200. The B6 row's 200 followed by `gotoes.error` and the end is compatible with that.
