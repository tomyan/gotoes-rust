Commit: 7de5239b1d174999edc72f31a684a3f103d9f50f
Verdict: pass

# Cold review, slice TK1: second confirm pass

Reviewed `git diff origin/main...7de5239` (main at eb5ccb4). Since the
last pass (3dfe0b8): a055c1d (the three findings below), a11355c (the
behind-consumer checks read the buffer state their wait last saw; two
broken-store tests no longer wait 5 s), 7de5239 (tests for the second
adversary review). Go reference: `/home/user/gotoes` at d9c89c7. Kit paths
below are under `crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4), run in a clean worktree at
7de5239: exit 0, "full gate passed".

## Earlier rounds

- Round one (912c5d9, fail): eleven findings. All resolved at 3dfe0b8;
  see that round's record in this file's history (4d43366).
- Round two (3dfe0b8, fail): three new findings, checked here.

## Round two's findings, checked at 7de5239

1. The snapshot-append case dropped the append's error. **Resolved.**
   `contract/appends.rs:184-191` gives `Result<(), String>` from the task.
   `within_the_bound` (`:195-203`) names the refusal, a `JoinError` and the
   timeout apart. `:248-252` panics with which one it was, or "the builder
   was not called". This matches Go's `callWithin` and
   `require.NoError(t, appended, ...)`
   (`internal/testutil/snapshot_append_contract.go:30-39,52-63`). The
   fault test `snapshot_append_refuses_a_refused_append`
   (`contract/fault_tests.rs:105`) covers the refusal.
2. "A started store delivers" opened its stream before the first append.
   **Resolved.** `contract/lifecycle.rs:118-121` appends `first`, opens
   the live stream from the beginning, then requires `first` by ID and
   sequence. It then appends and reads `second`. This is Go's order
   (`store_lifecycle_cases.go:31-41`). The fault test
   `delivered_while_started_reads_what_was_stored_before_the_open`
   (`Fault::LiveFromNow`) covers the order.
3. `TIDY.md` named `HAS_BUFFER` and `buffered`. **Resolved.**
   `TIDY.md:739` now names `buffer` (`Buffer::Holding` from
   `BufferStats`).

## Findings at 7de5239

None that changes behaviour, public API or the truth of a statement.

## Notes (no verdict weight)

- `contract/behind.rs:92-150,244-255` (a11355c): `fallen_behind` and
  `boundary` now check the `Buffer` that `buffered_to` last read. They no
  longer call `StoreFactory::buffer` again.
  - Go reads the buffer again in each check
    (`behind_consumer_contract.go:160,171`).
  - Each case does nothing between the wait and the check. So the two
    readings differ only for a store whose buffer changes with no append.
  - Go's PostgreSQL store evicts inside `add` (`postgresstore/buffer.go:38-42`).
    For that store, and for any store that evicts as it adds, the outcome
    is the same.
  - Go's own check reads at once, with no wait. So a store that evicts
    later than it adds is already outside what Go's contract accepts
    reliably.
  - I record this as a change in the number of readings, not in what the
    contract accepts.
- `contract/appends.rs:182-183`: the comment still says the task "gives
  whether the append was accepted". It now gives `Ok` or the refusal's
  text. It is not false, but it is less than the code does.
- Round two's notes still stand, unchanged:
  - `clock.rs`: `instant()` does not saturate after `advance` has
    saturated `elapsed`.
  - `Buffer::Holding` can carry a reversed range beside `Buffer::Empty`.
  - The `.min(3)`/`.min(19)` guards in `contract/seq_ref_random.rs`.

## Checked with no finding

- 7de5239 and a11355c change no library item. `MAPPING.md`,
  `public-items.txt` and `public-surface.txt` are unchanged since
  3dfe0b8.
  - The changed `contract/*_tests.rs` files and `clock/tests.rs` are
    test modules.
  - The kit's broken stores (`faulty_*_tests.rs`, `fault_tests.rs`) gain
    `Refuse(&str)`, `LiveFromNow`, `ErrorTextWithoutKey`, `SnapshotFails`,
    `SecondClosePanics`, `OffsetsAsUtc` and `StopAfter` cases. Each is
    refused by the case it names.
  - `BufferNeverCatchesUp` is removed. `buffered_to` now returns only on
    `Holding` up to `last` or on `Unbuffered`. A wait that ended early
    fails at once on the eviction check of the kit's own buffered run.
- `buffered_to` against Go's `requireBufferedTo`:
  - polls until the newest entry is at or above `last`, every
    `BUFFER_POLL`, within `DEADLINE`;
  - returns at once for a store with no buffer;
  - keeps polling on an empty buffer.
- `boundary` keeps Go's `require.Greater(oldest, seqs[2])`.
- The `#[expect]`s are unchanged, and their reasons hold.
