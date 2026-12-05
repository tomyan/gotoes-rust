Commit: 0cf83ddab552b5b0293bbb1dc4def1996ab98697
Verdict: pass

Cold review of slice A8, confirm pass on the merge commit 0cf83dd. Its parents are 912da81 (slice-A8) and 7c6238d (origin/main, with slice C2). The previous pass was on fba54fa. Go is at d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` on 0cf83dd exited 0: "full gate passed", 1195 tests run, 1195 passed, in 14.8 s. Nothing else was running on the machine.

## What the merge changes for A8

Nothing.

- **Code.** `git diff fba54fa 0cf83dd -- crates/gotoes` is empty, so A8's code, tests, `public-items.txt` and `public-surface.txt` are as passed at fba54fa.
- **`MAPPING.md`.** The section "Store and stream traits, and the clock (slice A8)" is byte for byte the same at fba54fa and 0cf83dd (same md5 sum). Outside it, the only line removed is the row `authorise.Client`, ..., "not yet mapped", which C2 replaces with its own sections. A8's other rows are untouched: `StreamState` and `StreamPosition`, `StoreError`, `HealthReporter`, and the erasure rows.
- **`TIDY.md`.** The section "2026-12-05, slice A8" is byte for byte the same (same md5 sum). C2 adds its own section.
- **Dependencies.** `Cargo.lock` and `crates/gotoes-authorise/Cargo.toml` change only `gotoes-authorise`'s own dependencies: `serde_json` becomes a normal dependency, and `time` is added as a development dependency.

## Earlier findings

1. **The back-off cap:** resolved at 6d59a54, unchanged.
2. **`EventBatch::prepare` preparing the whole batch at once:** resolved at 6d59a54, kept with the `BatchContext` argument at fba54fa, unchanged.

## Findings

None.
