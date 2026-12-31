Commit: 3a0ca33b203ed64120c0050431a782e4f7374d70
Verdict: fail

This is the fourth confirm pass of the cold review of slice DO2 (the Durable Object store preview, decision 113). The base is `6a3a6c7f` and the Go reference is `8fb72a1`. The last pass was at `a76853ea`, with verdict fail on finding 8's `Send` note. Outside `reviews/`, `git diff a76853ea 3a0ca33b` changes only that note in `MAPPING.md`'s `WorkersSleep` row (line 438). No code changed.

Gate: I ran `scripts/check full` at `3a0ca33b` in a scratch worktree. It had its own `CARGO_TARGET_DIR`, with `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`. These settings change only how it builds; no check was changed. It exited 0 with "full gate passed". Deep was not run, as instructed.

The verdict is `fail`. The new note is still untrue, on two points. Natively, a sleep above zero does not panic in `setTimeout`, and the panic does not unwind: it aborts the process. I ran it to check (below). The same abort makes the `# Panics` text in `clock.rs` and the `WorkersClock` row untrue as well. I missed that in the earlier passes. It is recorded below as finding 9.

## Earlier findings

### 1 to 7: still resolved

No code changed since `a76853ea`, so what the last pass recorded for each of them still holds. This includes finding 1's `WRONG_TYPE` table and its `expires_seconds` case in `common/sql/row_tests.rs`.

### 8. Two `MAPPING.md` rows disagreed on a sleep of zero: zero case resolved, `Send` note still untrue

The zero case is still resolved. "A sleep of zero makes no `Delay`" is true: at `clock.rs:105-107`, the first poll returns `Ready` when `remaining` is 0, before line 111 builds any `Delay`.

The note for a sleep above zero now says it "panics on its first poll, in its first `Delay`'s `setTimeout`, on the thread that polls it, with nothing left running". This is wrong in two ways.

- **It fails before `setTimeout`.** In `worker` 0.10.0's `src/delay.rs`, `Delay::poll` builds its callback first, with `Closure::wrap_assert_unwind_safe`, and only then calls `set_timeout`. In wasm-bindgen 0.2.132 (the version in `Cargo.lock`), building the closure goes through `__rt::wbg_cast` (`src/rt/mod.rs:47-130`). That calls `describe::inform`, which calls `__wbindgen_describe`. On a target that is not wasm, `__wbindgen_describe` is a Rust stand-in that panics: the `externs!` macro, `src/lib.rs:115-131`, with the message "function not implemented on non-wasm32 targets". So the failure happens while the closure is built, and `setTimeout` is never reached.
- **It is not a panic that unwinds.** That stand-in is an `unsafe extern "C" fn`. A panic cannot unwind out of an `extern "C"` function, so Rust reports "panic in a function that cannot unwind" and aborts the process. Nothing can catch it, and the thread does not unwind.

I checked this by running it, in a scratch crate outside the repository with its own target directory, since removed. The crate depends on `gotoes-durableobject` at `3a0ca33b`. It polls `WorkersClock.sleep(Duration::from_millis(5))` once, with `Waker::noop()`, inside `std::panic::catch_unwind`. It prints:

```
panicked at .../wasm-bindgen-0.2.132/src/lib.rs:1371:1:
function not implemented on non-wasm32 targets
...
panic in a function that cannot unwind
  12: wasm_bindgen::__wbindgen_describe
  13: wasm_bindgen::__rt::wbg_cast::breaks_if_inlined::<OwnedClosure<..>, JsClosure>
  15: ScopedClosure::wrap_maybe_aborting::<true, <worker::delay::Delay as Future>::poll::{closure#0}::{closure#0}>
  19: <worker::delay::Delay as Future>::poll
  20: <worker::send::SendFuture<Delay> as Future>::poll
  21: <gotoes_durableobject::clock::WorkersSleep as Future>::poll::{closure#0}
thread caused non-unwinding panic. aborting.
```

It exited with status 134 (SIGABRT), and `catch_unwind` never returned.

The `Send` conclusion still holds, and holds more simply: natively the process ends on the first poll of a sleep above zero. But the stated reason is untrue.

Fix: say what happens. For example: "natively a sleep above zero aborts the process on its first poll, when its first `Delay` builds its JavaScript callback (wasm-bindgen's native stand-in panics inside an `extern "C"` function, which cannot unwind), and a sleep of zero makes no `Delay`".

### 9. New: the `# Panics` text and the `WorkersClock` row say "panics" where the process aborts

These statements predate this pass; I did not catch them before.

- `crates/gotoes-durableobject/src/clock.rs:54-57` (`WorkersClock::sleep`, `# Panics`) says: "Its future, for a duration above zero, panics when first polled outside a Worker, where there is no `setTimeout`."
- `MAPPING.md:437` (`WorkersClock`) says: "for a duration above zero, `sleep`'s future panics when first polled (no `setTimeout` outside a Worker), which its `# Panics` says".

As finding 8 shows, natively that first poll aborts the process. A `# Panics` section tells the caller that a panic unwinds, which a test or a `catch_unwind` can catch. Here the process ends instead. The cause is also not the missing `setTimeout`: the failure comes earlier, when the `Delay` builds its callback through wasm-bindgen.

Fix: state the abort in both places. For example: "aborts the process when first polled outside a wasm32 target: `worker::Delay` builds a wasm-bindgen closure, whose native stand-in panics where it cannot unwind". Consider moving the text out of `# Panics` into an `# Aborts` note or the main description, since no unwinding panic happens.

## Checked, not a finding

- `SendFuture`'s thread check: on a Worker, the future is polled only on its one thread. Natively, finding 8 shows that the first poll which builds a `Delay` ends the process, so no `Delay` is ever held on another thread.
- In the `WorkersSleep` row, nothing other than the `Send` note changed.
