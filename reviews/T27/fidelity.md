Commit: 63024c1e68cb304dd0484ff2f74db4668785e739
Verdict: pass

# Fidelity review, slice T27

Diff reviewed: `git diff 71885f7a 63024c1e`. Go reference: gotoesdev/gotoes main
8fb72a1. This session could not reach the Go repository on GitHub (access not
enabled). So the Go side was checked against the Go golden generator copy kept
in this repository (`golden/gen/postgres_buffer_gen_test.go.txt`) and against
the Go test names the Rust tests cite. The slice changes no assertion, and no
Go test changed (TIDY "2027-01-01, slice T27").

Nothing was built or run in the repository. The gate and timings were not run,
as instructed. One standalone check ran in the scratch directory (row 1).

## Go tests touched by the slice

| Go test (case) | Rust test | Status |
|---|---|---|
| Golden buffer scripts, `genPayload(seq, size)` in `postgres_buffer_gen_test.go.txt` (line 82: `'a' + byte(((seq+int64(i))%26+26)%26)`) | `gotoes-postgres` `buffer::tests::golden`, helper `payload` | ported. The new helper gives the same bytes. A standalone program compared the old helper, the new helper and a transcription of Go's `genPayload`: 3132 cases agreed (seq -60 to 200, sizes 0, 1, 2, 25, 26, 27, 51, 52, 53, 100, 1000 and 4097, plus seq near `i64::MIN` and `i64::MAX`). For every seq, including negative ones, `rem_euclid(26)` plus the rotated alphabet equals Go's `((seq+i)%26+26)%26`. No row or script changed. |
| `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds` (SQLite adaptation) | `gotoes-sqlite` `health::tests::given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run` | ported, not weakened. The only change: the store's connection is set to `busy_timeout(0)` just before the run. The run still fails at the same point. `erase_expired_at` opens `BEGIN IMMEDIATE` (`connection.rs` line 99), and another connection holds the write lock, so the run gets SQLITE_BUSY, now at once instead of after 1 s. The measure after the failure is a read in WAL mode, which takes no lock. If that read failed, the health would be "could not be measured" and the test would fail; it cannot pass wrongly this way. The assertion (`Health::new(Ok, [], cleared)`) is unchanged. The library's 1 s busy timeout is unchanged (`open.rs` line 165) and is still checked by `open::tests::lock_tests` (`busy_timeout` = 1000). |
| `TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart`, "a gap fill" case | `gotoes-postgres` `live_tests::health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears` | ported, not weakened. The inline clock-moving loop was replaced by `after_back_offs`. The condition (`is_ok`), the deadline (`polled`, bounded by `REPORTED`), the failure message, the gap-marker count (1) and `degraded_then_ok` are unchanged. |
| Same Go test, the reader-checkpoint case | `gotoes-postgres` `erasure_tests::health_tests::given_a_store_read_only_at_start_when_its_reader_records_a_checkpoint_later_then_the_store_is_ok` (via `ok_after_back_offs`) | ported, not weakened. Same condition (`current_health().reasons.is_empty()`), same deadline, same message. |
| SQLite and local store tests that share `Cargo.toml` opt-level 1 | (all) | unchanged. The profile changes compilation only. Debug assertions and overflow checks stay on (the dev profile's defaults are not overridden). |

## Helper `live_tests/back_offs_tests.rs::after_back_offs`

This file holds a test helper, not a test. It changes only when the manual
clock is moved. For a Read or Fill failure, the clock moves once a sleep of
that back-off's length has been asked for since the failure. For any other
step, it moves at once, as before. The result it returns is whether `done()`
held within `polled`'s deadline. That is the same `is_some()` the two call
sites asserted before. It adds no expectation that Go lacks. Moving the clock
later can only make a wrong store fail to clear, never make a test pass that
would have failed. `ManualClock::requested_sleeps` already existed
(`gotoes-testkit/src/clock.rs`); the slice does not add it.

## Waits taken from Go

- `orderingWindow` 300 ms: unchanged. `gotoes-testkit/src/contract/support.rs`
  line 45 and `gotoes-postgres/src/database_tests.rs` line 234 are still
  `Duration::from_millis(300)`. The slice does not touch `gotoes-testkit`.
- `TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder`:
  `given_eight_readers_at_different_speeds_then_each_sees_every_event_once_in_order`
  (`gotoes-memorystore/src/live/tests.rs`, which the SQLite store compiles by
  `#[path]`) still has `EVENTS: usize = 10_000` and 8 readers, the first two
  slow. The slice does not touch the file. It only builds `gotoes-sqlite` and
  `gotoes-localstore` at opt-level 1.
- No `REPORTED`, `WINDOW` or other deadline constant changed.

## Removed or weakened tests

None. The diff removes no `#[test]` or `#[tokio::test]` function and changes
no `assert`. The only removals are the two inline loops that
`after_back_offs` replaces.

## Rust assertions with no Go support

None added by the slice.

## Notes (not findings)

- The Go repository could not be read from this session. The Go test names
  above are the ones the Rust comments cite. They were not checked against
  8fb72a1 itself. The slice commits state that no Go test changed.
