Commit: 920e7c65fcf82794e15a0f1ecf9c504d3d3b60e8
Verdict: pass

Third confirm pass of the cold review of slice A2c. Round 1 failed 10c72f76 with five findings. The first confirm pass found all five fixed at fb3c261b. The second passed the merged head 231ec811 (this file's history has both). This pass reviews 920e7c65, a merge of origin/main at 4dc0204 (slice I2, founder decisions 31 and 32). Its first parent is fc150a41, which is 231ec811 plus two commits that change only `reviews/`.

`scripts/check full` at 920e7c65: exit 0 ("full gate passed"). The working tree was clean at that commit.

## The merge

- **`git diff 231ec81 920e7c6 -- . ':!reviews'` is main's change only.** It touches `Cargo.lock`, `MAPPING.md`, `PLAN.md`, `TIDY.md` and `crates/gotoes-protocol`. Nothing under `crates/gotoes` or `crates/gotoes-postgres` changes (`git diff --stat` on those two paths is empty).
- **This slice's code is intact.** `git diff 4dc0204 920e7c6` (the slice on top of the new main) and `git diff ba372f0 4cc0c96` (the slice on its base), outside `MAPPING.md`, `TIDY.md` and `reviews/`, are the same apart from `index` lines. The only other difference is two hunk offsets in `Cargo.lock`, where main added entries above the `ulid` lines. The gotoes-postgres swap (`src/append/prepared.rs`, and two lines of `public-surface.txt`) is therefore unchanged, and none of its tests changes.
- **This slice's rows and `TIDY.md` entry are intact.** The lines the slice adds and removes in `MAPPING.md` and `TIDY.md` against 4dc0204 are the same, line for line, as against ba372f0.
- **No conflict of meaning.** Main's `MAPPING.md` changes are the rows of `gotoes-protocol` and the `Seq` row's note. None of them names a row or item of this slice. Decisions 31 (protocol limits) and 32 (`i64` sequences in error bodies) concern `gotoes-protocol` and do not touch this slice's items. The protocol's `SeqRef` (the wire form of a reference, now checked by `CheckedBatch`) stays separate from `gotoes::EventSeqRef`'s payload JSON, as this slice's `EventSeqRef` row says.

## Findings

None.
