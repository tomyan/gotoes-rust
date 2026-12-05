Commit: 7f39cd634d8989fba3724a1a8c860e554a430c97
Verdict: fail

Cold review of slice A8, confirm pass on the merge commit 7f39cd6. Its parents are 96ef879 (slice-A8) and ea462d8 (origin/main, with factoring review 53fe24a and slice M1). The previous pass was on 0cf83dd. Go is at d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` on 7f39cd6 exited 0: "full gate passed", 1318 tests run, 1318 passed, in 12.1 s.

## The merge's resolution

- **Code.** `git diff 0cf83dd 7f39cd6 -- crates/gotoes` is empty, so A8's code, tests and public surface are as passed.
- **A8's section of `MAPPING.md`.** "Store and stream traits, and the clock (slice A8)" (`MAPPING.md:125-163`) is line for line what it was at 0cf83dd. M1's "Area M" follows it, before Area C.
- **The erasure rows.**
  - `MAPPING.md:430` keeps A8's row for `gotoes.EraserStore` implemented by the PostgreSQL store.
  - The memory store's erasure row beside it (`:431`) now points to section "Store core (slice M1)".
  - Neither row loses text the other had.
- **`TIDY.md` "2026-12-05, slice A8", item 12** (`TIDY.md:387`) is accurate:
  - M1 has its own `AggregateScope` and `EraseScopeError` (`MAPPING.md:185`, `:187`), with the same refusal and texts as `gotoes::EraseScope::new` and `gotoes::EraseScopeError`.
  - It agrees with M1's own item 2 and with founder decision 48, which replace M1's types with A8's in the slice that implements the traits on the memory store.
- **Factoring finding 69.** `error.rs` holds 172 lines at 7f39cd6, below the 300 the finding names; 85d2e9f moved the kinds and the trait out of it.

## Earlier findings

1. **The back-off cap:** resolved at 6d59a54, unchanged.
2. **`EventBatch::prepare` preparing the whole batch at once:** resolved at 6d59a54, kept with `BatchContext` at fba54fa, unchanged.

## Findings

### 1. `EventStore::get_event_by_seq` keeps Go's `Get` prefix, which the merged rows now contradict

- **A8's trait method.** The method is `fn get_event_by_seq(&self, seq: Seq)` (`crates/gotoes/src/store.rs:102`, row `MAPPING.md:141`). It keeps Go's `GetEventBySeq` prefix.
- **The idiom.** Rust's API guidelines (C-GETTER) leave out `get_`. Slice M1's rows review found this (`reviews/M1/rows.md:14`, finding 7), and M1 named its method `MemoryStore::event_by_seq` (`crates/gotoes-memorystore/src/query.rs:69`).
- **The contradiction.** Now that main is merged, the rows do not agree:
  - M1's row `MAPPING.md:183` says of `event_by_seq`: "slice A8's trait settles the name for every store, and this one follows it". It does not follow it: the trait's name is `get_event_by_seq`.
  - `TIDY.md:434` ("2026-12-05, slice M1", item 8, "Lead, for slice A8") asks A8 to settle these names, with the traits' names winning. A8's row and `TIDY.md` section say nothing about it.
- **Why it fails the review.** This is review item 4 (a Go-style name) and item 7 (a statement the code does not bear out). The rows review passed the row, but an approved row that keeps Go's shape is still a finding.
- **The fix is one of:**
  - rename the trait method to `event_by_seq`, in `store.rs`, the row, the tests and `public-surface.txt`, which matches M1 and C-GETTER;
  - or state in A8's row why `get_` is kept, answer M1's item 8 in A8's `TIDY.md` section, and correct M1's row 183, which then has to rename its method when it implements the trait.

  Either way it is a change to a public row, for the founder.
