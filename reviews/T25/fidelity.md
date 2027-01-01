Commit: 443ffd2620fa82f117b7bbe490c8626878e6cf7e
Verdict: pass

# Fidelity review of slice T25, round 2 (confirmation)

Head 443ffd26 on slice-T25. Go reference gotoesdev/gotoes at 8fb72a1
(/home/user/gotoes, read only). Round 1 reviewed ba604ec8 and passed.
This round is read only: no gate, build or test run. It uses `git diff
ba604ec8 HEAD -- crates`, `git diff origin/main HEAD -- crates`, the
files at HEAD, and the deep gate log
/tmp/claude-0/s/336098285453/scratchpad/deep2.log (exit 0, "3547
tests run: 3547 passed, 0 skipped").

## What changed in crates/ since round 1

- e3efe176 (merge of origin/main, slice DO3): only
  crates/gotoes-durableobject (binding.rs, binding/tests.rs, and the new
  tests/worker test Worker). None of these is in the slice's diff
  against origin/main, and none is a file the slice removed, moved or
  changed. `git diff ba604ec8 HEAD -- crates/gotoes/src
  crates/gotoes-memorystore crates/gotoes-postgres` is empty.
- 13f1a00b: crates/gotoes-sqlite/src/reads_tests.rs lines 4 to 6
  reflow the module comment only; crates/gotoes-testkit/src/helpers/tests.rs
  gains one test,
  `given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`.
- e3fa6f31: crates/gotoes-localstore/src/lib.rs lines 7 to 9 reflow a
  doc comment only.
- 443ffd26: FACTORY.md and TIDY.md only.

Test count: 3544 at ba604ec8 (round 1), plus one `ready_now` test, plus
two from DO3's binding tests (one renamed, two added), gives 3547, the
count the gate ran.

## Finding 183: Go tests behind the 18 deleted erasure runs

The nine tests of the deleted crates/gotoes-memorystore/src/erasure/tests.rs,
compiled in both stores (18 runs), remain at HEAD in
crates/gotoes/src/store/expired_erasure/tests.rs, a file neither the
slice nor the merge changes.

| Go test | Status | Rust test at HEAD |
|---|---|---|
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` (memorystore/erase_expired_test.go:19) | ported | `gotoes` `store::expired_erasure::tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable` (tests.rs:17-31, `// Go:` at line 17); store level, both stores: `erasure::expired_tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go` (crates/gotoes-memorystore/src/erasure/expired_tests.rs:26, in the memory store through erasure.rs:16 and in SQLite through crates/gotoes-sqlite/src/erasure.rs:8-9) |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` (postgresstore/erasure_test.go:162) | ported | `gotoes` `store::expired_erasure::tests::given_a_clock_in_another_zone_then_the_result_is_in_utc` (tests.rs:34-47, `// Go:` at line 34); database level: `given_an_expiry_written_nine_hours_from_utc_then_the_read_hides_it_and_the_erasure_deletes_it` (crates/gotoes-postgres/src/database_tests/live_tests/erasure_tests/expired_tests.rs:76) |
| the other seven deleted tests (ends of `OffsetDateTime`'s range, an offset with seconds) | no Go test | each remains in crates/gotoes/src/store/expired_erasure/tests.rs (lines 51 to 123); Go's `time.Time` has no such range ends, so no Go test is lost |

## Finding 184: the moved fixture half

crates/gotoes-memorystore/src/fixture_tests/shared_tests.rs is
unchanged since round 1, where it was checked to be the two stores'
identical half with `.now()` written as `ready_now(...)`. At HEAD it is
compiled in the memory store (fixture_tests.rs:23-24) and in SQLite
through `#[path]` (crates/gotoes-sqlite/src/fixture_tests.rs:18-20),
and both re-export its names. The fixtures hold helpers, not tests, so
no Go test depends on the move. The tests that use them (limit_tests,
reads_tests, storage_tests, filter_contract_tests and others) still
import them from `crate::fixture_tests`.

## Finding 185: the `ready_now` rewrite

No file changed by the rewrite has changed since round 1. Round 1
confirmed that every changed line replaces `x.now()` or `now(x)` with
`ready_now(x)` and keeps its assertions. The added testkit test checks
only what the MAPPING.md row "A future polled once (slice T25)" states
(pending at the first poll panics with the stated message and is not
polled again). Its module header says there is no Go test. That is
correct: Go has no `ready_now`.

## Finding 174: the changed listener test

`given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`
(crates/gotoes-postgres/src/database_tests/live_tests/listener_reconnect_tests.rs:36)
is unchanged since round 1. It keeps every step and assertion it had at
base, and it adds `idle_sleeps` and `connect_time_read` before the clock
moves 4 s. Its header (lines 31 to 35) still says "No Go test". That is
correct: the Go checkout has no test of the listener's reconnect
timings, so no Go test loses coverage.

## Rust tests without Go support

None. The only new test since round 1 tests the test kit's `ready_now`,
which the MAPPING.md row approves and which has no Go counterpart. The
DO3 tests come from the merged main and are outside this slice.

## Findings

No test is missing or weakened. Every Go test behind a test the slice
removed or moved still has a Rust equivalent at HEAD.
