Commit: 1110a0cb61131ac5e434246d7b9b186da71e851f
Verdict: pass

# Fidelity review, slice DO1 (third confirm pass)

Base 51cd00f, head 1110a0c. Go reference /home/user/gotoes at 8fb72a1. I read the
code only. I ran no tests and built nothing.

## Changes since the previous confirm pass (06add36)

`git diff --stat 06add36 1110a0c` touches only `FACTORY.md`, `scripts/check`,
`reviews/DO1/cold.md` and `reviews/DO1/fidelity.md`. No code, test, test helper,
manifest, lock file, `MAPPING.md` or `TIDY.md` changed. `git diff 51cd00f <head>`,
leaving out `reviews/`, `FACTORY.md`, `TIDY.md` and `scripts/check`, has the same
SHA-1 at 06add36 and at 1110a0c (`4efa612b29525af801bf716112e2f0c0f38fd5ac`). It is
also the same SHA-1 recorded at 255feb0.

What changed:

- `scripts/check`, `wasm_lints`: the stage now fails if `mktemp -d` fails or
  returns something that is not a directory, or if the configuration cannot be
  written. When the write fails, the stage removes the temporary directory first.
  The header comment now says "built and linted". This makes the stage stricter.
  It removes, skips or loosens no test stage and changes no test.
- `FACTORY.md`: the level table says "built and linted for wasm32". The toolchain
  and measurement sentences move from the wasm lints entry to the wasm build
  entry. A sentence about removing the temporary directory is added. These are
  documentation changes only.

The conclusions below hold for the slice diff `51cd00f..1110a0c`. The earlier
report follows, unchanged apart from its header. Where it names 255feb0 or 06add36,
the test and helper content is identical at 1110a0c.

## Changes in the second confirm pass (255feb0 to 06add36)

`git diff --stat 255feb0 06add36` touches only `scripts/check`, `FACTORY.md`,
`TIDY.md`, `reviews/DO1/adversary.md`, `reviews/DO1/cold.md` and
`reviews/DO1/fidelity.md`. No code, test, test helper, manifest or lock file
changed. `git diff 51cd00f <head>` with `reviews/`, `FACTORY.md`, `TIDY.md` and
`scripts/check` left out has the same SHA-1 at 255feb0 and at 06add36
(`4efa612b29525af801bf716112e2f0c0f38fd5ac`).

What changed:

- `scripts/check` adds a `wasm lints` stage at the `full` level, after the wasm
  build: `cargo clippy -p gotoes --target wasm32-unknown-unknown -- -D warnings`
  with a run-time `clippy.toml` (the root one plus `disallowed-methods` for
  `std::time::Instant::now` and `std::time::SystemTime::now`). It adds a check;
  it removes, skips or loosens no test stage and changes no test.
- `FACTORY.md` describes that stage and rewords the wasm build entry.
- `TIDY.md` rewrites item 9 and adds item 12 (adversary round 2 survivors V9 and
  V8b, for a later slice). Neither changes a test or what a test asserts; both
  concern wasm-only behaviour with no Go counterpart.

The conclusions below hold for the slice diff `51cd00f..06add36`. The earlier
report follows, unchanged apart from its header; where it says 255feb0, the
test and helper content is identical at 06add36.

## Changes since the first round (a686ed5)

`git diff --stat a686ed5 255feb0` touches only `FACTORY.md`, `TIDY.md`,
`reviews/DO1/cold.md` and `reviews/DO1/fidelity.md`. No code, test, helper,
manifest or script changed. `git diff 51cd00f 255feb0` with `reviews/`, `FACTORY.md`
and `TIDY.md` left out is byte for byte the same as the matching diff at a686ed5
(same SHA-1 of the diff text). The doc changes are: the FACTORY.md wasm-build
entry now says what the stage does not catch, and TIDY.md items 9 to 11 are new.
Item 11 records this review's note about the missing `cfg` on the new test. None of
this changes a test or what a test asserts.

The first round's conclusions still hold for the slice diff `51cd00f..255feb0`. The
first round's report follows, unchanged apart from its header.

## What the slice changes in tests and test helpers

`git diff 51cd00f 255feb0 --stat` touches one test file and three helpers or
library files that tests reach:

| File | Change | Effect on assertions |
|---|---|---|
| `crates/gotoes/tests/clock.rs` | adds one test, 15 lines; no line removed | none removed |
| `crates/gotoes-testkit/src/clock.rs` (`ManualClock`) | imports `gotoes::Instant` in place of `std::time::Instant`; one doc link | none: the same type on native targets (`web-time` re-exports `std::time` there), so the behaviour of every test that uses `ManualClock` is the same |
| `crates/gotoes-memorystore/src/lifecycle.rs` | import change only | none |
| `crates/gotoes-sqlite/src/lifecycle.rs` | import change only | none |

No test file was deleted or edited apart from the addition. `crates/gotoes-testkit/src/clock/tests.rs`
and the stores' lifecycle tests are not changed.

## Go clock tests and their Rust equivalents at 255feb0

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
