Commit: a686ed5cdb54f2c1897754a3b26ac795940fda4a
Verdict: fail

Cold review of slice DO1 (base 51cd00f, Go 8fb72a1; no Go counterpart, since
Go has no wasm target). Scope: `git diff 51cd00f a686ed5`, the `MAPPING.md`
rows changed in db67e68 and f853c6e, `TIDY.md` "2026-12-31, slice DO1",
FACTORY.md, scripts/check, rust-toolchain.toml and the research report.

## Gate

`scripts/check full` was run in a scratch worktree at a686ed5, with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Exit 0, ending
"full gate passed"; the "wasm build" stage took 39 s cold.

## Does the wasm build stage fail on a regression

Each variant was built in the scratch worktree with the stage's command
(`timeout --foreground 300 cargo build -p gotoes --target wasm32-unknown-unknown --quiet`),
then reverted:

| Variant | Exit | Caught |
|---|---|---|
| getrandom's `wasm_js` line removed from `crates/gotoes/Cargo.toml` | 101 (getrandom's `compile_error!`) | yes |
| `std::time::Instant` in place of `web_time::Instant` (`crates/gotoes/src/clock.rs:14`, `crates/gotoes/src/lib.rs:105`) | 0 | no |
| time's `wasm-bindgen` line removed from `crates/gotoes/Cargo.toml` | 0 | no |

## Findings

1. FACTORY.md:54 says something the stage does not do (item 7). It says that,
   without the stage, "a change that breaks the build there (a dependency
   that needs the operating system, `std::time::Instant` in place of
   `gotoes::Instant`) would otherwise pass", which implies the stage catches
   the second case. It does not: `std::time::Instant` is defined on
   wasm32-unknown-unknown and fails only when `Instant::now()` runs, so
   putting it back as `Clock::instant`'s type still builds (variant 2 above,
   exit 0). Taking out time's `wasm-bindgen` feature also builds (variant 3);
   `OffsetDateTime::now_utc()` would panic only at run time. The stage
   protects getrandom's backend and dependencies that do not compile on the
   target. Nothing in the gate protects decision 95's type or decision 107's
   time feature: the new native test
   (`crates/gotoes/tests/clock.rs:45`) passes with either type, since the two
   are the same type on native. FACTORY.md should stop giving
   `std::time::Instant` as an example of what the stage catches, and should
   say which regressions it does not catch (run-time panics on the target,
   since nothing runs there). A check that does catch them is for the lead
   to decide; it is not proposed here.

## Notes (do not change behaviour or the public API; no effect on the verdict)

2. `Cargo.toml:13` asks for `getrandom = "0.3"`. The statement "an
   application needs no `--cfg getrandom_backend` flag" (the slice DO1
   dependencies row in `MAPPING.md`; the comment at
   `crates/gotoes/Cargo.toml:24-26`) holds only from 0.3.4: in 0.3.0 to 0.3.3
   the feature alone gives getrandom's `compile_error!` (getrandom-0.3.4
   CHANGELOG.md, "[0.3.4]"; `src/backends.rs:188-201`). The row qualifies it
   as "the version in `Cargo.lock`", so it is true for this workspace, which
   the Durable Object adapter will join. An application outside the
   workspace whose lock file holds an earlier 0.3 release would need the
   flag, or a `cargo update`. Raising the minimum to `"0.3.4"` would make the
   statement true everywhere; that is a change to a dependency line, for the
   lead.

3. `crates/gotoes/tests/clock.rs:45`: the test is named
   "given_a_native_target" but has no `cfg` limiting it to native targets.
   It only ever builds for native today (no wasm test runner is set up). If
   one is added, this file stops compiling on wasm32 (the
   `let read: std::time::Instant = SystemClock.instant();` line), not only
   this test failing.

4. The research report (`docs/research/2026-12-31-workers-rs.md`) cites
   `worker` 0.10.0 source by line. That crate is not in the local registry
   and the session has no network access to it, so its citations were not
   checked against source here. Its claims are not used by any code in this
   slice; TIDY.md item 7 sends them to the adapter slice.

## Checked and found correct

- Requirement 1: `Clock::instant` returns `web_time::Instant`
  (`crates/gotoes/src/clock.rs:14, 53, 84, 100, 116`), re-exported at
  `crates/gotoes/src/lib.rs:105`. `ManualClock` (`crates/gotoes-testkit/src/clock.rs:12, 69, 94, 187`),
  and the memory store's and the SQLite store's erasure loops
  (`crates/gotoes-memorystore/src/lifecycle.rs:11`,
  `crates/gotoes-sqlite/src/lifecycle.rs:12`) follow it. The changes in
  gotoes-sqlite and gotoes-memorystore are the `use` lines alone. No other
  `std::time::Instant`, `SystemTime` or `tokio::time` use remains in
  `crates/gotoes/src` outside tests, apart from `SystemClock::sleep`.
  web-time 1.1.0 `src/lib.rs:140-141` re-exports `std::time::*` off
  `all(target_family = "wasm", target_os = "unknown")`, so native types are
  unchanged.
- Requirement 2: the two features are in
  `[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]`
  (`crates/gotoes/Cargo.toml:31-33`). The native dependency and feature tree
  of the workspace (`cargo tree --workspace -e normal,build,features`) differs
  from the base only by `web-time v1.1.0` and its `default` feature. No
  `js-sys` or `wasm-bindgen` appears natively. `Cargo.lock` gains only
  `js-sys`/`wasm-bindgen` edges for getrandom 0.3.4 and time, plus `web-time`
  under gotoes. web-time was already locked through ulid, as the row says.
- `SystemClock`'s `# Panics` text (`crates/gotoes/src/clock.rs:69-73`)
  matches tokio 1.54.1: `src/time/sleep.rs:123-124` calls `Instant::now()`,
  which is `std::time::Instant::now()` without `test-util`
  (`src/time/instant.rs:203-205`), before it looks for a runtime.
- Public items: the only new item is `gotoes::Instant`, matching its row;
  `public-items.txt` and `public-surface.txt` are updated. The signatures of
  `Clock::instant` and `ManualClock::with_start_instant` match their rows. A
  re-exported external type takes its traits and exhaustiveness from
  web-time, as the row states. No `#[expect]` or `#[allow]` was added.
- Requirement 4: the factory commit 11093b4 touches FACTORY.md,
  rust-toolchain.toml and scripts/check only, and no code. CI's `deep` job
  runs `scripts/check deep`, which runs every `full` stage, and the weekly
  job runs `scripts/check full`, so FACTORY.md's account of CI is true.
- Dependencies added: web-time and the two wasm-only features, nothing else.
