Commit: 79eb7a92a2a2689a544545e9c0605202f8690c04
Verdict: fail

This is the confirm pass of the rows-first review (founder decision 24) of slice LS1's proposed rows, `MAPPING.md` lines 374-402 at 79eb7a9 ("Area L"). The first round was at 6330480. I checked each earlier finding against `git diff 6330480 79eb7a9 -- MAPPING.md`, and read the changed rows again for idiom and for what they claim about the stores now. The stores I read were the memory store at the base (`crates/gotoes-memorystore`) and the SQLite store as slice SQ2 leaves it (759544b, the read-only worktree `/tmp/claude-0/s/388784394061/scratchpad/sq2`). I read Go at 8fb72a1. Nothing was built or run.

All ten first-round findings are resolved or routed to the founder. Two new findings remain, both about rows that state something untrue (N1 and N2). Each needs a change of wording only. N1 is why the verdict is fail.

## First-round findings

1. **`SequenceNotCommitted` missing from `Error<E>`: resolved.** Line 389 adds `SequenceNotCommitted(gotoes::SequenceNotCommitted)` and says this crate never makes it: each store's historical read hands it to `QueryStream::refused`. That matches `crates/gotoes-memorystore/src/query.rs:139-145` and the SQLite store's `refuse_uncommitted`. The Go names are right: `refuseUncommitted` is at `memorystore/store.go:257-268` and `SequenceNotCommittedError` at `errors.go:157`.
2. **The struct bound on `QueryStream` would add a bound to both stores: resolved in design.** Line 397 now has `QueryStream<R, E = Infallible>` with no bound on the struct. `Stream`, `FusedStream` and `QueryStart` are bounded on `R: LiveSource<Error = E>`, `live` is bounded on its own, and `Debug` and `Unpin` hold for every `R`. The stores' code has `pub struct QueryStream<C = SystemClock>` and `impl<C> fmt::Debug` (`gotoes-memorystore/src/stream.rs:39`, `:240`; SQ2 `gotoes-sqlite/src/stream.rs:48`, `:243`), and both stay well-formed. The reason this row gives cites the stores' rows for something those rows do not say: see N1.
3. **`#[non_exhaustive]` forced a wildcard arm: resolved.** Lines 389 and 390 make `Error<E>` and `StartError` exhaustive. The reason given is the one decision 19 allows: only the three workspace crates use them (line 380), and each converts with one arm per variant. Line 384 now says there is no wildcard. For the memory store, `Store(Infallible)` becomes an empty match.
4. **The batch order and the position of a lookup failure: resolved.** Line 398 now lists the stores' order:
   - prepare;
   - write as written and patch the references (`SeqRef`);
   - the stored key, with a failed lookup as `Store`;
   - the earlier event of the batch with the same key;
   - the sequence (`SequencesExhausted`);
   - the JSON check (`PatchedData`).

   This matches `gotoes-memorystore/src/append.rs:93-139` and `:178-185`. The row now says `Store` carries no position.
5. **`Subscribers::len` and `is_empty` exist only for tests: routed to the founder, as the brief says.** Line 393 now says that only the stores' tests call these methods, and that `CLAUDE.md`'s rule against test-only behaviour may cover them. It also names the alternative. That alternative is true: once the registry is in `gotoes-localstore`, no store can see its length without a public item. This finding does not block the rows, but the item must not be built before the founder answers.
6. **`live_refusal` kept Go's name: resolved.** Line 391 renames it `ensure_live` and describes it by what succeeds.
7. **"Every test passes unchanged" was untrue: resolved, with one gap left (N2).** Line 401 now says these things:
   - The tests that reach items that move (`next_due`, the phase and the loop's task) move into the new crate.
   - Every other test stays, unchanged except for how it reaches the store.
   - The fixture (finding 163, option (d)) is in LS1 because the lead's brief puts it there, in place of decision 108's tidy slice.

   The brief settles the scope question, as you note.
8. **The introduction said things the rows do not do: resolved.** Line 384 now:
   - makes an exception for the panic of `SystemClock`'s `sleep`, as the memory store's `start` row (line 337) and its documentation say;
   - asks only for `Send`, from `QueryStart`, for the adapter's `LiveSource`.

   Line 402 now says `serde_json` is for the `RawValue` of the events `accept_batch` builds.
9. **No `#[must_use]`: resolved.** Lines 393 and 394 add it to `register` and to `Subscription`.
10. **Checked and found sound: still holds.** The parameter is renamed from `E` to `M` in `Started::of` and `QueryStream::live` (lines 396 and 397), so it no longer clashes with the error parameter. The `QueryStart` bounds read correctly with `E` as a parameter of its own: the futures are `Send` under `R: Send` and `E: Send`, and `E: Clone` is needed to clone the refusal.

## New findings

### N1. Line 397 cites the stores' rows as saying their `QueryStream` struct has no bound, but those rows write one

Line 397 gives this reason for the separate `E`: "a bound here would put `C: Clock` on each store's struct and its `Debug`, which have none (their rows)." The stores' rows write the struct with a bound. Line 336 has `gotoes_memorystore::QueryStream<C: Clock = SystemClock>` and line 368 has `gotoes_sqlite::QueryStream<C: Clock = SystemClock>`. Only their `Debug` is written "no bound on `C`".

The code has no bound on either struct (`stream.rs:39` and SQ2 `stream.rs:48`). So the citation is wrong for the struct. It also shows that rows 336 and 368 differ from the code they describe. That mismatch is older than this slice, but this row now leans on it.

The reason still holds through `Debug` and the `impl<C>` blocks (memory store `stream.rs:82`, SQ2 `stream.rs:85`). The fix is wording: cite the code for the struct, or correct rows 336 and 368 to `QueryStream<C = SystemClock>`. Either way, record that those two rows disagree with the code.

### N2. Line 401 names only the memory store's tests that move, and "unchanged but for how it reaches the store" does not cover SQLite's lifecycle and erasure copies

- The SQLite store's edited copy of `lifecycle/tests.rs` (SQ2 `gotoes-sqlite/src/lifecycle/tests.rs:17`, `:160-168` and `:227-228`) also calls `next_due` and sets `lifecycle.phase` and `lifecycle.erasure`. These cases go too, since one copy moves into the new crate. The row names only "the memory store's `lifecycle/tests.rs` cases", and then says "every other test of both crates ... stays".
- The same row says the three edited copies are then compiled from the memory store's files. Two of those copies differ from the memory store's file in more than how they reach the store:
  - `lifecycle/tests.rs` asserts the store's own `StartError` texts (`sqlite:` against `memorystore:`).
  - `erasure/expired_tests.rs` calls `.expect("a run")` on a run that returns a `Result` (factoring review `reviews/factoring/2026-12-30-ac4b8b2.md`, finding 163, the paragraph on the three edited copies).

  Sharing these files means the expected texts and the run's result also come through the fixture.

The row should say that the SQLite store's copies of the moved cases go as well. It should also count the store's own texts and its run's result among the things the fixture supplies.

## Idiom of the changed rows

The changed signatures and names are idiomatic: `ensure_live`, `QueryStream<R, E = Infallible>` with its bounds on the impls, the explicit `Unpin`, and `#[must_use]` on `register` and `Subscription`. The two exhaustive types state their reason in their rows, as decision 19 asks.
