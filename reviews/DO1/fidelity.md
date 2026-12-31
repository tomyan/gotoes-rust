Commit: a686ed5cdb54f2c1897754a3b26ac795940fda4a
Verdict: pass

# Fidelity review, slice DO1

Base 51cd00f, head a686ed5. Go reference /home/user/gotoes at 8fb72a1. I read the
code only; I ran no tests and built nothing.

## What the slice changes in tests and test helpers

`git diff 51cd00f a686ed5 --stat` touches one test file and three helpers or
library files that tests reach:

| File | Change | Effect on assertions |
|---|---|---|
| `crates/gotoes/tests/clock.rs` | adds one test, 15 lines; no line removed | none removed |
| `crates/gotoes-testkit/src/clock.rs` (`ManualClock`) | imports `gotoes::Instant` in place of `std::time::Instant`; one doc link | none: the same type on native targets (`web-time` re-exports `std::time` there), so the behaviour of every test that uses `ManualClock` is the same |
| `crates/gotoes-memorystore/src/lifecycle.rs` | import change only | none |
| `crates/gotoes-sqlite/src/lifecycle.rs` | import change only | none |

No test file was deleted or edited apart from the addition. `crates/gotoes-testkit/src/clock/tests.rs`
and the stores' lifecycle tests are not changed.

## Go clock tests and their Rust equivalents at a686ed5

| Go test / case | Status | Rust test |
|---|---|---|
| `TestRealProvider` (`timeprovider/provider_test.go`) | ported, unchanged | `crates/gotoes/tests/clock.rs::given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time` (also asserts the UTC offset) |
| `TestVirtualProvider`: initial time, advance 30 min, set 2024-02-01 | ported, unchanged | `crates/gotoes-testkit/src/clock/tests.rs::given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time` |
| `TestMockPendingTimersCountsTimersThatHaveNotFiredOrStopped`: all 7 cases ("no timers", "one pending timer", "timer due at once never pends", "stopped timer", "fired timer", "fired then reset timer", "reset while pending counts once") | ported, unchanged | `given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted` (cases in `pending_cases` / `moved_cases`, with the same expected counts) |
| `TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock`: 50 rounds, 200 operations a side, 5 s deadline a round | ported, unchanged | `given_the_clock_advanced_on_one_thread_while_another_makes_polls_and_drops_sleeps_then_both_finish` |

None of these Rust tests is changed by the slice, so each asserts what it did at
the base. Missing: none. Weakened: none.

## The new test

`crates/gotoes/tests/clock.rs::given_a_native_target_when_a_clock_is_read_then_its_instant_is_the_standard_library_instant`
says where it came from in a comment: "New (slice DO1, founder decision 95): no Go
counterpart." It asserts two things: `SystemClock.instant()` can be assigned to
`std::time::Instant` and is not earlier than a reading taken before it, and the
`TypeId` of `gotoes::Instant` equals the `TypeId` of `std::time::Instant`. No Go test
or Go source covers this, since Go has no wasm target. The behaviour is set by
PLAN.md decision 95 and by the new `MAPPING.md` row "none in Go | `gotoes::Instant`",
which says that on native targets the type is `std::time::Instant` itself. This
test does not claim any behaviour that the approved records leave unsupported.

## Notes (not findings)

- The new test's name begins "given a native target", but it has no
  `#[cfg(not(target_arch = "wasm32"))]`. The gate builds only the `gotoes`
  library for wasm32 (`scripts/check` line 56) and never its tests, so nothing
  fails today. If someone later builds the tests for wasm32, the
  `std::time::Instant` annotation in this test will stop compiling, and the
  test will need a cfg gate.
