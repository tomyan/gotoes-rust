Commit: 1110a0cb61131ac5e434246d7b9b186da71e851f
Verdict: capped

## Confirmation at `1110a0c`

This is the round-2 result confirmed at `1110a0c`; it is not a third round.
Between `33c625f` and `1110a0c` no code or test changed. Outside `reviews/`
the changes are `TIDY.md` (V9 and V8b entered as "2026-12-31, slice DO1"
item 12), `FACTORY.md`, and `scripts/check`'s `wasm_lints`, which now fails
hard when `mktemp` fails, when it returns an empty or missing directory, or
when writing the configuration fails (`cat clippy.toml && cat <<TOML`, in
place of `;`).

I worked in a scratch worktree at `1110a0c` with its own `CARGO_TARGET_DIR`
and `CARGO_BUILD_JOBS=4`, one run at a time, under a timeout. The "wasm
build" and "wasm lints" stages were run as copied verbatim from
`1110a0c`'s `scripts/check` (its `stage` function and the lines from
`stage "wasm build"` to `stage "wasm lints"`). Both pass at the commit.

| Variant | wasm build | wasm lints | tests (nextest) | Result |
|---|---|---|---|---|
| V8 | ok | refused: `std::time::Instant::now` at `clock.rs:85:9` | not needed | refused |
| V8d | ok | refused: same, `clock.rs:85:9` | not needed | refused |
| V8c | ok | refused: same, `clock.rs:85:37` (the function pointer) | not needed | refused |
| V8b | ok | ok | 3411 of 3411 passed | passes, class (a) |
| V9 | ok | ok | 3411 of 3411 passed (`Cargo.lock` loses one line) | passes, class (a) |

### The set-up change opens no way past the stage

Each of these was run with V8 applied; each failed the stage:

- `clippy.toml` with no final newline: the concatenation joins its last line
  and `disallowed-methods = [`; clippy stops with "error reading Clippy's
  configuration file: expected newline". Failed.
- `disallowed-methods = []` added to the workspace `clippy.toml`: "duplicate
  key `disallowed-methods`". Failed.
- `clippy.toml` deleted: `cat` fails and the new `&&` and `if !` return 1
  before clippy runs. Failed (before the change, the stage would have run
  with only the two entries, and still refused V8).
- An empty `crates/gotoes/clippy.toml`: `CLIPPY_CONF_DIR` wins over the
  crate directory, and V8 was still refused (`disallowed method
  std::time::Instant::now`).
- `mktemp` failing (`TMPDIR` set to a missing directory, unmodified tree):
  the stage failed, exit 1.

The change only turns set-up failures, which before could reach clippy with
a partial configuration, into stage failures. It adds no path on which the
stage passes and did not before.

The round-2 report follows, unchanged except where `TIDY.md` now holds V8b
(item 12).


# Test adversary, slice DO1, round 2 (the last)

Base `51cd00f`, commit `33c625f`. No Go counterpart (Go has no wasm target).
I worked in a scratch worktree with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=4`, one test run at a time, under a timeout. "Tests" means
`cargo nextest run --workspace --all-targets` (3411 tests, all passing at
the commit). "wasm stages" means the gate's "wasm build" stage and its new
"wasm lints" stage, run as `scripts/check` runs them (the lints stage copied
with the same `clippy.toml` and the same two `disallowed-methods` entries,
under `CLIPPY_CONF_DIR`). Both pass at the commit.

## Round 1 (at `255feb0`)

Verdict `fail`. Two class (a) survivors:

- **V8**: `pub use std::time::Instant;` in `lib.rs`, and `clock.rs`
  importing `crate::Instant`. On wasm32-unknown-unknown
  `SystemClock::instant` panics.
- **V9**: time's `wasm-bindgen` feature removed. On the target
  `SystemClock::now` panics inside `SystemTime::now`.

The rest (V1 to V5c, V10 to V15) were refused, behaved the same as the
slice, or were edits to the gate's own script (class (c)).

Between the rounds no code or test changed. A `factory:` commit added the
"wasm lints" stage to `scripts/check full`, aimed at V8. `TIDY.md`
"2026-12-31, slice DO1" item 9 records V9 as still open.

## Round 2 variants

### V8 again. Refused.

The same diff as round 1. The wasm lints stage refused it:
`use of a disallowed method std::time::Instant::now` at `clock.rs:85`.

### V8d: `clock.rs` keeps `use std::time::Instant;`, `lib.rs` re-exports `web_time::Instant`. Refused.

```diff
--- a/crates/gotoes/src/clock.rs
-use web_time::Instant;
+use std::time::Instant;
```

The wasm lints stage refused it (`std::time::Instant::now` at
`clock.rs:85`).

### V8c: `std::time::Instant::now` taken as a function pointer. Refused.

```diff
-use web_time::Instant;
+use crate::Instant;
 ...
     fn instant(&self) -> Instant {
-        Instant::now()
+        let read: fn() -> Instant = Instant::now;
+        read()
     }
--- a/crates/gotoes/src/lib.rs
-pub use web_time::Instant;
+pub use std::time::Instant;
```

The wasm lints stage refused it: clippy lints the path as well as the
call.

### V8b: only the re-export names the standard library's `Instant`. Passes. Class (a).

```diff
--- a/crates/gotoes/src/lib.rs
-pub use web_time::Instant;
+pub use std::time::Instant;
```

`clock.rs` keeps `use web_time::Instant;`, so `Clock::instant` and
`SystemClock::instant` still return web-time's instant and nothing in
`gotoes` calls `std::time::Instant::now`. The wasm build and wasm lints
stages passed, and the tests passed (3411 of 3411): on native targets the
two are the same type, so the `TypeId` test holds.

On wasm32-unknown-unknown, `gotoes::Instant` is then not the type a
`Clock` returns. I built an application crate for the target against this
variant:

```rust
use gotoes::Clock;
pub fn read() -> gotoes::Instant { gotoes::SystemClock.instant() }
```

It failed with E0308 (expected `Instant`, found
`web_time::time::instant::Instant`). An application on Workers that
implements `Clock` with `fn instant(&self) -> gotoes::Instant`, the type
the row approves, does not compile; one that calls `gotoes::Instant::now()`
panics. Changing one of the slice's two import lines and not the other is a
slip a careless author makes, so I class it (a).

Test that would refuse it: anything that compiles, for
wasm32-unknown-unknown, code that names `gotoes::Instant` as the type of a
clock reading, e.g. a test built for the target (with the wasm test runner
of item 9) containing
`fn read(clock: &impl Clock) -> gotoes::Instant { clock.instant() }`.
Cheaper, inside the current stage: the same line in `gotoes`'s own library
code (for instance `SystemClock::instant` written with `crate::Instant`,
and `clock.rs` importing `crate::Instant`), so that the "wasm build" stage
compiles the equality. That is a code change in the library and not a test;
it would then make V8b the round-1 V8, which the lints stage refuses.

### V9 again: time's `wasm-bindgen` feature removed. Passes. Class (a). Known (TIDY item 9).

The same diff as round 1. The wasm build and wasm lints stages passed and
the tests passed (3411 of 3411); `Cargo.lock` loses one line. As `TIDY.md`
item 9 says, the call to `SystemTime::now` is inside the `time` crate,
which clippy does not lint. Test that would refuse it: a test that runs on
wasm32-unknown-unknown (`wasm-bindgen-test` under Node.js, a new
dependency, decision 22) and reads `SystemClock.now()`.

### V16: the standard library's instant read through Tokio. Passes. Class (c).

```diff
--- a/crates/gotoes/src/clock.rs
-use web_time::Instant;
+use crate::Instant;
 ...
     fn instant(&self) -> Instant {
-        Instant::now()
+        tokio::time::Instant::now().into_std()
     }
--- a/crates/gotoes/src/lib.rs
-pub use web_time::Instant;
+pub use std::time::Instant;
```

The wasm stages passed, and so did the tests (3411 of 3411). On the target
`tokio::time::Instant::now` calls `std::time::Instant::now` inside Tokio,
which clippy does not lint, and panics. I class it (c): the slice's line is
`Instant::now()`, and replacing it with a round trip through Tokio's type
has no reason except to get past the lint. Test that would refuse it: the
run-time test on the target from V9, reading `SystemClock.instant()` as
well.

### Round-1 variants retried

- **V1** (getrandom's `wasm_js` dropped): refused by the wasm build stage
  (getrandom's `compile_error!`).
- **V10** (`std::time::Instant::now()` in `SystemClock::instant`): refused
  by the wasm build stage (E0308).
- **V11** (memory store's first deadline from `Instant::now()`): refused by
  three `gotoes-memorystore` `lifecycle::tests`, among them
  `given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`.

V12 to V15 are in code the round did not change and were not run again.
Nothing else in `gotoes`'s library code reads the time other than through
the clock: `ulid` is used with default features off and `Ulid::from_parts`
only, and `SystemClock::sleep` is documented to panic on the target.

## Class (c) variants that passed

- **V16** (above): Tokio's instant converted to the standard library's.
  The run-time test on the target refuses it.
- **V5** and **V5c** from round 1 (edits to the gate's own script, beside
  V1): not changed by this round. Only review of the `factory:` commit
  refuses V5; `scripts/check deep` refuses V5c.

## Verdict

The wasm lints stage closes V8 as written in round 1 and its direct
variants (V8c, V8d). Two class (a) variants survive: V9 and V8b. This is
round two, so the verdict is `capped`.

## Entries for TIDY.md

1. `reviews/DO1/adversary.md`, V9 (time's `wasm-bindgen` feature removed),
   class (a); `TIDY.md` "2026-12-31, slice DO1" items 9 and 12. Test that
   would refuse it: a test run on wasm32-unknown-unknown
   (`wasm-bindgen-test` under Node.js; a new dependency, decision 22) that
   reads `SystemClock.now()` and `SystemClock.instant()` (the second
   reading also refuses V16).
2. `reviews/DO1/adversary.md`, V8b (`lib.rs` re-exports
   `std::time::Instant` while `clock.rs` keeps `web_time::Instant`), class
   (a); `TIDY.md` "2026-12-31, slice DO1" item 12. `gotoes::Instant` is then not the type
   `Clock::instant` returns on the target, so applications that name it
   fail to compile there. Test that would refuse it: code built for
   wasm32-unknown-unknown that names `gotoes::Instant` as a clock reading
   (`fn read(clock: &impl Clock) -> gotoes::Instant { clock.instant() }`),
   in a wasm test of item 1. Or, with no new dependency, `clock.rs` imports
   `crate::Instant` so that the "wasm build" stage compiles the equality.
