Commit: a2bc2b6d50291f378da02ed35d230f94ab878a3d
Verdict: fail

# Cold review, slice TK1: third confirm pass (merge of B2, two fixes)

Checked only what changed since 7de5239: `git diff 7de5239 a2bc2b6 --
crates/gotoes-testkit crates/gotoes-memorystore crates/gotoes TIDY.md`, and
`git diff 9eca694 a2bc2b6`. Merge 06c0bc7 brings in origin/main 9eca694
(slice B2). a2bc2b6 holds the two fixes. Kit paths below are under
`crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4), run at a2bc2b6: exit 0, "full
gate passed".

## Finding at a2bc2b6

1. `TIDY.md:769`, the lead sentence of TK1 item 14, is no longer true. It
   says: "the fault test added for it
   (`delivered_while_started_reads_what_was_stored_before_the_open`) swaps
   the query for a historical one, so it fails whatever the order".
   - At a2bc2b6, `contract/faulty_store_tests.rs:248-249` keeps the query
     live (`options.with_start(Start::Now)`).
   - The test no longer fails whatever the order. I put D6's order back
     (open, then append `first`) and the test failed, so it now refuses D6.
   - The D6 bullet at `TIDY.md:784` is marked **Done**, so the item now
     contradicts itself.
   - Fix: say this in the past tense ("swapped ..., until a2bc2b6"), or
     drop the clause. This changes the truth of a statement, so the
     verdict is fail. Nothing else blocks.

## The merge (06c0bc7): nothing from main lost

- Eight files changed on both sides since the merge base eb5ccb4:
  `Cargo.lock`, `MAPPING.md`, `TIDY.md`, three memory-store test files,
  `crates/gotoes/src/lib.rs` and `crates/gotoes/tests/public_api.rs`.
- Every line B2 added to `TIDY.md`, `MAPPING.md` and `Cargo.lock` is in
  a2bc2b6, and so is every line TK1 added. `git diff 9eca694 a2bc2b6 --
  TIDY.md MAPPING.md` removes no line.
- `append/seq_ref_tests.rs`, `query/tests.rs` and `traits/tests.rs` define
  the same test functions at a2bc2b6 as at 7de5239. Each kept test has
  B2's tuple-variant form, for example `query/tests.rs:267` and
  `traits/tests.rs:274,310`.
- The tests that TK1 removed and B2 had edited were changed by B2 in error
  syntax only (`Error::X { seq }` became `Error::X(gotoes::X::new(..))`),
  never in what they assert. So the earlier ruling holds: the kit's suites
  cover them.
- No struct-form use of `EventNotFound`, `EventAlreadyExists` or
  `IdempotencyConflict` remains under `crates/` outside
  `gotoes-client`'s own `ErrorKind`.
- `gotoes/src/lib.rs:70-73` and `tests/public_api.rs:45,104` (`with_origin`)
  are B2's.

## TK1 against its rows after B2

- `MAPPING.md` area T, the kit's `public-items.txt`, `public-surface.txt`,
  `lib.rs`, `factory.rs`, `helpers.rs` and `Cargo.toml` are unchanged since
  7de5239. The `MAPPING.md` lines that changed are B2's rows in areas A
  and M.
- The kit's library code does not build `EventMetadata` and does not match
  on a store's error variants. So B2's changes to `EventMetadata::new` and
  the error enum do not reach it. Only the test-only fault store changed:
  `faulty_store_tests.rs:258-271` now builds
  `Error::EventNotFound(gotoes::EventNotFound::new(..))`, with the same
  sequences as before (`seq`, and `seq + 10` for `OtherSeqNotFound`).
- The kit's cases read `StoreError::kind`, `existing_seq` and
  `conflict_reason`, as before. B2 adds `detail` and `held_store_error`
  with provided bodies.
  - `FaultyError` (`faulty_store_tests.rs:165-187`) overrides neither, so
    its `detail()` is `None`.
  - No kit case reads `detail()`, so this changes no outcome.
  - Go's contracts read `Sequence` from the typed error
    (`errors.As`). `existing_seq` is that value. The kit does not need
    `detail` to match Go.
  - Not a finding.

## The two fixes (a2bc2b6)

- `Fault::LiveFromNow` (`faulty_store_tests.rs:246-250`) now rewrites only
  the start of a live query from the beginning (`options.with_start(Start::Now)`).
  It keeps the delivery and the other options.
  - Under the kit's order (`lifecycle.rs:118-121`: append `first`, then
    open), the stream misses `first`, and
    `delivered_while_started_reads_what_was_stored_before_the_open`
    (`fault_tests.rs:106`) passes.
  - Under D6's order (open, then append), I checked in a scratch worktree
    that the same test fails. So it now refuses D6.
  - The old fault (live read as historical) is still covered by
    `Fault::LiveAsHistorical` (`fault_tests.rs:122`).
  - The doc comment at `faulty_tests.rs:82-84` matches the code.
- `contract/appends.rs:182-183` now says the task gives `Ok` or the
  refusal's text, which is what `:184-191` does. This closes my earlier
  note.
- `cargo test -p gotoes-testkit` at a2bc2b6: 148 + 10 + 4 passed.

## Record of the second confirm pass (7de5239, pass)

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
