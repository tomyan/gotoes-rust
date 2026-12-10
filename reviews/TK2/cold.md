Commit: 4fe8bdaae471d8a0d7be6de3d7dbd3dd86519753
Verdict: pass

## Confirm at 4fe8bda

Since 54af124 the branch has docs commits (f0b1b5e, f2bb1ba, 43a8367) and 4fe8bda, a merge of origin/main 2022bb6. `git diff 54af124 4fe8bda --stat` lists only `PLAN.md` (+1), `TIDY.md`, `reviews/TK2/adversary.md`, `reviews/TK2/cold.md` and `reviews/TK2/fidelity.md`. No code, test, `MAPPING.md` or `public-*.txt` file changed.

- `PLAN.md` adds decision 75, which is about slice E8's `PrimaryUnavailable`. It does not touch `gotoes-testkit`, `assert_all_stores` or `next_within`, and nothing in it contradicts this slice.
- `TIDY.md` marks E8 item 1 as decided by decision 75, and adds TK2 item 6, the adversary's capped survivors (t1, q1/q2/st1, nw1, p3', st3). Each is a test that is missing, not a behaviour that differs from Go. Item 6 says the nw1 test would need Tokio's `test-util` as a development dependency, which the slice's rows do not list. It records that and adds nothing, so no public item or row changes.

`scripts/check full` at 4fe8bda: exit 0. 2634 tests ran and 2634 passed, with none skipped. The PostgreSQL setup passed, and so did the docs and dependency checks. The uncommitted `reviews/TK2/fidelity.md` and `adversary.md` in the working tree were left as they were.

The earlier review at 54af124 follows unchanged.


Cold review of slice TK2, confirm pass (founder decision 73; finding 128), branch `slice-TK2`. The base is now dcdd5a5 (origin/main). 54af124 merges it into the branch, and E8's work in that merge is not reviewed here. Go reference: `gotoesdev/gotoes` d9c89c7. The first round failed at f068323 with findings 1 and 2. This pass checks both against 54af124 and reviews what changed since f068323 in this slice's crates: commits 83e8928 and 3252eb0. The files are `crates/gotoes-testkit/src/contract/{fault,faulty,faulty_store,faulty_stream}_tests.rs`, `crates/gotoes-testkit/src/next_within/tests.rs`, `crates/gotoes-testkit/tests/memory_store.rs`, `crates/gotoes-memorystore/src/traits/tests.rs` and `crates/gotoes-client/tests/client/query.rs`.

`scripts/check full` at 54af124 (checked out detached for the run, then `slice-TK2` restored): exit 0. All 2634 tests passed with none skipped. The PostgreSQL setup ran, and the docs and dependency checks passed.

## Earlier findings

### 1. A comment says the suite runs no writer beside its reader. Resolved.

`crates/gotoes-testkit/tests/memory_store.rs:40-42` now says the one case with a writer beside its reader (TestStreaming) spawns the writer, and that the writer runs while the reader awaits. That matches `all_stores.rs` (`tokio::spawn` of the writer, read beside it), the doc comment of `assert_all_stores` and the `MAPPING.md` row.

### 2. Copies of "the next item within a deadline" were neither replaced nor listed. Resolved.

- `crates/gotoes-memorystore/src/traits/tests.rs:95` now reads `gotoes_testkit::next_within(&mut events, DEADLINE).await`.
- `crates/gotoes-client/tests/client/query.rs:310` now reads `gotoes_testkit::next_within(&mut stream, Duration::from_secs(1)).await`. The one-second bound is kept, and there is no longer a second bound inside it.
- `TIDY.md` "2026-12-10, slice TK2" item 3 records both.

I grepped for `timeout(... next ...)` across `crates`. What remains is in the item 3 list:
- the `is_err()` reads in `gotoes-postgres`, which check that nothing comes;
- `next_if_within`;
- `gotoes-projection`'s `next_step`, which reads the loader's `next` and is not a stream.

The `deferred_start_tests.rs:106` read came in with E8's merge, not with this slice, and it also checks that nothing comes. The `MAPPING.md` `next_within` row and `TIDY.md:998` are now true.

## New since f068323

- **Faults** (`faulty_tests.rs`, `faulty_store_tests.rs`, `faulty_stream_tests.rs`). These are `RetryAsSuccess`, `RetryAsLaterSuccess`, `DetailOtherSeq`, `NamespaceReplaced`, `AggregateTypeReplaced` and `ErrorAtEnd`. Each does what its doc comment says:
  - `answered` turns an `EventAlreadyExists` carrying a sequence into `Ok(first)` or `Ok(first + 1)`.
  - `DetailOtherSeq` raises the detail's sequence by one.
  - The two replacements overwrite the namespace or aggregate type of each event read.
  - `ErrorAtEnd` yields `StoreClosed` in place of the end, then `None` (because `ended` is set).
- **Fault tests against Go.** `fault_tests.rs:311-320` checks these against Go `internal/testutil/eventstore_test.go`:
  - A retry answered as success with the first sequence is kept (`kept!`). This matches Go `:82-89`, whose HTTP branch accepts `NoError` with `seq2 == seq1`.
  - A later sequence, or a detail naming another sequence, is refused. This matches Go `:84-85` and `:88`.
  - The namespace and aggregate type are checked per event (Go `:133-136`, `:192-194`).
  - An error on the stream is refused (Go `require.NoError` on each `Next`).
  - Reading the third filtered event, and refusing a duplicate, are required (Go `require.Len(…, 3)`).
  - Another order is refused, and `NowAsHistorical` is kept because the stream reads from the beginning.

  All of these are test-only code in `*_tests.rs`. No library code and no public item changed.
- **`next_within` tests** (`next_within/tests.rs:121-161`):
  - The deadline counts from the first poll, not from the call. The item is due 1 s after it is made, the deadline is 700 ms, and the await comes 500 ms after the call, so the test fails if the deadline counted from the call. This is what the row says.
  - An item past half the deadline is still read, and a deadline that is part of a second is not rounded down.
  - The panic comes within 500 ms of a 50 ms deadline.

  The `SHORT` doc ("the stream's item is due 5 s later") matches its use at `:153`.
- No new `#[expect]` or `#[allow]`. Since f068323 there is no change to `public-items.txt`, `public-surface.txt` or `MAPPING.md` for `gotoes-testkit`.

## Findings

None open.
