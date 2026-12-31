Commit: 06add3608da7ef659f808631bac047cd97cac290
Verdict: fail

Cold review of slice DO1, second confirm pass (base 51cd00f, Go 8fb72a1; no
Go counterpart, since Go has no wasm target). Since 255feb0 no code, test,
manifest, lock file or MAPPING.md changed: `git diff 255feb0 06add36` touches
`scripts/check` (a "wasm lints" stage, factory commit 2aab725), FACTORY.md
(the stage's entry), TIDY.md ("2026-12-31, slice DO1" items 9 and 12) and
`reviews/DO1/adversary.md`. The whole slice `git diff 51cd00f 06add36` was
read again.

## Gate

`scripts/check full` was run in a scratch worktree at 06add36, with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`: exit 0, ending "full gate
passed"; "wasm build" 50 s, "wasm lints" 10 s in a target directory that
already held the wasm build.

The stage was also run by itself (the function copied from `scripts/check`,
called inside `if !`, as `stage` calls it):

- at the commit: passes, and leaves no directory in `/tmp`; warm, 1.1 s and
  0.7 s.
- `clock.rs` with `use std::time::Instant;`: fails (`disallowed method
  std::time::Instant::now`), and the failure reaches the caller (the status
  is kept and returned after `rm -rf`).
- a library function calling `std::time::SystemTime::now()`: fails.
- back at the commit after each variant: passes. No stale result.

So the stage runs what FACTORY.md says, the generated configuration is the
root `clippy.toml` plus a valid `disallowed-methods` array (the root file has
no `disallowed-methods` key, so there is no duplicate key), the clippy
failure propagates, and the temporary directory is removed on the normal
path.

## Findings

1. `scripts/check:65` (`conf=$(mktemp -d)`) and `:66-72` (the write to
   `"$conf/clippy.toml"`): failures are not checked. The stage runs inside
   `stage`'s `if !`, where `set -e` does not stop the function, as the
   comment above `run_tests` (`scripts/check:30-31`) says and as `run_tests`
   handles with an explicit `|| return 1`. When `mktemp -d` fails, `conf`
   is empty, the configuration is written to `/clippy.toml`, clippy runs
   with `CLIPPY_CONF_DIR=""`, and `rm -rf ""` removes nothing, so a file is
   left at the filesystem root. Measured: running the stage with
   `TMPDIR=/nonexistent` as root created `/clippy.toml` (17:32:32 UTC,
   holding the generated configuration), and it is still there. The review
   tool refused its removal; the lead has to delete it. As a user who
   cannot write to `/`, the write fails silently and clippy runs without the
   `disallowed-methods` list. Whether it then passes depends on how clippy
   reads an empty `CLIPPY_CONF_DIR`, which I did not measure. Either way the
   stage carries on after a failure instead of failing hard. Fix:
   `conf=$(mktemp -d) || return 1`, and return a failure (after removing
   `conf`) when the write fails.

2. FACTORY.md:54-55: when the wasm build entry was split, its last sentences
   moved into the "wasm lints" entry. Line 55, after the lints stage's own
   timing ("about 10 s ... 1 s warm"), goes on with "`rust-toolchain.toml`
   lists the target ... It builds; it runs nothing ... Measured on slice
   DO1's head, 4-core container: 12.2 s with `target/wasm32-unknown-unknown`
   deleted ..., 39 s in a new target directory ..., 0.1 s warm. Only
   `gotoes` is built ... the Durable Object adapter slices add their crates
   to the stage". Those statements describe the build stage: they were
   measured with `cargo build`, and the 0.1 s warm figure contradicts the
   lints stage's own "1 s warm" two sentences earlier. Line 54 (the build
   stage) no longer gives its timing, how the target is installed, or which
   crates it builds. Compare `git show 2aab725 -- FACTORY.md`. Fix: move
   those sentences back to line 54.

3. `scripts/check:5-6` (the header: "full ... gotoes built for wasm32") and
   FACTORY.md:28 (the levels table: "`gotoes` built for wasm32") do not
   mention the new lints stage that `full` now runs. This is minor, but both
   now say less than the level does.

## TIDY.md entries

- Item 9 is true: V8 and V8d are refused by the stage (I checked V8d's
  equivalent, above); V9 is not refused, since the call is inside `time`,
  which clippy does not lint for a dependent crate. "Slice DO1's second
  `factory:` commit" is 2aab725 (the first is 11093b4).
- Item 12 matches the adversary's report at 33c625f (V9 and V8b, class
  (a), capped). V8b's reasoning holds: with `lib.rs` re-exporting
  `std::time::Instant` and `clock.rs` keeping `web_time::Instant`, nothing
  in `gotoes` calls the standard library's `now`. The proposed test (name
  the type as `crate::Instant` in `clock.rs`) would turn V8b into V8, which
  the stage refuses.

## Earlier rounds

- Round 1 (fail at a686ed5), finding 1: FACTORY.md claimed the wasm build
  stage catches `std::time::Instant` in place of `gotoes::Instant`.
  Corrected at 255feb0, and still true at 06add36 (line 54 now says what the
  build does not catch). The new lints stage partly closes the gap: V8 and
  V8d are refused, and V8b and V9 are left in TIDY.md items 9 and 12.
  Notes 2 to 4 (getrandom floor, item 10; native test without `cfg`, item
  11; research citations unchecked) are unchanged and still recorded
  truly.
- Confirm pass (pass at 255feb0): nothing found then. The library code is
  unchanged since that pass, so the earlier checks still hold:
  `Clock::instant` returns `gotoes::Instant`, re-exported from web-time;
  the wasm-only features sit in the wasm32-unknown target table; the only
  new public item matches its row; there is no `#[expect]` or `#[allow]`.

The verdict is fail because of findings 1 and 2: the gate's stage does not
fail hard when its set-up fails, and FACTORY.md's lints entry gives
statements about the build stage as if they were about the lints stage.
