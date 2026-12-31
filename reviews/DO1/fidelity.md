Commit: 8a5bc10e54f1a7dc145235d306fd33e9b31ff903
Verdict: pass

# Fidelity review, slice DO1 (confirm pass after merging main at LS1)

Head 8a5bc10. New main a71b896 (slice LS1), merged into slice-DO1 at fee4cf1.
Go reference /home/user/gotoes at 8fb72a1. I only read the code. I ran no tests
and built nothing.

## DO1's contribution over the new main (`git diff a71b896 8a5bc10`)

20 files. The only test files and test helpers in the diff are:

| File | Change | Effect on assertions |
|---|---|---|
| `crates/gotoes/tests/clock.rs` | adds DO1's one new test, 15 lines, and removes no line | none removed |
| `crates/gotoes-testkit/src/clock.rs` (`ManualClock`) | imports `gotoes::Instant` in place of `std::time::Instant`, and changes one doc link | none: on native targets this is the same type (`web-time` re-exports `std::time::Instant`) |

The library changes are:

- `crates/gotoes-localstore/src/lifecycle.rs`: the import changes to `use gotoes::{Clock, Instant};`, and nothing else changes.
- `crates/gotoes/src/clock.rs`: the import changes and docs are added.
- `crates/gotoes/src/lib.rs`: adds `pub use web_time::Instant;`.
- `crates/gotoes/Cargo.toml`, the root `Cargo.toml` and `Cargo.lock`: dependencies.
- `public-items.txt` and `public-surface.txt`: add `Instant`.

No other test file differs from main. That includes every `tests.rs` and
`tests/` file under `gotoes-localstore`, among them
`src/lifecycle/tests.rs`, which holds main's lifecycle and erasure-loop tests
after LS1.

`scripts/check` adds the "wasm build" and "wasm lints" stages, now for
`gotoes` and `gotoes-localstore`. It removes, skips and loosens no stage, and
the tests stage is unchanged. `rust-toolchain.toml` adds the wasm target. The
changes to `FACTORY.md`, `MAPPING.md` and `TIDY.md` are documentation and
approved rows only. None of them changes a test.

## Merge resolution of the stores' lifecycle.rs

The blob of `crates/gotoes-memorystore/src/lifecycle.rs` is the same at
a71b896, fee4cf1 and 8a5bc10 (`56bcd98`). So is the blob of
`crates/gotoes-sqlite/src/lifecycle.rs` (`6c80e3f`). The merge took main's side
exactly. Neither file appears in the diff over main, so the resolution dropped
nothing of main's. DO1's Instant change follows the loop into
`gotoes-localstore/src/lifecycle.rs` as an import change only.

## Go clock tests and their Rust equivalents at 8a5bc10

| Go test / case | Status | Rust test |
|---|---|---|
| `TestRealProvider` (`timeprovider/provider_test.go`) | ported, unchanged | `crates/gotoes/tests/clock.rs::given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time` (also asserts the UTC offset) |
| `TestVirtualProvider`: initial time, advance 30 min, set 2024-02-01 | ported, unchanged | `crates/gotoes-testkit/src/clock/tests.rs::given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time` |
| `TestMockPendingTimersCountsTimersThatHaveNotFiredOrStopped`: all 7 cases ("no timers", "one pending timer", "timer due at once never pends", "stopped timer", "fired timer", "fired then reset timer", "reset while pending counts once") | ported, unchanged | `given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted` (cases in `pending_cases` / `moved_cases`, with the same expected counts) |
| `TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock`: 50 rounds, 200 operations a side, 5 s deadline a round | ported, unchanged | `given_the_clock_advanced_on_one_thread_while_another_makes_polls_and_drops_sleeps_then_both_finish` |

DO1 changes none of these Rust tests, so they are identical to main.
`crates/gotoes-testkit/src/clock/tests.rs` is not in the diff. Missing: none.
Weakened: none.

## The new test

`crates/gotoes/tests/clock.rs::given_a_native_target_when_a_clock_is_read_then_its_instant_is_the_standard_library_instant`
is marked in a comment as "New (slice DO1, founder decision 95): no Go
counterpart". It asserts two things:

- `SystemClock.instant()` can be assigned to `std::time::Instant` and is not earlier than a reading taken before it.
- `TypeId::of::<gotoes::Instant>() == TypeId::of::<std::time::Instant>()`.

No Go source or Go test supports this, because Go has no wasm target. The
behaviour comes from PLAN.md decision 95 and from the approved `MAPPING.md`
row "none in Go | `gotoes::Instant`". It asserts no behaviour beyond those
records.

## Notes (not findings)

- The new test has no `#[cfg(not(target_arch = "wasm32"))]`. The gate builds and
  lints the `gotoes` and `gotoes-localstore` libraries for wasm32, but not their
  tests, so nothing fails today. `TIDY.md` item 11 records this.
