Commit: 1110a0cb61131ac5e434246d7b9b186da71e851f
Verdict: pass

Cold review of slice DO1, third confirm pass (base 51cd00f, Go 8fb72a1; no
Go counterpart, since Go has no wasm target). `git diff 06add36 1110a0c`
touches `scripts/check`, FACTORY.md and the committed reports
(`reviews/DO1/cold.md`, `reviews/DO1/fidelity.md`). No code, test, manifest,
lock file, `rust-toolchain.toml` or MAPPING.md has changed since 255feb0
(`git diff --stat 255feb0 1110a0c` on those paths is empty). I read the whole
slice `git diff 51cd00f 1110a0c` again, briefly.

## Gate

I ran `scripts/check full` in a scratch worktree at 1110a0c, with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. It exited 0 and ended with
"full gate passed" ("wasm lints" took 12 s).

I also ran the stage by itself: the `wasm_lints` function copied from
`scripts/check` into a `set -euo pipefail` script and called inside
`if !`, as `stage` calls it. Every path wrote only inside the scratch
directory:

- `TMPDIR` set to a missing directory under the scratch directory: mktemp
  fails, and the stage fails. Nothing was written to `/`: `/clippy.toml`,
  left by the earlier round, still has its 17:32 timestamp and the same
  size, and the missing directory was not created.
- Run from a directory with no `clippy.toml`, so the write fails: the stage
  fails, and the temporary directory under `TMPDIR` is removed.
- At the commit: the stage passes, and the temporary directory is removed.
- `clock.rs` with `use std::time::Instant;` (V8): refused with "use of a
  disallowed method `std::time::Instant::now`". With the file restored, the
  stage passes again.

## Earlier findings at 06add36

1. Answered. The wasm lints stage did not check its set-up. Now
   `scripts/check:66` is `conf=$(mktemp -d) || return 1`, `:67` returns 1
   unless `conf` is a non-empty directory, and `:68-77` put the write
   inside `if !` (`cat clippy.toml && cat <<'TOML'`). On failure the stage
   removes `conf` and returns 1. I tested this as described above.
2. Answered. The build-stage sentences (`rust-toolchain.toml`, "It builds;
   it runs nothing", the 12.2 s / 39 s / 0.1 s figures, and "Only `gotoes`
   is built") are back in the wasm build entry, at FACTORY.md:54. The lints
   entry (line 55) now ends with its own timing and a sentence about the
   temporary directory. That sentence is true: the directory is removed on
   every path that creates it, and a failure to create or write it fails
   the stage.
3. Answered. The header (`scripts/check:7`) and the levels table
   (FACTORY.md:28) now say "built and linted for wasm32".

## New findings

None. The change adds no public item, no `#[expect]` or `#[allow]`, and
relaxes no check.

The root-owned `/clippy.toml` from the earlier round is still on disk. It
is outside the repository and the gate does not read it (`cargo clippy`
reads the workspace's own `clippy.toml`, and the stage passes
`CLIPPY_CONF_DIR`). The lead still has to delete it.

## Earlier rounds

- Round 1 (fail at a686ed5): FACTORY.md claimed the wasm build catches
  `std::time::Instant` in place of `gotoes::Instant`. Corrected at 255feb0.
  The lints stage added later refuses V8 and V8d. V8b and V9 are recorded
  in TIDY.md "2026-12-31, slice DO1", items 9 and 12. Notes on the
  getrandom floor (item 10), the native test without `cfg` (item 11) and
  the unchecked research citations are unchanged.
- First confirm pass (pass at 255feb0): no findings. The library code has
  not changed since then, so those checks still hold. `Clock::instant`
  returns `gotoes::Instant`, re-exported from web-time. The wasm-only
  features sit in the wasm32-unknown target table. The only new public
  item matches its row.
- Second confirm pass (fail at 06add36): findings 1 and 2, and note 3, as
  listed above. All three are answered at 1110a0c.
