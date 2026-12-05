Commit: 210248dc5cc4306dc1d9652172a3b059434a4769
Verdict: pass

# Test adversary, slice M1, confirm pass on the merge of main

Reviewed 210248d, the merge of origin/main (7c6238d, slice C2) into slice M1.
This pass is not a new search.

## What changed

From 4ebe992 to 210248d:

- `crates/gotoes-memorystore` is unchanged (`git diff 4ebe992 210248d --
  crates/gotoes-memorystore` is empty).
- `crates/gotoes`, which the memory store depends on, is unchanged.
- The root `Cargo.toml` is unchanged.
- `Cargo.lock` changes in one line: `time` added to `gotoes-authorise`'s
  dependencies.
- Outside these, only `crates/gotoes-authorise`, `MAPPING.md`, `TIDY.md`
  and `reviews/` changed.

The code the memory store builds from is therefore the code reviewed at
4ebe992.

## Tests

In a scratch worktree at 210248d, `cargo nextest run -p gotoes-memorystore`
ran 123 tests, and all 123 passed.

## Verdict

Every attempt is still refused: the round-1 and round-2 survivors, and those
of the confirm passes (1 to 17), as listed in the report on 4ebe992
(committed in the slice's history). No class (a) or (b) variant passes, and
no class (c) variant passed in any round.
