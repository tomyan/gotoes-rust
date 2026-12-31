Commit: d6b8293f48128c2fc1e0b59f2c07ed05f6a915c3
Verdict: pass

Reworded-commit confirm: `d6b8293f` replaces `b8937112` after the doc-only commit `416c0536` was retyped from `slice(DO2):` to `tidy:` (now `c000cb91`). `git diff b8937112 d6b8293f` is empty, so the tree is the one reviewed below and on which `scripts/check full` passed; `git log 0704c174..HEAD` against `do2-before-reword` differs only in that one subject; `scripts/commit-check` exits 0. The verdict below stands.

This is the fifth confirm pass of the cold review of slice DO2 (the Durable Object store preview, decision 113). The base is `6a3a6c7f` and the Go reference is `8fb72a1`. The last pass was at `3a0ca33b`, with verdict fail on finding 8 (the `WorkersSleep` row's `Send` note) and finding 9 (the sleep's `# Panics` doc and the `WorkersClock` row). Outside `reviews/`, `git diff 3a0ca33b b8937112` changes only two things:

- the doc comment of `WorkersClock::sleep` in `crates/gotoes-durableobject/src/clock.rs`;
- the `WorkersClock` and `WorkersSleep` rows of `MAPPING.md` (lines 437 and 438).

No code changed.

Gate: I ran `scripts/check full` at `b8937112` in a scratch worktree, which I have since removed. The run had its own `CARGO_TARGET_DIR`, and set `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`, under `timeout 1800`. These settings change only how the code is built; no check was changed. It exited 0 with "full gate passed". I did not run deep, as instructed.

## Earlier findings

### 1 to 7: still resolved

No code changed since `3a0ca33b`, and none since `a76853ea` apart from this doc comment. What the earlier passes recorded for each of these findings therefore still holds, including finding 1's `WRONG_TYPE` table and its `expires_seconds` case in `common/sql/row_tests.rs`.

### 8. The `WorkersSleep` row's `Send` note: resolved

`MAPPING.md:438` now says: natively, a sleep above zero "aborts the process on its first poll, when its first `Delay` builds its JavaScript callback, as `WorkersClock`'s row says, and a sleep of zero makes no `Delay`". I checked this against the sources:

- **worker 0.10.0, `src/delay.rs:50-74`.** `Delay::poll` builds the closure (`Closure::wrap_assert_unwind_safe`, line 63) before it calls `set_timeout` (line 67).
- **wasm-bindgen 0.2.132, `src/lib.rs:117-131`.** On a target that is not `all(target_family = "wasm", not(target_os = "wasi"))`, every extern is an `unsafe extern "C" fn` that panics with "function not implemented on non-wasm32 targets". A panic cannot unwind out of that function, so the process aborts.

This is the abort I reproduced on the last pass: exit 134, "thread caused non-unwinding panic. aborting", with `Delay::poll` building its closure on the stack and `catch_unwind` never returning. The author reports the same result.

The zero case still holds. At `clock.rs:109-111`, the first poll returns `Ready` when `remaining` is 0, before any `Delay` is built.

### 9. "Panics" where the process aborts: resolved

- **`clock.rs:54-61`.** The section is now `# Aborts`. It says that a sleep above zero, outside wasm32, aborts the process when first polled. It gives the cause: the `Delay` builds its callback, and wasm-bindgen's native stand-in panics inside an `extern "C"` function, which cannot unwind, so no caller can catch it. It says that a sleep of zero makes no `Delay` and is ready at once. All of this matches the sources above.
- **`MAPPING.md:437`.** The `WorkersClock` row now says the same, and points to the `# Aborts` section.

**Other statements in the slice that a native sleep panics.** I ran `git grep` for "panic" and "setTimeout" across the crate, `MAPPING.md`, `TIDY.md`, `GO-FINDINGS.md`, `PLAN.md` and `FACTORY.md`. No statement now says that `WorkersClock`'s sleep panics or unwinds.

- `clock.rs:3-4` and `MAPPING.md:437` say that `gotoes::SystemClock`'s sleep panics on Workers. That is a different clock, and it panics because of `tokio::time::sleep` (slice DO1). It is not this sleep.
- `FACTORY.md:71` says the functions excluded from mutation, the sleep's `poll` among them, "panic in `wasm-bindgen`" natively. That is literally true: the panic is raised there, and it then aborts the process. The sentence's point, that no native test can catch those mutants, holds all the more.

## Checked, not a finding

- **"Outside wasm32" in the doc.** wasm-bindgen also uses its stand-ins on `wasm32-wasi*`. The workspace does not target WASI, though: `crates/gotoes/Cargo.toml:28-31` leaves WASI out and enables the wasm32 dependencies only for `target_os = "unknown"`. The gate builds for native and for `wasm32-unknown-unknown`, and the rows say "natively". On the targets the slice supports, the statement is true.
- **`SendFuture`'s thread check.** On a Worker, the future is polled only on its one thread. Natively, the first poll that builds a `Delay` ends the process, so no `Delay` is ever held on another thread.
