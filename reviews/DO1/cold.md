Commit: 8a5bc10e54f1a7dc145235d306fd33e9b31ff903
Verdict: fail

Cold review of slice DO1, fourth confirm pass, after origin/main (slice LS1,
a71b896) was merged in (base 51cd00f, Go 8fb72a1; no Go counterpart, since
Go has no wasm target). Commits since 1110a0c: d6f70f7 (reports), fee4cf1
(merge), ced622c (factory), 8a5bc10 (TIDY items 3 and 4).

## Merge resolution

`git show --cc fee4cf1` shows one combined hunk, in
`crates/gotoes-localstore/src/lifecycle.rs`: `use std::time::Instant;` and
`use gotoes::Clock;` become `use gotoes::{Clock, Instant};`. Nothing else
in the file differs from main. The two conflicted files
(`gotoes-memorystore` and `gotoes-sqlite` `src/lifecycle.rs`) take main's
side, so `git diff a71b896 8a5bc10 -- crates` does not touch them.

I compared the changed lines of `git diff a71b896 8a5bc10 -- crates` with
those of `git diff 51cd00f 1110a0c -- crates`. They are the same, except
that the two lifecycle files of the stores are replaced by the localstore
one, which makes the same import change. The gotoes, gotoes-testkit,
manifest and public-surface changes match line for line. No LS1 change was
lost or altered.

## Instant in the crates that build for wasm

In the library code of gotoes, gotoes-localstore, gotoes-memorystore,
gotoes-sqlite and gotoes-testkit, every `Clock::instant` reading is held as
`gotoes::Instant`: `gotoes/src/clock.rs`, `gotoes-localstore/src/lifecycle.rs:12,154,174`,
`gotoes-testkit/src/clock.rs:12,69,94,187`. Since LS1, memorystore and
sqlite call `instant()` nowhere outside tests. The `std::time::Instant` uses
that remain are in test files (localstore `lifecycle/tests.rs:243`,
memorystore `live/race_tests.rs`, `live/start_tests.rs`, `lifecycle/tests.rs`,
sqlite `open/tests/lock_tests.rs`, testkit `clock/tests.rs`,
`contract/fault_tests.rs`). TIDY item 5 covers these. The other case is
`gotoes-testkit/src/contract/resolved_start.rs:131`, which measures real time
and holds no clock reading.

Variant: with localstore's lifecycle put back to `std::time::Instant`, the
wasm build of gotoes-localstore fails (E0308, mismatched types), so the
build stage refuses it.

## Gate

I ran `scripts/check full` at 8a5bc10 in a scratch worktree with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. It exited 0 with "full gate
passed" ("wasm build" 4 s, "wasm lints" 2 s, both with
`-p gotoes -p gotoes-localstore`). `cargo build -p gotoes-memorystore -p
gotoes-sqlite -p gotoes-testkit --target wasm32-unknown-unknown` also
exits 0, which confirms TIDY item 3's statement.

## Factory commit, FACTORY.md, TIDY

ced622c adds `-p gotoes-localstore` to both stages and updates the header
comment and the stage comment of `scripts/check`, as well as FACTORY.md:28,
54 and 55. All of these statements are true. 8a5bc10 rewrites TIDY items 3
and 4 to match: true. Item 4's "`gotoes-sqlite` names no `Instant` of its
own" holds for library code.

## Findings

1. MAPPING.md:166 (the `gotoes::Instant` row, a DO1 row) is no longer true
   after the merge. It says the type is re-exported "so that a crate
   implementing or calling `Clock` (`gotoes-testkit`'s `ManualClock`, the
   memory store's and the SQLite store's erasure loops, the Durable Object
   adapter) names the type through `gotoes`". Since LS1 neither store has an
   erasure loop. The loop is `gotoes-localstore`'s
   (`crates/gotoes-localstore/src/lifecycle.rs:152`), which is now the crate
   that names `gotoes::Instant` (line 12). Neither `gotoes-memorystore/src`
   nor `gotoes-sqlite/src` calls `instant()` outside tests (`git grep
   '\.instant()'`). The fix: the row names gotoes-localstore's erasure loop
   in place of the two stores' loops. The item itself is unchanged. The
   LS1 rows in Area L (MAPPING.md:395-396) do not name an Instant type,
   because `erase_expired_every_interval` and `next_due` are private, so
   they need no change.

No other finding. The merge adds no public item, no `#[expect]` or
`#[allow]`, and relaxes no check.

## Earlier rounds

- Round 1 (fail at a686ed5): FACTORY.md claimed the wasm build catches
  `std::time::Instant`. Corrected at 255feb0. The lints stage was added
  later.
- First confirm pass (pass at 255feb0): no findings.
- Second confirm pass (fail at 06add36): the wasm lints stage did not check
  its set-up, the build-stage sentences were lost from FACTORY.md, and a
  header note. All answered at 1110a0c.
- Third confirm pass (pass at 1110a0c): no findings. The root-owned
  `/clippy.toml` left by an earlier round is still outside the repository
  for the lead to delete.
- This pass (fail at 8a5bc10): finding 1 above, a statement made untrue by
  the merge.
