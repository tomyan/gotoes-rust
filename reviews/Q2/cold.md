Commit: c3af98612fe41ad90a0644e6971e601c43e76e07
Verdict: pass

Third confirm pass of the cold review of slice Q2, on the merge commit c3af986, which merges origin/main at c6b0e14 (slice S2) into slice-Q2 at 6df7c02. The second confirm pass, at 03274ba072be270ef20f2c107230bd00e8061b80, passed; its text follows under "Second confirm pass, at 03274ba".

## The merge

- `git diff 03274ba c3af986 -- . ':!reviews'` changes `FACTORY.md` (one line), `TIDY.md` and `spec/` only. No file under `crates/`, no `MAPPING.md` row and no file of the gate changes.
- `git diff 6df7c02 c3af986` (the merge against its Q2 parent) has the same file list and line counts as `git diff b68b223 c6b0e14` (main's change since the merge base), and only adds lines. So the merge brings main's change and nothing else.
- `git diff c6b0e14 c3af986 -- TIDY.md` only adds lines: the section "2026-12-17, slice S2" is kept as main has it. The section "2026-12-18, slice Q2" is kept whole, with item 8 and the "Finished at `03274ba`" line from 6df7c02. Both sections are kept, S2's first, in date order.
- The rest of `git diff 03274ba c3af986 -- TIDY.md` is 6df7c02's own change (item 8, the adversary's survivors T2 and T4, and the "Finished at" line), a `docs:` change to TIDY.md only.
- Nothing from Q2 is lost or changed by the merge.

Gate: I ran `scripts/check full` in a scratch worktree at c3af986, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=2. It exited 0 ("full gate passed"): 3007 tests run, 3007 passed, 0 skipped, test stage 23.3 s. I then removed the worktree and its target directory.

## Findings at c3af986

Findings 1 to 6 below stay fixed: the merge changes no file they concern. No new finding.

## Second confirm pass, at 03274ba
Second confirm pass of the cold review of slice Q2. The first confirm pass, at 440909b35c1b6f64765cf9762d804c74091125b5, failed with two new findings (5 and 6). Findings 1 to 4 were confirmed fixed at that commit. This pass reads `git diff 440909b 03274ba -- . ':!reviews'` against findings 5 and 6, and checks that the change adds no new fault. There is no Go reference for the window itself (`GO-FINDINGS.md` 31). The reference is founder decision 90, the approved rows in MAPPING.md for slice Q2, and Go `gotoesdev/gotoes` d9c89c7 (`nextBatch`) for the historical read's batches.

Gate: I ran `scripts/check full` in a scratch worktree at 03274ba, with its own CARGO_TARGET_DIR. It exited 0: 3007 tests run, 3007 passed, 0 skipped, test stage 23.7 s. I then removed the worktree and its target directory.

## Earlier findings

1. **Fixed** (confirmed at 440909b). The change below still selects the latest N at or below the advanced watermark, so the window holds every event the read delivers.
2. **Fixed** (confirmed at 440909b; untouched since).
3. **Fixed** (confirmed at 440909b; untouched since).
4. **Fixed** (confirmed at 440909b). The new fault test `each_delivery_refuses_a_wrong_start` (`crates/gotoes-testkit/src/contract/fault_tests/window_tests.rs`) checks that `StartAboveByOne` fails `MoreThanN` and `NoneStored` on both deliveries. It passes in the gate.
5. **Fixed.** `crates/gotoes-postgres/src/ordered_reader/start.rs:57-60` (`latest_n_start`) now advances only while the watermark is below `to_seq`, when the read has one. That is the same bound as the batch loop (`ordered_reader.rs`, `next_batch`: `if limit > 0 && self.watermark >= limit`) and Go's `nextBatch`.
   - No wait above `to_seq` is left. Within one `advance_watermark`, only the missing sequence directly above the advance's starting point waits (`store/contiguity.rs`, `pass_gaps_below`: `wait = self.watermark == self.from`). The later sequences are filled without waiting, and the advance stops at the first one it cannot fill. So the advance that crosses `to_seq` does not wait on anything above it, and no further advance is made.
   - An advance can move the watermark past `to_seq`. The read still selects nothing above `to_seq`, because `start_below` lowers the query's `to_seq` to the smaller of `to_seq` and the bound (`ordered_reader/live.rs`, `lowered`). Then `end_at_window` bounds the read at the smaller of `to_seq` and the window's last sequence.
   - When the persisted watermark is already at or above `to_seq`, no advance is made. The selection is again bounded by `lowered`.
   - When nothing is visible before `to_seq` is reached, the loop ends at `Ended` as before.
   - The new test `given_an_append_held_above_the_to_seq_then_the_window_does_not_wait_for_it` (`database_tests/read_tests/historical_start_tests.rs`) is the case I probed in the first confirm pass. I ran it under nextest against both versions of `start.rs`:
     - with 440909b's `start.rs`, it fails with `in time: Elapsed(())`;
     - with 03274ba's `start.rs`, it passes.
6. **Fixed.** The PostgreSQL row (MAPPING.md line 239, `impl gotoes::LiveStart for gotoes_postgres::QueryStream<C>`) no longer says "so that no other read is made". It now says what the code does on a historical read: the watermark advances from the persisted one, as the batches do, until nothing more is visible or it reaches `to_seq`, and the latest `n` are selected at or below it. It also says that this departs from Go. The row is still marked `proposed`. TIDY.md "2026-12-18, slice Q2" item 3 says the same and marks the row change for the founder.

## New findings

None.

## Checked without a finding

- `given_a_table_without_a_checkpoint_when_a_latest_n_read_starts_then_it_records_one` (`watermark_read_tests.rs`): this test checks what its comment says. The `LatestN` start sets `anchored` before it advances, so each advance that moves the watermark calls `record_if_anchored` (`ordered_reader.rs`, `advance`).
- The doc comment of `latest_n_start` is true of the code. The comment on `start` ("as its batches would") is also still true, because the batches stop at `to_seq` too.
- The diff adds or changes no public item.
