Commit: 5206b5cbdaa89dbff1f44f454cd000acd538e286
Verdict: fail

Rows-first review (founder decision 24) of slice M2's proposed rows in
`MAPPING.md`: the M1 rows marked "Reshaped by slice M2" and the section "The
live half and the store traits (slice M2)". Base e162f16. Go reference
`/home/user/gotoes` at d9c89c7. No code exists yet, so `scripts/check` was not
run for this review. Checked against slice A8's rows and
`crates/gotoes/src/store.rs` and `clock.rs`.

Findings 1 to 5 change behaviour or the truth of a statement, and decide the
verdict. Findings 6 to 9 are about API and wording, and are lower.

## 1. A refusal, and `StreamClosed`, are yielded once and then the stream ends; in Go they repeat (behaviour differs from Go; Go's behaviour is replaced, not reported)

Row of `QueryStream` (MAPPING.md, slice M2 section, the `deliveringStream` row),
and the live row ("Refused, as the stream's only item"), and the reshaped
`QueryEvents` row ("A refusal is the stream's only item").

Go: `internal/stream/error_stream.go`, `ErrorStream.Next` returns `s.err` on
every call and never sets `Done`. The memory store returns it for every
refusal (`memorystore/store.go:84,91,107`, `lifecycle.go:136`). A closed live
stream also returns `stream.ErrStreamClosed` on every later `Next`
(`memorystore/live_stream.go`, `ended` and `stopped`), and never `Done`.

The row has the Rust stream yield the error once and then `None`. It gives
slice A8's row as the reason ("leaves to each store whether a stream yields
more after an error"). A8's row leaves the trait open. It does not settle what
this store does, and Go does settle that for the memory store. CLAUDE.md says
that where Go is left open or looks wrong, the port stops and reports it. This
is not recorded in `TIDY.md`; a search for `ErrorStream` or "after an error"
finds nothing.

A caller can see the difference through `gotoes::ErrorBackoff`, Go's channel.
In Go, a refused live query read through `GetChannelWithOptions` with
`MaxErrorRetries: n` gives `n` refusals, each after a back-off, and then
`max error retries exceeded`. Under this row, Rust gives one refusal and then
the end. A `StoreNotStarted` refusal is not terminal in Go's `isTerminalError`
(`internal/stream/channel.go:98`), so a Go consumer retries it.

Ending the stream may well be the better Rust shape (a fused stream). It is
still a change of behaviour, so it goes to the founder with the options. It
should not be written into the row as settled.

## 2. "Each future completes the first time it is polled" is false for `append_event_from_snapshot`

- The `MemoryStore` row says "Their futures do not wait on anything but the
  lock ... so each future completes the first time it is polled".
- The trait-impl row says "Each method is written `async fn`; none awaits, so
  each future completes the first time it is polled".
- The `AppendEventFromSnapshot` row says the store "calls the builder once
  with a historical `QueryStream` over the copy and awaits it".

The builder is the caller's future, bounded by `F: Future + Send`
(`crates/gotoes/src/store.rs:132-141`). It can be pending, so this method's
future does await and can take many polls. The two general statements need
to exclude it, and the `MemoryStore` row's list ("no call into the caller's
code but a payload's `Serialize`") needs to name the builder, which runs
outside the lock.

## 3. The `close` row: "close before start does nothing more" is misleading, and the wait it adds has no stated deadline

Row of `Store.Close`.

(a) Go's `Close` on an unstarted store moves the lifecycle to closed
(`internal/store/lifecycle.go:112-138`). After it, live reads are refused with
`ErrStoreClosed` and `Start` is refused with "store closed; a closed store
cannot be started". Go's contract tests this:
`internal/testutil/store_lifecycle_cases.go:150-155`, "Given an unstarted
store, when Close is called, then it returns nil and live reads report
ErrStoreClosed". The row groups "close before start" with a second `close`
under "does nothing more". A second `close` does nothing; a `close` before
`start` changes the state. The row should say what `close` before `start`
does: no loop to stop, no streams to end, and the store is closed.

(b) "`close` waits for it (a run in progress)": `close(&self)` is not
`async`, so this is a blocking wait. CLAUDE.md asks that every wait have a
deadline, with its source stated. The `MemoryStore` row gives that argument
for the lock: it is held only for work in memory. The `close` row should say
the same for this wait, or give its deadline.

## 4. The erasure loop's timing is not Go's ticker, and the row does not say which it is

Row of `Store.Start`: "every minute on the store's clock, the first a minute
after `start`".

Go: `internal/store/erase_expired.go:35-46`, `RunExpiredErasure` uses
`time.NewTicker(ExpiredErasureInterval)`. Runs are fixed-rate, measured from
`Start`, and "a run that outlasts the interval delays the next rather than
overlapping it" (a missed tick is dropped).

`gotoes::Clock` has only `sleep` (`crates/gotoes/src/clock.rs:39-53`), so a
loop built on it will most likely sleep one minute after each run ends. Then
the times drift by each run's duration, and a test that moves the clock sees
different instants from Go's. The row should state which rule applies. If it
is not Go's, the difference goes to the founder (item 2 of the review brief),
for example by sleeping until the next multiple of the interval after
`start`.

## 5. The erasure loop can stop without any report while the store says it is started and healthy

Row of `Store.Start`: "The loop is a task spawned on the Tokio runtime of the
caller (`tokio::runtime::Handle::try_current`) ...".

The task lives only as long as the caller's runtime. Take a store that
outlives the runtime it was started on: for example, `start` called inside a
short-lived runtime's `block_on`, or a test runtime that shuts down while
another holds the store. Its erasure stops, and nothing reports it:

- the store stays started;
- `close` finds no run to wait for;
- `Health` reports `Ok` (the `Store.Health` row);
- expired events are never removed.

Go's goroutine cannot end this way. This is a failure swallowed with no
report (item 5 of the review brief). The row should state this limit, or the
design should take it into account, for example by naming the runtime in
`start`'s documentation as the one the store must live on.

The same row says the loop "ends by itself once every handle and stream of
the store has been dropped". That is not exact either: the loop ends at its
next wake after the last handle is dropped. On a clock that is never moved,
it never ends.

## 6. `QueryStream` does not implement `FusedStream`

Row of `QueryStream`. Every form of the stream yields `None` from then on once
it has ended: a refusal after its item, a historical stream after its last
event, and a live stream after `StreamClosed`. That is
`futures_core::stream::FusedStream`, which is in the dependency the row
already takes (`futures-core`). Implementing it (`is_terminated`) lets
`select!` and the combinators of `futures` use the stream without `.fuse()`.
This is a standard trait left out (item 4). If finding 1 is decided the Go
way (the error repeats), the refusal form is not fused, and the row should
say so.

## 7. "Send and Sync when `C` is" and "Send when `C` is `Send + Sync`" state a condition that always holds

Row of `MemoryStore` and row of `QueryStream`. `gotoes::Clock: Send + Sync`
is a supertrait (`crates/gotoes/src/clock.rs:39`), so every `C: Clock` is both.
`QueryStream<C>` must also be `Send` for every `C: Clock + 'static` to meet
`EventStore::EventStream: Send + 'static` (`store.rs:74`). The wording implies
a `C` for which the types are not `Send`, and no such `C` exists. The rows
should say "`Send` and `Sync`" with no condition.

## 8. `Default` only for `MemoryStore<SystemClock>`

Row of `MemoryStore`: "`impl Default for MemoryStore`". A store over any
clock that is `Default` can be made the same way:
`impl<C: Clock + Default> Default for MemoryStore<C>` (`with_clock(C::default())`).
That covers `SystemClock` and lets generic code write `MemoryStore::<C>::default()`.
`new()` stays for `SystemClock`, so that a store written `MemoryStore::new()`
needs no type annotation. Low.

## 9. `erase_expired_events` stays public, and the reason the row cites no longer holds

Row of `Store.eraseExpired`. Go's `eraseExpired` is private
(`memorystore/erase_expired.go:47`), called only by the loop. The open founder
question the row cites, `TIDY.md` "2026-12-05, slice M1" item 4, rests on
"This slice has no `Start`, so the removal is public ... and the loop will call
it". Slice M2 builds the loop, so that premise is gone. The remaining reason
is the PostgreSQL store's public `EraseExpiredEvents`. The row, and the
`TIDY.md` item, should be brought up to date, so that the founder decides on
the reason that still holds. This is public API with no Go form in this store.

## Checked and found consistent with Go

- Live start positions: `liveStartCursor`, `cursorBeforeLatestN` (the `len <= n`
  case is equivalent to "before the first event"), `createFromNowLiveStream`,
  and `createLatestSchemaLiveStream` (cursor 0, boundaries fixed at creation).
- `online` as `seq >= liveFrom`, `queued` 0, and the position's sequence. The
  historical state is offline with the position's sequence, as
  `SliceStreamOptions{IncludePosition, AlwaysOffline}` gives it.
- `WaitForSequence` (`store.go:151-162`) and its text.
- `ErrStoreClosed` and `ErrStreamClosed` texts.
- `startRefusal` texts with the `memorystore: ` wrap.
- `Health` (`health.OK()`) with the zero time as 0001-01-01, as `gotoes-postgres`
  writes it.
- Snapshot append: copied under the read lock with `eventMatchesFilters` and
  empty options; built without the lock; appended as a batch of one; errors
  passed through.
- Erasure stepping over removed events (cursor by sequence).
- Erasure scope moved to `gotoes::EraseScope`.
- Kinds of the new error variants. `StartError` is `#[non_exhaustive]` and its
  own type; it is not `StoreError`, which is consistent with Go's untyped
  start errors.
