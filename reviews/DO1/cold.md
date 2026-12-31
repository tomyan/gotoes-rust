Commit: a56226795f8a964dcc982f6198bd40a0977df51e
Verdict: pass

Cold review of slice DO1, fifth confirm pass (base 51cd00f, Go 8fb72a1; no
Go counterpart, since Go has no wasm target).

## Since 8a5bc10

`git diff 8a5bc10 a562267` touches three files: `reviews/DO1/cold.md`,
`reviews/DO1/fidelity.md` (the committed reports) and one phrase of
`MAPPING.md:166`. No code, manifest, script or other document changed, so
the checks of the fourth pass at 8a5bc10 (merge resolution, `Instant` in
the crates that build for wasm, the factory commit, FACTORY.md, TIDY items
3 and 4) still hold.

## Earlier finding 1: answered

At 8a5bc10 the `gotoes::Instant` row (`MAPPING.md:166`) named "the memory
store's and the SQLite store's erasure loops" as code that names the type
through `gotoes`. Since slice LS1 neither store has an erasure loop of its
own. The row now says "`gotoes-localstore`'s erasure loop, which the memory
and SQLite stores share since slice LS1". That is true:
`crates/gotoes-localstore/src/lifecycle.rs:12` imports
`gotoes::{Clock, Instant}`, and the loop holds `Instant` at lines 154 and
174. Both stores use that loop through
`gotoes_localstore::{EraseExpired, Lifecycle}`
(`crates/gotoes-memorystore/src/lifecycle.rs:10`,
`crates/gotoes-sqlite/src/lifecycle.rs:11`, with
`impl EraseExpired for Shared<C>` at `gotoes-sqlite/src/lifecycle.rs:125`).
Nothing else in the row changed.

## Gate

I ran `scripts/check full` at a562267 in a scratch worktree with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. It exited 0 with "full gate
passed" ("wasm build" 44 s, "wasm lints" 9 s). I removed the worktree and
target directory afterwards.

## Findings

None.

## Earlier rounds

The first rounds and the confirm passes up to 1110a0c ended with their
findings answered, as the reports of those rounds record. The fourth confirm
pass, at 8a5bc10 after origin/main (slice LS1) was merged in, failed on one
finding: the `gotoes::Instant` row named the stores' erasure loops, which LS1
had moved into `gotoes-localstore`. a562267 answers it (above).
