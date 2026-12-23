Commit: 7bb6341ca64ce93d347a27080352ade97bc282b9
Verdict: pass

# Slice T23: fidelity review (third round)

Base: c6b0e144274acb236dc3b136835f51401cb33dcd. Go: /home/user/gotoes at d9c89c7.

## Change since the second round (2b2f3c0)

`git diff 2b2f3c0 7bb6341` touches `deadline_tests.rs`, `TIDY.md` (item 5)
and `reviews/T23/` only. In `deadline_tests.rs` the only code changes are:

- `SNAPSHOT_BOUND` 3 s to 2 s, and `took < SNAPSHOT_BOUND` to
  `took <= SNAPSHOT_BOUND`;
- `CLOSE_BOUND` 2 s to 1 s, and both `took < CLOSE_BOUND` to
  `took <= CLOSE_BOUND`;
- the comments on the two constants.

`took <= 2s` admits a subset of what `took < 3s` admitted, and
`took <= 1s` a subset of `took < 2s`, so each of the three tests is
stricter than at 2b2f3c0 and still stricter than at the base (where it
asserted only that the case failed). The new bounds equal the waits the
asserted messages name (`SNAPSHOT_WAIT_BOUND` = 2 s in `appends.rs:24`,
`CLOSE_WAKE_BOUND` = 1 s in `support.rs:32`); the case-name and reason
assertions are unchanged. The TIDY.md edit states the new bounds and
matches the code.

## Scope

- `git diff c6b0e14 7bb6341 --name-only`: every changed file is a test file
  (`*_tests.rs`), `TIDY.md` or a file under `reviews/`. No library code changed.
- `cancel_tests.rs` is identical to its base version (`git diff --quiet` passes).
- Test count unchanged: the sorted multiset of test names (`#[test]` and
  `#[tokio::test]` functions plus `refused!`/`kept!` invocations) is the same
  at base and at 7bb6341, 2943 names (recomputed for this round). Three `refused!` tests and one `#[test]` moved
  from `fault_tests.rs` to `fault_tests/deadline_tests.rs` under the same
  names. No `#[ignore]` added, no test removed.
- The five kit tests on the paused clock were run in a scratch worktree at
  7bb6341 (own target directory, under the run lock, then removed): all
  five pass with the stricter bounds.

## Go tests behind the changed Rust tests

| Go test / case | Rust test | Status |
|---|---|---|
| TestUnreachablePrimary_GivenTheReconnectsRoleCheckGotNoReply_WhenThatConnectionEnds_ThenTheStoreRecovers | `reconnect_tests::given_the_reconnects_role_check_got_no_reply_when_that_connection_ends_then_the_store_recovers` | ported, not weakened |
| TestStart_GivenARecoverableProofFailure_WhenCloseRacesStart_ThenAFailedStartReportsNothing | `checkpoint_report_tests::given_a_recoverable_proof_failure_when_close_races_start_then_a_failed_start_reports_nothing` | ported, not weakened |
| TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError, GetEventBySeq case | `drop_tests::given_reads_blocked_on_a_lock_when_their_deadline_passes_then_they_end_and_the_store_reads_again` | ported, not weakened |
| same, WaitForSequence case | same | ported, not weakened |
| same, QueryEvents case | same | ported, not weakened |

Notes:

- Reconnect: the per-attempt wait now ends early once the store has asked
  for the next back-off (`asked_back_offs(..).len() > attempt`), then reads
  the health once more. `attempt_recovers` returns true only when the health
  is `Ok`; attempts are still 2 to 4; the test still panics with the health
  when none recovers. The early end can only cut a waiting window short, so
  it can make the test fail, never pass where it did not. Go's assertion (the
  health reaches `HealthOK`) and the preceding `PrimaryUnreachable` check are
  unchanged. `asked_back_offs` is the base filter in `back_offs`, extracted
  unchanged.
- Close races start: the 50 ms wait after each failed start became one 50 ms
  wait after the last round, with every failed start's store and failure list
  kept to the end. Each failed start is observed for at least 50 ms (Go's
  window), and the failure list accumulates, so a report within Go's window
  is still seen; stores are no longer dropped before the check, which can
  only leave more room for a report. Same 40 rounds, same `round % 20` ms
  delay, same two assertions (`failed_starts != 0`, `reported == 0`).
- Blocked reads: the three reads now wait at once in one `tokio::join!`,
  each with its own `WINDOW` timeout, on a pool of four (store not started,
  so no shared reader holds a connection). The same three assertions
  (`event_by_seq` timed out, `wait_for_sequence` timed out, the query gave
  nothing) and the unchanged after-commit reads remain. The mapping to Go
  (a dropped future for the context's end, decision 7) is as at base.

## Kit tests with no Go original, against their base versions

| Test | Base | Head | Status |
|---|---|---|---|
| `snapshot_append_refuses_a_lock` | `refused!`: `Fault::SnapshotLocks`, `assert_snapshot_append`, asserts only that it failed | same fault and case; asserts the case's name and reason ("did not return within 2s") and `took <= 2s` on the paused clock | stronger |
| `store_lifecycle_runs_its_close_cases` | `refused!`: `Fault::StreamsOutliveClose`, `assert_store_lifecycle`, asserts only that it failed | same fault and case; asserts the blocked-read case's name and "not woken within 1s", and `took <= 1s` | stronger |
| `blocked_read_refuses_a_stream_that_outlives_the_close` | `refused!`: `Fault::StreamsOutliveClose`, `lifecycle_close::blocked_read_woken`, asserts only that it failed | same fault and case; same message check as above and `took <= 1s` | stronger |
| `streamed_reports_a_writer_whose_append_never_returns` | `Fault::AppendHangs("stream-event-1")`, `all_stores::streamed`, message prefix, `took < 5s` real time | same fault, case, message prefix and 5 s bound, `took` read on the paused clock | same strength |
| `live_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` | `Fault::StartNeverReturns`, `from_now_on_an_empty_store`, "no start reported within 5s", `took < 8s` real time | same fault, case, message and 8 s bound, `took` on the paused clock | same strength |

The paused clock measures these bounds faithfully: every wait in the cases
involved is a Tokio timer (`tokio::time::timeout`/`timeout_at`/`sleep` in
`streamed.rs`, `lifecycle_close.rs`, `live_start.rs`, `appends.rs`), and
each fault's never-ending call is a pending future
(`std::future::pending`, `Poll::Pending`, a held Tokio mutex), so no
blocking wait escapes the clock. A case whose deadline was longer than its
bound would move the paused clock past the bound and fail; a case with no
deadline would park the runtime until nextest's timeout. The runtime
changed from two worker threads to one paused current-thread runtime; a
case failing early for another reason on that runtime would not match the
asserted name and reason, so it cannot count as refusing the fault.

The messages asserted are the kit's own (`lifecycle_close.rs:27,49`,
`appends.rs:214,246`, `live_start.rs:51`, `streamed.rs:92`); no Rust test
asserts behaviour without support in the Go tests or the kit's source.

`checkpoint_report_tests.rs` gained a comment only beyond the change above.

## Findings

- Missing: none.
- Weakened: none.
- Unsupported assertions: none.
