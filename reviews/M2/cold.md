Commit: 0c544741b3d9a940308dd5a737d0731946be0cda
Verdict: pass

## Round 3 (0c54474): the merge of origin/main, re-confirmed

0c54474 merges origin/main 5e22f1b (slice K1, the new crate
`gotoes-client`, and tidy-T7) into slice-M2 at ba6bb98. Between 5f00740,
which round 2 passed, and ba6bb98, only `TIDY.md` and `reviews/M2/` change.
HEAD was 0c54474. `CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full
gate passed"). No finding is open.

`git diff ba6bb98 0c54474 -- crates/gotoes crates/gotoes-memorystore`:

- `crates/gotoes-memorystore`: no change.
- `crates/gotoes`, library code: refactors with the same behaviour.
  - `non_empty`/`given` collect two copies of the empty-string rule
    (`event.rs`, `filter.rs`, `prepare.rs`).
  - `health/go_name.rs` takes over the `ALL` lists and the name lookup of
    `HealthState` and `HealthCondition`, with the same variants in the same
    order. `as_str`, `FromStr`, `Health::new` and `HealthState::Ok`, which
    M2's `Health` uses, are unchanged.
  - `draw_marker` and `marker_from_random_bits` go from `pub(super)` to
    private.
  - Two documentation sentences are brought up to date.
  - The two lines added to `public-surface.txt` are `impl`s of the private
    trait `GoName`, not public items.
- `crates/gotoes`, everything else: tests that were moved or added.

Nothing M2 uses (`Clock`, `SystemClock`, the store traits, `EventBatch`,
`BatchContext`, `EraseScope`, `StoreError`, `Health`, `random_seq_ref_marker`)
changes signature or behaviour, so M2's behaviour and public surface are as
round 2 passed them.


## Round 2 (5f00740): confirm pass, history

Commit 5f00740c6a427c67efe47c16a7023f737a4a274c, verdict pass.

I checked the findings of round 1 (f6b5d70) against 5f00740, reading
`git diff f6b5d70 5f00740` (the slice's fixes, the new tests, and the merge of
origin/main 3718020). HEAD was 5f00740 and the working tree was clean.
`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed"). No
finding is open.

1. **Resolved.** `start` (`src/lifecycle.rs:125-135`) now makes the loop's
   first wait itself (`clock.sleep(EXPIRED_ERASURE_INTERVAL)`), before it
   changes the lifecycle. With `SystemClock` on a runtime that has no timer,
   the call panics in `start` and the store stays `New`. The lock poisoned by
   that panic is read through `PoisonError::into_inner`, and the phase is
   unchanged. The test
   `given_a_runtime_without_its_timer_when_started_then_the_call_fails_and_the_store_is_not_started`
   (`src/lifecycle/tests.rs`) checks this. The timing is the same as before:
   the first run is due at `instant + 1 min`, and each later due time is
   `next_due(due, now)`, which the new test of a late wake checks
   (`[1 min, 30 s]`). The `Store.Start` row and `TIDY.md` "2026-12-05,
   slice M2" item 2 now say this. The `start` documentation states the panic
   in prose, outside `# Errors`, which is true.
2. **Resolved.** The `query_events` documentation (`src/traits.rs:85-86`) says
   a refused query's stream yields the refusal on every poll.
3. **Resolved.** The documentation of `QueryStream::refused` (`src/stream.rs:44`)
   says "yields `refusal` on every poll".
4. **Resolved.** The `MemoryStore` documentation (`src/store.rs:26-29`) and the
   module documentation of `traits.rs` (lines 7-9) now exclude
   `append_event_from_snapshot`, which awaits the caller's builder.
5. **Resolved.** The "new dependencies" row lists `time`'s `macros` feature
   as a dependency, for `datetime!` in `Health`. It no longer appears among
   the development dependencies, which agrees with `Cargo.toml`.

The other changes since round 1 are tests only: `src/live/race_tests.rs`, the
additions to `live/start_tests.rs`, `traits/tests.rs` and
`lifecycle/tests.rs`, and the public-items test, which now reads under a
deadline. They change no library code. Every wait in them is under
`DEADLINE` or `recv_timeout(DEADLINE)`. The short `thread::sleep`s in
`race_tests.rs` and `lifecycle/tests.rs` only give another thread time to
reach a lock, and each of those tests passes whichever thread gets there
first. The merge of 3718020 changes nothing in `gotoes-memorystore`.

## Round 1 (f6b5d70): history

Commit f6b5d70bdd7f75b72766ce6bbed9980dd39ce444, verdict fail.

Cold review of slice M2 (`gotoes-memorystore`: the live half, `start` and
`close` with the erasure loop, the snapshot append, `Health`, and slice A8's
traits on the store). Base e162f16; Go reference `/home/user/gotoes` at
d9c89c7. I read `CLAUDE.md`, `FACTORY.md`, Area M of `MAPPING.md` (the M1 rows
"Reshaped by slice M2" and "The live half and the store traits (slice M2)"),
`reviews/M2/rows.md`, `TIDY.md` "2026-12-05, slice M2", and
`git diff e162f16 f6b5d70`. I compared the code with Go's
`memorystore/store.go`, `live_stream.go`, `subscription.go`, `from_now.go`,
`latest_schema.go`, `lifecycle.go`, `erase_expired.go`, `delivery.go`,
`snapshot_append.go`, `health.go`, and `internal/store/lifecycle.go` and
`erase_expired.go`.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

The public items (`public-items.txt`: `Error`, `MemoryStore`, `QueryStream`,
`StartError`) are those of the approved rows. These match Go: the live cursor,
its start positions (`liveStartCursor`, `cursorBeforeLatestN`, `FromNow`,
`createLatestSchemaLiveStream`), `online` (`Seq >= liveFrom`), one predicate
for the scan and the wake-up, `close` before `start`, the lifecycle's lock
held while a live stream is registered (Go's `Track` check), the erasure
loop's ticker arithmetic (`next_due`), `WaitForSequence`, the snapshot copy
(`eventMatchesFilters` with empty options) and `Health`. I found no new
`#[expect]` or `#[allow]`.

### Findings

1. **A runtime without timers stops the erasure with no report.**
   `crates/gotoes-memorystore/src/lifecycle.rs:116-129` (`start`) checks only
   that a Tokio runtime is present (`Handle::try_current`), then spawns the
   loop, whose first step calls `SystemClock::sleep` (`lifecycle.rs:166-168`),
   that is `tokio::time::sleep`. On a runtime built without `enable_time`,
   that call panics ("A Tokio 1.x context was found, but timers are
   disabled", `crates/gotoes/src/clock.rs:76`). The panic is caught by the
   task, and its `JoinHandle` is only ever aborted (`lifecycle.rs:145-147`),
   never read, so the failure is swallowed: `start` has returned `Ok(())`,
   the store serves live queries, `Health` is `Ok`, and no expired event is
   ever erased. I confirmed it with a scratch test in a separate worktree (a
   `new_multi_thread()` runtime with no `enable_time`): `start` returned
   `Ok(())`, the worker thread printed that panic, and `health().state` was
   `Ok` afterwards. Go's `Start` has no such case (`memorystore/lifecycle.go:107-115`,
   `internal/store/erase_expired.go:173-184`: a goroutine with a ticker
   cannot fail to start). `StartError::NoRuntime` and `TIDY.md` "2026-12-05,
   slice M2" item 2 cover a missing runtime and a runtime that shuts down,
   not this. For `SystemClock`, `start` can find out (for example, by making
   the first sleep in `start` itself, before it returns, and refusing when
   that fails), or the case goes to the founder beside item 2. As it stands,
   this is input accepted without being recognised (agent item 5).

2. **The `query_events` documentation says a refusal is the stream's only
   item.** `crates/gotoes-memorystore/src/traits.rs:284` ("The stream's first
   item is the refusal, and its only one"). The stream yields the refusal on
   every poll (`src/stream.rs:388`, `Inner::Refused(refusal) =>
   Some(Err(refusal.clone()))`), as the approved `QueryStream` row and Go's
   `ErrorStream` say, and as `lifecycle/tests.rs` (`assert_live_refused`,
   two reads) tests. This is public documentation of a trait method that
   says something the code does not do.

3. **`QueryStream::refused` is documented as "A stream whose only item is
   `refusal`".** `crates/gotoes-memorystore/src/stream.rs:353` (private).
   As finding 2: the refusal is yielded on every poll, and the stream never
   ends (`is_terminated` is false for it, `stream.rs:377-379`).

4. **"Each future completes the first time it is polled" is stated without
   the snapshot append's exception.** `crates/gotoes-memorystore/src/store.rs:112-113`
   (public documentation of `MemoryStore`: "None of its futures waits on
   anything else, so each completes the first time it is polled") and
   `src/traits.rs:207-208` (module documentation: "No method awaits
   anything ... so each future completes the first time it is polled").
   `append_event_from_snapshot` (`traits.rs:347-351`) awaits the caller's
   builder, so its future can be pending on any poll. The approved rows
   (`MemoryStore` row and the trait-implementation row) state this exception;
   the documentation drops it.

5. **`time`'s `macros` feature is a library dependency, not the development
   dependency the approved row names.** `crates/gotoes-memorystore/Cargo.toml`
   `[dependencies]`: `time = { workspace = true, features = ["macros"] }`.
   The "new dependencies" row of `MAPPING.md` (slice M2) lists "As
   development dependencies: ... `time` with `macros`". The library needs it:
   `src/traits.rs:15` and `:186` use `time::macros::datetime!` for `Health`'s
   `since`. Either the row is wrong, or the library should build the time
   without the macro. The row and `Cargo.toml` disagree on what the crate's
   users compile.

### Checked and not findings

- `cursorBeforeLatestN` returns the sequence of the stored event before the
  first of the last `n`; Rust uses that event's sequence minus 1
  (`live.rs:114-120`). Only erased sequences lie between the two, and new
  sequences are above both, so the next event delivered is the same.
- The wake-up uses the batch's time for expiry (`append.rs`, `wake(..., now)`)
  where Go's `notifySubscribers` reads `time.Now()` per event; an event
  expired at the batch's time is not delivered by the poll either, so no
  wake is missed.
- Lock order (lifecycle, state, subscribers, waker) is the same in `live`,
  `close`, the erasure run, appends and `LiveRead::drop`; I found no cycle.
- `TIDY.md` "2026-12-05, slice M2" items 1 to 3 are open founder or lead
  items the rows review accepted; they are not counted here.
