Commit: 6596e54aa3764df15ec1239d73a9d1e384d948a1
Verdict: pass

Cold review of slice A8, confirm pass on 6596e54. It holds b2bef91, which renames `EventStore::get_event_by_seq` to `event_by_seq`, and a merge of origin/main 9dfc22e (tidy-T6 and a factory commit to `scripts/check`). The previous review, a fail on 7f39cd6, is committed at c97b930. Go is at d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` on 6596e54 exited 0: "full gate passed", 1316 tests run, 1316 passed, in 14.0 s. It includes the new "feature forms" stage the factory commit adds.

## Earlier findings

1. **The back-off cap:** resolved at 6d59a54, unchanged.
2. **`EventBatch::prepare` preparing the whole batch at once:** resolved at 6d59a54, unchanged.
3. **`get_event_by_seq` keeping Go's `Get` (cold review of 7f39cd6):** resolved.
   - **The rename is the whole change to `gotoes`.** `git diff 7f39cd6 6596e54 -- crates/gotoes` holds only it:
     - the trait method in `crates/gotoes/src/store.rs:102`, now `fn event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, Self::Error>> + Send`;
     - the two test store implementations and their callers (`src/store/tests.rs`, `tests/public_api_store.rs`);
     - `public-surface.txt`.
   - **No old name is left.** No `get_event_by_seq` remains in the tree.
   - **The row matches the code.** The row (`MAPPING.md:141`) has the new name and gives the reason, C-GETTER under decision 0.
   - **M1's row is now true.** M1's row `MAPPING.md:183` says the trait settles the name and `MemoryStore::event_by_seq` follows it, and it does.
   - **`TIDY.md` item 13 is accurate.** In "2026-12-05, slice A8" (`TIDY.md:388`), it answers M1's item 8. The memory store's other methods already have the trait's names: `add_event`, `add_event_batch`, `query_events` and `erase_aggregate_events`.

## The merge of 9dfc22e

It touches no A8 file in `crates/gotoes`. A8's `MAPPING.md` section and its `TIDY.md` section are as reviewed above.

## Findings

None.
