Commit: 03274ba072be270ef20f2c107230bd00e8061b80
Verdict: pass

Third-round fidelity review of slice Q2, against gotoesdev/gotoes at `d9c89c7`. The second round, at `440909b`, passed. This round reads `git diff 440909b 03274ba -- . ':!reviews'`: six files, 76 lines added, 6 removed. The review checks three things: that no ported Go test was removed or weakened since round 2, that the new tests say they are new, and that the suite passes.

## Go tests and their status

The table of rounds 1 and 2 stands. No Go test file of the slice gained or lost a port in this diff.

| Go test | Status at 03274ba |
| --- | --- |
| Every Go test and table case of rounds 1 and 2 | Unchanged: the diff removes no test line and edits no existing assertion. It only appends three tests. |
| `TestWatermark_*` ports in `watermark_read_tests.rs` (lines 86, 109, 141, 155, 172) | Ported, unchanged. The diff only appends a test after them. |
| `TestStore_QueryEvents_Pagination` (latest 3 of 10) | Ported, unchanged, and passes with the new `to_seq` bound on the watermark advance. |

## Findings

1. **No ported Go test was removed or weakened.** Every removed line in the diff is in `MAPPING.md`, `TIDY.md` or the library file `crates/gotoes-postgres/src/ordered_reader/start.rs` (a doc comment and the advance loop). No test file loses a line.

2. **The library change follows Go.** A historical `LatestN` read now stops advancing its watermark once it reaches the read's `to_seq`. Go's `nextBatch` (`postgresstore/ordered_reader.go` at `d9c89c7`, lines 189-201) stops the same way: it returns once `r.watermark >= limit`, where `limit` is the `ToSequence` bound. The doc comment cites `nextBatch`. The `MAPPING.md` PostgreSQL `LiveStart` row and `TIDY.md` "2026-12-18, slice Q2" item 3 now say the same.

3. **Each new test says it is new.**
   - `historical_start_tests.rs` `given_an_append_held_above_the_to_seq_then_the_window_does_not_wait_for_it`: the file header says that no Go test is ported (`GO-FINDINGS.md` 31) and that each case is new.
   - `watermark_read_tests.rs` `given_a_table_without_a_checkpoint_when_a_latest_n_read_starts_then_it_records_one`: this file holds Go watermark ports, so the test has its own comment, "New (slice Q2; adversary, N4)". It does not claim to port a Go test.
   - testkit `fault_tests/window_tests.rs` `each_delivery_refuses_a_wrong_start`: the file header says "Not in Go: Go has no window". The test's comment gives its source (adversary, slice Q2, K6, K2 and K1).

4. **No new test asserts behaviour without a source.** The `to_seq` test asserts the bound from finding 2. The checkpoint test asserts that a `LatestN` read records a checkpoint after it advances from the persisted watermark. This follows `TIDY.md` item 3 (the latest N are chosen after the watermark advances) and Go's checkpointing of a contiguous advance. The kit test asserts that the window suite rejects a store whose start is reported but wrong. This is the kit's own check, under decision 90.

5. **The suite passes.** In a scratch worktree at `03274ba`, with its own target directory and `CARGO_BUILD_JOBS=2`: `cargo nextest run --workspace --all-targets --no-tests=fail` under a 120 s timeout exited 0, with "3007 tests run: 3007 passed (1 slow), 0 skipped" in 28.4 s. All three new tests are in the run. `cargo test --workspace --doc` exited 0. The worktree was removed afterwards.
