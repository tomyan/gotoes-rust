Commit: 86b90ea9ff706664404eebe946ed2ad5a8a927f9
Verdict: pass

Second confirm pass of slice M2's rows (founder decision 24). I checked the
rows at 86b90ea against the findings of the two earlier rounds, reading
`git diff 934ceef 86b90ea`, which changes only two rows of `MAPPING.md`. Go
reference: `/home/user/gotoes` at d9c89c7. No code exists yet, so
`scripts/check` was not run. No finding is open.

## Round 3 (86b90ea): findings of round 2, checked

10. **Resolved.** The `close` row now says a live stream "yields
    `Err(Error::StreamClosed)` on every poll from then on, before any event it
    has not delivered". This agrees with the live row and the `QueryStream`
    row, and with Go's `memorystore/live_stream.go`, `ended`. No other row
    still says "then the end" or "the stream's only item".
11. **Resolved.** The `start` row now follows Go's `time.NewTicker`
    (`internal/store/erase_expired.go:35-46`):
    - a run at each whole minute after `start`, on the clock's `instant`;
    - a late run does not move the later ones;
    - after a run that lasts past one or more whole minutes, one run follows
      at once and the loop goes back to the whole minutes, since the ticker
      keeps one tick for a late receiver and drops the rest.

    When the wake is late rather than the run, the row gives one run and then
    the grid, which is what Go gives as well.

## Round 2 (934ceef): earlier findings, as checked then

1. **Errors end the stream: resolved.** A refusal, and `StreamClosed` after
   `close`, are now yielded on every poll, as Go's `ErrorStream` and
   `liveEventStream` return them. The founder question is in `TIDY.md`,
   "2026-12-05, slice M2", item 1.
2. **"First poll" wording: resolved.** It now excepts
   `append_event_from_snapshot`, which awaits the builder.
3. **The `close` row: resolved.**
   - `close` before `start` closes the store (live queries `StoreClosed`,
     `start` refused), as in `internal/store/lifecycle.go:112-138`.
   - The wait for a run in progress is stated to be a wait for a lock held
     only for work in memory.
4. **The erasure loop's timing: resolved in part.** The row gave a fixed rate,
   but its statement about missed ticks was not exact (finding 11, resolved in
   round 3).
5. **The loop stopping with no report: resolved.** The row states that the
   loop ends at its next wake once the store is dropped, and that a runtime
   shutdown stops the erasure with no report. This is in `TIDY.md`
   "2026-12-05, slice M2" item 2.
6. **`FusedStream`: resolved.** It is terminated only after a historical
   stream's last event.
7. **The Send wording: resolved.**
8. **`Default`: resolved.** It is `impl<C: Clock + Default> Default for MemoryStore<C>`.
9. **`erase_expired_events` public: resolved.** It is private again, as Go's
   `eraseExpired` is. `TIDY.md` "slice M1" item 4 is marked answered.

Round 2's new findings:

10. The `close` row said a live stream's next item after `close` is
    `StreamClosed` "then the end", which contradicted the live and
    `QueryStream` rows (every poll, no end).
11. The `start` row said "a minute missed while a run was late is not made up,
    as a Go ticker drops ticks". Go's ticker keeps one pending tick for a late
    receiver, so one run follows at once after a run that outlasts a minute.

Also checked in round 2:

- **`existing_seq`:** the `Error` row's note on `StoreError::existing_seq`
  agrees with slice A8's row and `TIDY.md` "slice A8" item 5.
- **Dev dependency:** `futures-util` as a dev dependency adds no public
  surface.

## Round 1 (5206b5c): findings, as first reported

1. A refusal, and `StreamClosed`, were yielded once and then the stream ended.
   Go repeats them on every `Next` (`internal/stream/error_stream.go`,
   `memorystore/live_stream.go`). The row decided this itself where it should
   have reported it.
2. "Each future completes the first time it is polled" was false for
   `append_event_from_snapshot`, which awaits the caller's builder.
3. The `close` row:
   - "close before start does nothing more" hid that Go's `Close` on an
     unstarted store marks it closed (`internal/store/lifecycle.go:112-138`,
     `internal/testutil/store_lifecycle_cases.go:150-155`);
   - the blocking wait for a run in progress had no deadline stated.
4. The erasure loop's timing was not stated against Go's fixed-rate ticker
   (`internal/store/erase_expired.go:35-46`).
5. The loop, spawned on the caller's runtime, could stop with no report while
   the store stayed started and `Health` said `Ok`. "Ends by itself once every
   handle is dropped" was also not exact.
6. `QueryStream` did not implement `FusedStream`.
7. "Send and Sync when `C` is" stated a condition that always holds
   (`Clock: Send + Sync`).
8. `Default` was only for `MemoryStore<SystemClock>`.
9. `erase_expired_events` stayed public, on a reason (`TIDY.md` M1 item 4, "no
   Start") that slice M2 removes. Go's `eraseExpired` is private.

Checked and consistent with Go in round 1:

- live start positions, and `online`, `queued` and the position;
- `WaitForSequence`;
- the error texts and kinds;
- the start-refusal texts;
- `Health`;
- the snapshot append;
- erasure stepping over removed events;
- the move to `gotoes::EraseScope`;
- `StartError` being its own `#[non_exhaustive]` type.
