Commit: a56226795f8a964dcc982f6198bd40a0977df51e
Verdict: capped

## Confirmation at `a562267`, after main (slice LS1) was merged in

This confirms the round-2 result at `a562267`; it is not a third round.
Since `1110a0c`, slice LS1 (`a71b896`) was merged in (`fee4cf1`): the two
stores' lifecycle and erasure loop now live in `gotoes-localstore`, whose
`src/lifecycle.rs` names `gotoes::Instant` (`use gotoes::{Clock, Instant};`)
for the values `Clock::instant` returns. A `factory:` commit (`ced622c`)
adds `-p gotoes-localstore` to the "wasm build" and "wasm lints" stages.
`MAPPING.md`, `FACTORY.md` and `TIDY.md` text followed.

I worked in a scratch worktree at `a562267` with its own `CARGO_TARGET_DIR`,
`CARGO_BUILD_JOBS=4` and `TMPDIR`, one run at a time, under a timeout. The
two wasm stages were run as copied verbatim from `a562267`'s
`scripts/check` (its `stage` function and the lines from
`stage "wasm build"` to `stage "wasm lints"`). "Tests" means
`cargo nextest run --workspace --all-targets` (3454 tests). At the commit
both wasm stages pass and 3454 of 3454 tests pass.

### Results

| Variant | wasm build | wasm lints | tests | Result |
|---|---|---|---|---|
| V8 | ok | refused: `std::time::Instant::now` at `gotoes/src/clock.rs:85:9` | not needed | refused |
| V8c | ok | refused: same, `clock.rs:85:37` (the function pointer) | not needed | refused |
| V8d | **refused**: E0308 in `gotoes-localstore/src/lifecycle.rs:166`, `:167` (expected `gotoes::Instant`, found `std::time::Instant`) | not reached | not needed | refused (now one stage earlier) |
| V8b | **refused**: E0308 in `gotoes-localstore/src/lifecycle.rs:166`, `:167` (expected `gotoes::Instant`, found `web_time::Instant`) | not reached | not needed | **refused (survived at `1110a0c`)** |
| V9 | ok | ok | 3454 of 3454 passed | passes, class (a) |
| V16 | ok | ok | 3454 of 3454 passed | passes, class (c) |

**V8b is now refused.** At `1110a0c` it survived because nothing built for
wasm32 compiled the equality of `gotoes::Instant` and the type
`Clock::instant` returns. `gotoes-localstore`'s erasure loop now does
(`let first_due = clock.instant() + INTERVAL;` into a `gotoes::Instant`,
`next_due(due, clock.instant())`, and `due.saturating_duration_since(clock.instant())`),
and the wasm build stage now builds `gotoes-localstore`. That is the
"cheaper" refusal the round-2 report proposed for V8b, reached by LS1's code
in place of a change to `clock.rs`. V8b with only `lib.rs` edited, the slip
the round-2 report classed (a), fails the gate. (Independently, V8b also
changes `crates/gotoes/public-surface.txt` line 526, so
`scripts/structure-check` refuses it unless the author rewrites the
recorded surface, which puts the change in front of review: "structure:
crates/gotoes/public-surface.txt does not match the crate's public
declarations". The round-2 report did not say so; it holds at `1110a0c` too.)

**V8b resurrected, V8e. Passes. Class (c).** V8b's error can be silenced
only by making `gotoes-localstore` name a type other than the re-export:

```diff
--- a/crates/gotoes/src/lib.rs
-pub use web_time::Instant;
+pub use std::time::Instant;
--- a/crates/gotoes-localstore/Cargo.toml
 tokio = { workspace = true, features = ["rt"] }
+web-time = { workspace = true }
--- a/crates/gotoes-localstore/src/lifecycle.rs
-use gotoes::{Clock, Instant};
+use gotoes::Clock;
+use web_time::Instant;
```

Both wasm stages and the tests (3454 of 3454) pass; `structure-check`
refuses it as for V8b unless the surface file is rewritten. I class it (c):
the author has to read the compiler's "expected `gotoes::Instant`, found
`web_time::Instant`" and answer it with a new dependency in a second crate
so as not to use the approved re-export, an edit made to get past the
check. The test that refuses it is V8b's from round 2: code built for
wasm32-unknown-unknown that names `gotoes::Instant` as a clock reading
outside `gotoes-localstore`, for instance in the wasm test of V9.

### The erasure loop, now in `gotoes-localstore`

The round-1 variants V11 to V14 (the two stores' loops reading
`Instant::now()` in place of `clock.instant()`) moved with the loop. Here
`Instant` is `gotoes::Instant`, which on wasm32 is web-time's, so the wasm
lints do not see these calls; the tests refuse each one.

| Variant | Edit in `gotoes-localstore/src/lifecycle.rs` | wasm stages | Refused by |
|---|---|---|---|
| L11 (round-1 V11 and V12) | `let first_due = Instant::now() + INTERVAL;` | ok | 9 tests: `gotoes-localstore` `lifecycle::tests::given_a_started_lifecycle_when_intervals_pass_then_the_store_is_erased_at_each`, `given_the_first_run_wakes_half_an_interval_late_then_the_next_wait_ends_at_the_second`, `given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once`, and three each in `gotoes-memorystore` and `gotoes-sqlite` `lifecycle::tests` (among them `given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`) |
| L13 (round-1 V13) | `due = next_due(due, Instant::now());` | ok | 3 tests: `gotoes-localstore` `given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once`, and `given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute` in both stores |
| L14 (round-1 V14) | `due.saturating_duration_since(Instant::now())` | ok | 9 tests: the three `gotoes-localstore` lifecycle tests of L11 and three in each store |
| L16 (new) | `store.erase_expired(OffsetDateTime::now_utc());` in `run_if_started` | ok | 3 tests: `gotoes-localstore` `given_a_started_lifecycle_when_intervals_pass_then_the_store_is_erased_at_each`, and `given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` in both stores |

### `gotoes-localstore`'s lifecycle with `std::time::Instant` put back

| Variant | Edit | wasm build | wasm lints | tests | Result |
|---|---|---|---|---|---|
| LSa | `use gotoes::{Clock, Instant};` becomes `use gotoes::Clock; use std::time::Instant;` | refused: E0308 at `lifecycle.rs:167:29`, `:168:58` (expected `std::time::Instant`, found `web_time::Instant`) | not reached | 3454 of 3454 pass (on native they are one type) | refused by the wasm build |
| LSb | LSa, and all three `clock.instant()` reads replaced by `Instant::now()` (so the types agree on wasm) | ok | refused: `std::time::Instant::now` at `lifecycle.rs:113:25`, `167:29`, `168:58` | not needed (L11 to L14 tests would refuse it too) | refused |

Both are refused before the tests, by the stages `ced622c` extended to
`gotoes-localstore`. Before that commit, LSa would have passed the whole
gate and failed to compile only in an application's wasm build.

### Survivors at `a562267`

- **V9**, class (a): still passes (wasm stages, and 3454 of 3454 tests).
  The call to `SystemTime::now` is inside the `time` crate, which clippy
  does not lint, and `gotoes-localstore` reads wall time only through the
  store's clock (`store.clock().now()`), so LS1 changes nothing for V9.
- V8b no longer survives. The verdict stays `capped` because of V9.

`TIDY.md` "2026-12-31, slice DO1" item 12 still lists V8b as a survivor; at
`a562267` it is refused by the wasm build stage (through
`gotoes-localstore`) and by `structure-check`, and only the class (c) V8e
gets through. The entries below reflect that. I did not edit `TIDY.md`.

### Class (c) variants that passed at `a562267`

- **V16** (round 2): `tokio::time::Instant::now().into_std()` with
  `lib.rs` re-exporting `std::time::Instant`. Both wasm stages and the
  tests pass (the types agree, so `gotoes-localstore` compiles).
  `structure-check` refuses it unless the surface file is rewritten. The
  wasm run-time test of V9 that reads `SystemClock.instant()` refuses it.
- **V8e** (above): V8b with `gotoes-localstore` given its own
  `web-time` dependency and import. Code built for the target that names
  `gotoes::Instant` as a clock reading refuses it.
- **V5** and **V5c** (round 1, edits to the gate's own script): unchanged.

The round-2 report follows as it was at `1110a0c`. Where it says V8b
passes, the table above supersedes it.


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

(The round-2 entries for `TIDY.md` at `33c625f` named V9 and V8b; they are replaced by the entries below.)


## Entries for TIDY.md (at `a562267`)

1. `reviews/DO1/adversary.md`, V9 (time's `wasm-bindgen` feature removed),
   class (a); `TIDY.md` "2026-12-31, slice DO1" items 9 and 12. Test that
   would refuse it: a test run on wasm32-unknown-unknown
   (`wasm-bindgen-test` under Node.js; a new dependency, decision 22) that
   reads `SystemClock.now()` and `SystemClock.instant()` (the second
   reading also refuses the class (c) V16).
2. Item 12's V8b entry: no longer a survivor at `a562267`. The wasm build
   stage refuses it through `gotoes-localstore/src/lifecycle.rs`, which
   names `gotoes::Instant` for `Clock::instant`'s values, and
   `structure-check` refuses the changed re-export. What gets through is
   V8e, class (c) (V8b plus a `web-time` dependency and import in
   `gotoes-localstore`), refused by code built for the target that names
   `gotoes::Instant` as a clock reading, in the wasm test of entry 1.
