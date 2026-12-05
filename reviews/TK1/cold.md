Commit: 3dfe0b8d2be0995fb913ba80f6f13c774c1641f7
Verdict: fail

# Cold review, slice TK1: confirm pass

Reviewed `git diff origin/main...3dfe0b8` (main at eb5ccb4). This includes
the fix commits 2256a0c (cold review) and bc9ebc6 (adversary review), the
merge 3714a05 of main, the docs commits 0fdc45e and c1a7e61, and 3dfe0b8.
Go reference: `/home/user/gotoes` at d9c89c7. Kit paths below are under
`crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4), run on the working tree at
431209b: exit 0, "full gate passed". 431209b differs from 3dfe0b8 only in
`reviews/TK1/fidelity.md`.

## Round one (912c5d9, fail, eleven findings), checked at 3dfe0b8

1. Sequence-reference cases compared stored JSON as text. **Resolved.**
   `contract/seq_ref.rs:118-119,129-130,146-147` decode to
   `serde_json::Value` and compare values. `contract/seq_ref_random.rs:48,129-134`
   parse each stored float's text to `f64` and compare with the written
   floats, as Go's `require.Equal` on `Floats` does.
2. The snapshot append was awaited inline under the bound. **Resolved.**
   `contract/appends.rs:182-186,214-216` spawn the append and await its
   `JoinHandle` under `SNAPSHOT_WAIT_BOUND`. See new finding 1 on its result.
3. The second read after a close had 1 s. **Resolved.**
   `contract/lifecycle_close.rs:56` uses `DEADLINE` (5 s), Go's
   `requireEndedWithin`.
4. Seven live selectors, where the row said six. **Resolved by the row.**
   The `RunStoreLifecycleContract` row now states seven, with
   `Start::Interval`, and why. Whether to keep it is the founder's call on
   the row.
5. The racing case had no start handshake, and dropped the writer's error.
   **Resolved.** `contract/start_race.rs:23-54`: a oneshot is sent from
   inside the task before the append and awaited before the stream opens
   (Go's `writerStarted`). The refusal text and a `JoinError` are both
   named in the panic.
6. "A started store delivers" checked the sequence only. **Resolved.**
   `contract/lifecycle.rs:129-137` compares ID and sequence. See new
   finding 2 on the case's order.
7. The "new dependencies" row differed from `Cargo.toml`. **Resolved.**
   The row and `crates/gotoes-testkit/Cargo.toml` now agree: normal `tokio`
   with `rt`, `sync`, `time`; development `tokio` with `macros`,
   `rt-multi-thread`, `sync`, `time`.
8. `HAS_BUFFER` plus `buffered`. **Resolved.** `factory.rs:69-89`:
   `StoreFactory::buffer` returns `Buffer { Unbuffered, Empty,
   Holding(RangeInclusive<Seq>) }`. That matches its row, and the row gives
   the reason it is exhaustive. `public-items.txt` and
   `public-surface.txt` list it. See new finding 3 for a stale mention.
9. `ManualClock::set`. **Resolved.** It is now `advance_to`
   (`clock.rs:123-131`); the row and the tests are renamed.
10. A long sleep panicked. **Resolved.** `clock.rs:194` and `:106` saturate.
    The test `given_the_longest_sleep_then_it_is_pending_and_the_clock_can_still_be_moved`
    checks it. See the note below.
11. `buffered` was awaited without a deadline. **Resolved.**
    `contract/behind.rs:84-90` bounds every call to `buffer` by
    `DEADLINE`, and `buffered_to` keeps its outer bound.

## Findings at 3dfe0b8

### 1. The snapshot-append case drops the append's error, and cannot tell a refusal from a timeout (failure swallowed)

- `contract/appends.rs:185` reduces the spawned append's result to
  `.is_ok()`. `:219` reduces the timeout, the `JoinError` and the refusal
  to one `bool`.
- The failure then reads "an ordinary append made while the builder ran
  finished within the bound: Some(false), want Some(true)" in every case:
  - the append was refused, with any error;
  - the task panicked;
  - the append did not return within 2 s.
- The first two are not what the message says.
- Go keeps the error: `callWithin` returns the append's error or
  `errNotReturned` ("did not return"). `require.NoError(t, appended, ...)`
  (`internal/testutil/snapshot_append_contract.go:30-33,39`) prints which.
- This is the same class as round-one finding 5. That finding was fixed
  for the racing writer (`start_race.rs:46-54`), but not here.
- Fix: return `Result<(), String>` from the task, as `racing_writer` does,
  and name the timeout, the `JoinError` and the refusal apart.

### 2. "A started store delivers" opens the stream before the first append; Go appends first (behaviour)

- Go (`internal/testutil/store_lifecycle_cases.go:34-36`) does three
  things in this order:
  1. appends `first`;
  2. opens the live stream (`QueryOptions{Stream: true}`, from the
     beginning);
  3. requires `first`.
- So Go's first event is one the stream must read from what was already
  stored when it opened, and its second is one it must deliver live.
- `contract/lifecycle.rs:118-121` opens the stream first. It then calls
  `append_and_read` twice, so both events arrive after the open.
- So a started store whose live stream from the beginning skips events
  stored before the open passes this case, and fails Go's.
- I missed this in round one: the code was the same at 912c5d9.

### 3. `TIDY.md` names `HAS_BUFFER` and `buffered`, which no longer exist (statement)

- `TIDY.md:739` is added by this slice, in the "2026-12-05, slice TK1"
  entry. It says phase E step 9 runs the suites with "a factory that sets
  `HAS_BUFFER`, ... and `buffered` (`BufferStats`)".
- 2256a0c replaced both with `StoreFactory::buffer` returning `Buffer`.
- The plan it records names an API that is not there.

## Notes (no verdict weight)

- `clock.rs:188`: `instant()` is `start_instant + elapsed`, with no
  saturation. After `advance` has saturated `elapsed` near
  `Duration::MAX`, `instant()` panics on the `Instant` overflow, while
  `now()` saturates (`:183-184`).
  - It is reached only by moving the clock by about 2.9e11 years. No test
    in the workspace does that. Go's `Mock` has no monotonic reading.
  - Noted because round-one finding 10 was about the same edge, and
    `advance`'s documentation does not say it saturates.
- `Buffer::Holding` can carry a reversed range, which `RangeInclusive`
  treats as empty, beside `Buffer::Empty`.
  - The suites read only `start()` and `end()`, as Go reads its pair, so
    behaviour matches Go.
  - The two ways of saying "empty" are left to the factory author.
- `contract/seq_ref_random.rs:100,110`: `.min(3)` and `.min(19)` (3dfe0b8)
  do nothing while `Numbers::below` is correct. They exist for a mutation
  run, and change no outcome.

## Checked with no finding

- The idiom of the changed public items:
  - `Buffer`: an exhaustive enum whose row gives the reason; derives
    `Debug, Clone, PartialEq, Eq`; re-exported from `lib.rs`.
  - `StoreFactory::buffer`: a provided method that borrows the store.
  - `ManualClock::advance_to`: borrows `&self`, takes the time by value.
- `buffered_to`, `fallen_behind` and `boundary` against Go's
  `requireBufferedTo`, `requireFallenBehind` and `boundarySequence`. They
  match, including Go's empty buffer: an empty buffer keeps polling,
  fails the eviction check, and fails the boundary.
- The racing writer's handshake, and the order of its steps against Go
  `start_position_contract.go:103-113`.
- The wake bound is used only for the blocked read
  (`lifecycle_close.rs:46`), as Go uses `closeWakeBound` only at
  `store_lifecycle_cases.go:68`.
- The adversary fixes in bc9ebc6 are test files only (the broken stores
  and the clock tests). They add no public item.
- `public-items.txt` and `public-surface.txt` against the area T rows.
- The memory store runner `crates/gotoes-memorystore/tests/contracts.rs`.
- The `#[expect]`s are unchanged from round one, and their reasons hold.
