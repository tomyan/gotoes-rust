Commit: 6330480e9bd291973cea53e6f1c5ad64f8b4282a
Verdict: fail

Rows-first review (founder decision 24) of slice LS1's proposed rows: `MAPPING.md` lines 374-402 at 6330480, section "Area L: the in-process store machinery (`gotoes-localstore` crate)". I read the rows against the memory store on the base (`crates/gotoes-memorystore`, d7c9d5d) and the SQLite store as slice SQ2 leaves it (origin/slice-SQ2, 759544b), and against Go at 8fb72a1 (`internal/store/lifecycle.go`, `erase_expired.go`, `memorystore/`). Nothing was built or run.

Findings 1 to 4 would change behaviour or a public item of a store, or make a row state something untrue. Findings 5 to 10 are about idiom and wording.

## 1. `Error<E>` has no variant for the stores' `SequenceNotCommitted` refusal, which the stream must yield (line 389, line 397)

The memory store refuses a historical query whose `at_least` target is above the highest sequence assigned. It does this by returning `QueryStream::refused(Error::SequenceNotCommitted(..))` (`crates/gotoes-memorystore/src/query.rs:46-53` with `refuse_uncommitted` at `:138-145`). Its tests read that refusal from the stream's first item (`query/at_least_tests.rs:42-70`). The SQLite store does the same (`gotoes-sqlite/src/query.rs`, `refuse_uncommitted`, on SQ2).

Line 397 says the memory store's public `QueryStream` "holds one" `gotoes_localstore::QueryStream`, and that every refusal goes in through `QueryStream::refused(refusal: Error<R::Error>)`. The variants on line 389 do not include `SequenceNotCommitted`. The memory store's reader has `E = Infallible`, so it cannot carry the refusal as `Store(E)` either. The memory store therefore cannot express this refusal through the listed items.

The SQLite store could put it in `Store(Error::SequenceNotCommitted)`. That misuses `Store`, which line 389 defines as "the store's own failure of a read the machinery asked of it". It would also change the Debug of a refused stream: it would read `refused: Store(SequenceNotCommitted(..))` where it reads `refused: SequenceNotCommitted(..)` now (the SQLite store's `QueryStream` row, line 368).

The row needs one of three fixes: a `SequenceNotCommitted(gotoes::SequenceNotCommitted)` variant; a refusal type that is the store's own; or a statement that each store's `QueryStream` keeps its own refused shape. In that last case, "the memory store's holds one" is wrong.

## 2. The `R: LiveSource` bound on the `QueryStream` struct changes both stores' public `QueryStream<C>` and their `Debug` bounds (line 397, against the claim on lines 378 and 401)

`gotoes_localstore::QueryStream<R: LiveSource>` needs its bound on the struct, because a field holds `Error<R::Error>`. A store's public `pub struct QueryStream<C> { inner: gotoes_localstore::QueryStream<Reader<C>> }` is only well-formed where `Reader<C>: LiveSource`. Each store's reader can implement `LiveSource` only for `C: Clock`, because `next_event` reads the clock (line 395: "at the store clock's time read then").

Both stores' public structs would therefore gain a `C: Clock` bound. Today they have none: `crates/gotoes-memorystore/src/stream.rs:37`, `pub struct QueryStream<C = SystemClock>`, and the same in SQLite's `stream.rs`. Their `impl<C> fmt::Debug for QueryStream<C>` impls would also gain one. Lines 336 and 368 say Debug has "no bound on `C`". The same follows for `impl<C> QueryStream<C>` and anything else written for every `C`.

Lines 378 and 401 say "no public item of either store changes ... and bounds". The bound on the struct contradicts that. Two ways out: write the localstore type without a struct bound (for example `QueryStream<R, E>`, with the impls bounded `R: LiveSource<Error = E>`); or state the bound change in the rows and in Areas M and Q.

## 3. `#[non_exhaustive]` on `Error<E>` and `StartError` forces a wildcard arm into each store's conversion, and no row says what it yields (lines 384, 389, 390)

Each store converts the localstore `Error` and `StartError` into its own type "in a crate-private function, so its callers see exactly the values and texts they see now" (line 384). Both types are `#[non_exhaustive]` and are defined in another crate. Each store's `match` therefore needs a `_` arm.

There is no correct value for that arm. A panic breaks "never with a panic" (line 384) and the crate rules. Any other value is a made-up mapping. Either way it is the "defaulted or approximated failure" that item 5 of the review asks about, and it would hide a new localstore variant from both stores at compile time.

Decision 19 allows a type to be exhaustive with a stated reason. Only the three workspace crates may depend on this crate (line 380), and they must handle every variant. That is such a reason. Make `Error<E>` and `StartError` exhaustive with that reason in their rows, or have the rows say what the wildcard arm returns and why that is not an approximation.

## 4. Two statements on line 398 do not match the batch rules

(a) Order of refusals. The row lists the sequence and `Error::SequencesExhausted` before the duplicate checks ("given the sequence after `highest` ... ; its sequence references given ...; then refused when its key is stored"). Both stores do it the other way round. They write the event as written, patch its references, check the stored key, check the earlier events of the batch, and only then compute the sequence (`next_seq`) and the JSON check. That is `crates/gotoes-memorystore/src/append.rs:91-112` with `stored_event` at `:117-139`, and the same in SQLite's `append.rs` `accept` on SQ2.

The memory store's `add_event_batch` documentation states this order: `SequencesExhausted` is "when an event that is to be stored, prepared and its key not refused, would need a sequence above `i64::MAX`" (`traits.rs`). The row also leaves out `Error::PatchedData` and where it comes. Built as written, a duplicate at the sequence limit would give `SequencesExhausted` where both stores give `EventAlreadyExists`.

(b) "A failed lookup is returned as `Error::Store` at the position where it happened." `Store(E)` carries no position. The words suggest a position is reported. The row should say the failure is returned while that event is checked, with no position added.

## 5. `Subscribers::len` and `is_empty` are public only for the stores' tests (line 393)

The row says these exist because "the stores' tests read it" and that "it changes nothing". Today the method is `#[cfg(test)] pub(crate)` (`live.rs:155-158`). Making it public puts an item in library code that exists only for tests, against CLAUDE.md ("No test-only behaviour in library code"). It is not a knob, so this is the founder's call. The row should say it was asked, or the tests should check that a stream is forgotten through behaviour. The test fixture in finding 163(d) is also the lead's tidy slice under decision 108, not this one (see finding 7).

## 6. `Lifecycle::live_refusal` keeps Go's name (line 391)

`live_refusal(&self) -> Result<(), Error<E>>` is Go's `LiveRefusal`. A method that returns `Ok(())` when nothing is refused, named after the refusal, reads as Go's "return the error or nil". Rust idiom names the check for what succeeds, for example `ensure_live` or `serves_live`. The other names in the section are idiomatic.

## 7. Row 401 says "Every test of both crates ... passes unchanged", but the design cannot keep them unchanged (line 401)

Two memory-store tests reach `Lifecycle`'s private parts, which this slice moves out of the store's crate:
- `lifecycle/tests.rs:18` and `:161-169` call `super::next_due`.
- `lifecycle/tests.rs:224-229` sets `lifecycle.phase = super::Phase::Closed` and takes `lifecycle.erasure`.

Once `Lifecycle` lives in `gotoes-localstore` with private fields, these tests have to move to that crate's tests (its development dependency on `gotoes-testkit` for `ManualClock`, line 402, suggests they will) or be rewritten. The rows list no public accessor, so they cannot stay where they are and compile. The row also says the shared tests "reach each store through an explicit fixture ... in place of private names", which is itself a change to the tests. Decision 108 (`PLAN.md:322`) gives that fixture to "the lead's, in the tidy slice", not to LS1.

The row should name which tests move into the new crate, say that tests change only in how they reach a store, and settle the scope question against decision 108.

## 8. The introduction says things the rows do not do (lines 384 and 402)

- Line 384, "this crate's operations fail with ... never with a panic". `Lifecycle::start` makes the first wait on the store's clock, and line 391 says on purpose that "a clock that cannot wait on the caller's runtime fails in this call". For `SystemClock` on a runtime without its timer, that failure is a panic (`crates/gotoes-memorystore/src/lifecycle.rs`, `start` documentation). The sentence needs an exception for it.
- Line 384, the adapter's types "are `Send` and `Sync` as the bounds below ask". No row asks for `Sync`. `LiveSource` and `StoredKeys` have no auto-trait bounds; only `QueryStart` asks for `R: Send` (line 397), and only `EraseExpired`, which the adapter does not use, asks for `Send + Sync`.
- Line 402, "`serde_json` for the stored event's payload (`RawValue`)". The row's own `StoredEvent` (line 400) holds its payload as `Cow<'a, [u8]>`, not as a `RawValue`. `serde_json` is needed for the `Event`s that `accept_batch` builds (the `RawValue` of the patched data, and `PatchedData`). Name that instead.

## 9. `Subscription` and `Subscribers::register` have no `#[must_use]` (lines 393 and 394)

Dropping a `Subscription` removes its registration at once (line 394). A `register` call whose result is not handed to `QueryStream::live` is therefore always a mistake. Put `#[must_use]` on `Subscription` or on `register`, as `QueryStream` and `Started`'s constructors already have it.

## 10. Checked and found sound

- **Bounds compile and suffice.** The `QueryStart` futures hold `&mut QueryStream<R>`. They are `Send` when `R: Send` and `R::Error: Send`, and `Clone` is needed because the refusal is cloned. `gotoes::QueryStart::Error` has no bound.
- **The erasure loop's bounds.** `Clock::Sleep: Send`. `type Clock: gotoes::Clock + 'static` makes the projection `'static`, so the loop's future can be spawned. `Weak<S>` is `Send` under `S: Send + Sync`.
- **The orphan rule.** Each store's impls of `LiveSource`, `StoredKeys` and `EraseExpired` are on its own crate-private types, so the orphan rule allows them.
- **`accept_batch`'s arguments.** `markers: impl FnMut() -> Result<i64, DrawMarkerError>` takes the stores' `&dyn Fn() -> .. + Send + Sync`, and `BatchContext`'s bounds hold with `E = DrawMarkerError`.
- **`Started` and `QueryStream::live`.** `Started::of` and `QueryStream::live` need `E: AsRef<EventMetadata>`, which `ResolvedStart`'s methods ask for, and `&Event` meets it.
- **`Started`'s derives.** `StartWindow` derives `PartialEq` and `Eq`, so `Started` can derive them too.
- **Lock order and `close`.** The lock order on line 391 and the `close` sequence are the stores' (`lifecycle.rs`, `live.rs`), and Go's `Lifecycle.LiveRefusal` and `RunExpiredErasure` are mapped correctly.
- **The SQLite live read.** It reads after `max(position, start)`. That fits inside its `LiveSource`, as line 395 says.
- **SQLite's unresolved query.** Turning `StoreClosed` into `StreamClosed` can stay crate-private if the store maps the refusal before it wraps the stream.
- **The Durable Object adapter.** The synchronous `next_event` and `stored` fit the Durable Object's synchronous SQL API.
- **`StoredEvent`.** It is exhaustive with a reason stated, which decision 19 allows.
