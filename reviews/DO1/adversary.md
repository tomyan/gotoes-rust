Commit: 255feb0554f6225388f7b19c0652dd70d242252a
Verdict: fail

# Test adversary, slice DO1, round 1

Base `51cd00f`, commit `255feb0`. No Go counterpart (Go has no wasm target).
I worked in a scratch worktree with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=4`. "Tests" below means `cargo nextest run --workspace
--all-targets`: 3411 tests, all passing at the baseline in 17.8 s. "wasm
build" means the gate's stage, `cargo build -p gotoes --target
wasm32-unknown-unknown`, which passes at the baseline. Where I say "full
gate", I ran `scripts/check full` from start to finish.

## Summary

Two variants of class (a) passed. Both are already recorded in `TIDY.md`,
"2026-12-31, slice DO1", item 9 (the brief calls them items 10 and 11). The
cold review found them first (`reviews/DO1/cold.md`, finding 1). Earlier
adversary reports in this repository still count a recorded survivor
(`reviews/E5`, `reviews/E2c`, `reviews/S2`). This is round one, so the
verdict is `fail`.

- **V8**: the re-export names `std::time::Instant` in place of
  `web_time::Instant`. Class (a).
- **V9**: time's `wasm-bindgen` feature removed. Class (a).

All the other variants were refused, behave the same as the slice, or are
edits to the gate's own script (listed under their own heading).

## Variants

### V1: getrandom's `wasm_js` feature dropped. Refused.

```diff
 [target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]
-getrandom = { workspace = true, features = ["wasm_js"] }
+getrandom = { workspace = true }
```

The wasm build refused it: getrandom 0.3.4 stops in `compile_error!` ("The
wasm32-unknown-unknown targets are not supported by default").

### V2: the target `cfg` names the wrong OS. Refused.

```diff
-[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]
+[target.'cfg(all(target_arch = "wasm32", target_os = "none"))'.dependencies]
```

The wasm build refused it, with the same getrandom error.

### V3: the target `cfg` widened to `target_family = "wasm"`. Passes; behaves the same as the slice.

```diff
-[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]
+[target.'cfg(target_family = "wasm")'.dependencies]
```

The wasm build passed. This is not a wrong implementation. getrandom 0.3.4
depends on `wasm-bindgen` only for `cfg(all(target_arch = "wasm32",
any(target_os = "unknown", target_os = "none")))`. time 0.3 depends on
`js-sys` only for `cfg(all(target_family = "wasm", not(any(target_os =
"emscripten", target_os = "wasi"))))`. So on WASI and emscripten neither
feature compiles anything, and the result is the same as the slice's.

### V4: both wasm features turned on for every target. Passes the full gate; behaves the same as the slice.

```diff
-getrandom = { workspace = true, features = ["std"] }
+getrandom = { workspace = true, features = ["std", "wasm_js"] }
 ...
-time = { workspace = true }
+time = { workspace = true, features = ["wasm-bindgen"] }
 ...
-[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]
-getrandom = { workspace = true, features = ["wasm_js"] }
-time = { workspace = true, features = ["wasm-bindgen"] }
```

`scripts/check full` passed, and `Cargo.lock` did not change. This goes
against the wording of decision 107 ("only for wasm32-unknown-unknown").
But for the reason given under V3, the two features compile nothing on
native targets, so no build and no result changes. I give it no class. A
reviewer can still refuse it against the dependencies row.

### V8: the re-export names the standard library's `Instant`. Passes. Class (a). Known (TIDY item 9).

```diff
--- a/crates/gotoes/src/clock.rs
-use web_time::Instant;
+use crate::Instant;
--- a/crates/gotoes/src/lib.rs
-pub use web_time::Instant;
+pub use std::time::Instant;
```

The tests passed (3411 of 3411) and so did the wasm build. On native
targets it is the same type, so the new test's `TypeId` comparison holds. On
wasm32-unknown-unknown, `SystemClock::instant` then panics at its first
call. Every application on Workers that reads the default clock's instant
is broken. Leaving the old import in place is the mistake a careless author
would make in this slice, so I class it (a).

Two checks would refuse it:
- A test that runs on the target (`wasm-bindgen-test` under Node.js) and
  reads `SystemClock.instant()` there.
- `cargo clippy -p gotoes --target wasm32-unknown-unknown` with
  `disallowed-methods` naming `std::time::Instant::now`.

### V9: time's `wasm-bindgen` feature removed. Passes. Class (a). Known (TIDY item 9).

```diff
 [target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]
 getrandom = { workspace = true, features = ["wasm_js"] }
-time = { workspace = true, features = ["wasm-bindgen"] }
```

The tests passed (3411 of 3411) and so did the wasm build. On the target,
`SystemClock::now` (time's `OffsetDateTime::now_utc`) then panics in
`SystemTime::now`. I class it (a) for the same reason as V8.

Only a run-time test on the target refuses this one: a `wasm-bindgen-test`
under Node.js that reads `SystemClock.now()`. The clippy check that refuses
V8 cannot refuse V9. The call to `SystemTime::now` is inside the time crate,
and `disallowed-methods` lints only gotoes's own code.

### V10: `SystemClock::instant` reads the standard library's instant. Refused.

```diff
     fn instant(&self) -> Instant {
-        Instant::now()
+        std::time::Instant::now()
     }
```

The wasm build refused it (E0308, mismatched types). On that target the two
are different types.

### V11: the memory store's first erasure deadline read from the system, not the clock. Refused.

```diff
-        let first_due = clock.instant() + INTERVAL;
+        let first_due = Instant::now() + INTERVAL;
```

Three tests in `gotoes-memorystore` `lifecycle::tests` refused it, among
them `given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`.

### V12: the same edit in the SQLite store. Refused.

```diff
-        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
+        let first_due = Instant::now() + EXPIRED_ERASURE_INTERVAL;
```

Three tests in `gotoes-sqlite` `lifecycle::tests` refused it.

### V13: the next deadline computed from the system's instant. Refused.

```diff
-        due = next_due(due, shared.clock.instant());
+        due = next_due(due, Instant::now());
```

`gotoes-memorystore`
`given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`
refused it.

### V14: the wait measured from the system's instant. Refused.

```diff
-            .sleep(due.saturating_duration_since(shared.clock.instant()));
+            .sleep(due.saturating_duration_since(Instant::now()));
```

Three tests in `gotoes-memorystore` `lifecycle::tests` refused it.

### V15: `ManualClock::instant` reads the system. Refused.

```diff
     fn instant(&self) -> Instant {
-        self.start_instant + self.elapsed()
+        Instant::now()
     }
```

Refused by `gotoes-testkit` `clock::tests::given_a_clock_when_set_ahead_then_its_instant_moves_by_the_same_time`,
by `given_a_clock_and_its_clone_when_one_is_advanced_then_both_read_the_same_time`,
and by both stores' lifecycle tests.

## Edits to the gate's own script

These change no result of any crate, so they are not wrong implementations
in the sense of classes (a) and (b). No test can refuse an edit to the gate.
`scripts/commit-check` (deep) allows such an edit only in a `factory:`
commit, so it cannot slip into a later slice unseen. I list them so the
founder can see what the rule lets through. I put each one beside V1, so
that it hides a real breakage.

### V5: the stage built without `--target`, together with V1. The full gate passed.

```diff
-stage "wasm build" timeout --foreground 300 cargo build -p gotoes --target wasm32-unknown-unknown --quiet
+stage "wasm build" timeout --foreground 300 cargo build -p gotoes --quiet
```

The "wasm build" stage then builds for the native target and passes, and
`scripts/check full` passed with getrandom's `wasm_js` removed. The edit on
its own changes nothing an application sees. Together with V1, two edits,
one of which weakens the gate in a `factory:` commit, gotoes stops building
for Workers. I list it as (c). Nothing refuses it except review of the
`factory:` commit. A check in the gate that the stage's command names the
target would be the gate testing itself.

### V5c: the stage moved below the `full` exit, together with V1. `scripts/check full` passed.

```diff
-stage "wasm build" timeout --foreground 300 cargo build -p gotoes --target wasm32-unknown-unknown --quiet
 [ "$level" = full ] && { echo "full gate passed"; exit 0; }

+stage "wasm build" timeout --foreground 300 cargo build -p gotoes --target wasm32-unknown-unknown --quiet
 stage "commit rules" scripts/commit-check
```

`scripts/check full` passed. `scripts/check deep` (pre-push and CI) still
runs the stage and would refuse V1, so before a push this only delays the
check. I list it as (c).

## Class (c) variants that passed

- V5 together with V1 (see above). Nothing refuses it except review of the
  `factory:` commit.
- V5c together with V1 (see above). `scripts/check deep` refuses it.

## Not tried as a variant

`TIDY.md` item 10: the workspace asks for `getrandom = "0.3"`, but the claim
that no `--cfg` flag is needed holds only from 0.3.4. With this lock file
nothing can show it. An application whose own lock file holds getrandom
0.3.0 to 0.3.3 would fail to compile on the target. Raising the requirement
to `"0.3.4"` closes it, as the item says.

## Tests needed

1. For V8 and V9 (class (a), recorded in `TIDY.md` "2026-12-31, slice DO1"
   item 9): a test that runs on wasm32-unknown-unknown (`wasm-bindgen-test`
   under Node.js; a new dependency, decision 22) and reads
   `SystemClock.now()` and `SystemClock.instant()`. That one test refuses
   both. A cheaper partial check for V8 alone:
   `cargo clippy -p gotoes --target wasm32-unknown-unknown` with
   `disallowed-methods` naming `std::time::Instant::now` and
   `std::time::SystemTime::now`.
