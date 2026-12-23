Commit: 3b39cd579caefad5e9588de51e5377f209119064
Verdict: pass

# Slice T23: fidelity review (fourth round)

Compared against main: origin/main 034704c319bceb58f1317cf626c52b9d4ce9d618.
Go: /home/user/gotoes (read-only). Previous round: pass at 7bb6341.

## Change since the third round (7bb6341)

- 26d5e14 merges origin/main 12e0965 (slice Q2: the kit's live start suite
  and its tests renamed to query start). 3b39cd5 merges origin/main 034704c
  (docs only).
- 422d974 changes `query_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`
  from `took < 8s` on the real clock to `took <= 5s` on the paused clock
  (`failure_on_paused_time` from `deadline_tests.rs`). `took <= 5s` admits
  a subset of `took < 8s`; the fault, case and message assertion
  ("no start reported within 5s") are as on main. The 5 s is `DEADLINE`
  in `support.rs:22`, which `query_start.rs:45-47` waits on with
  `tokio::time::timeout`, and `Fault::StartNeverReturns` is
  `std::future::pending()` (`faulty_stream_tests.rs:225`), so the paused
  clock measures the deadline. Stronger than on main.
- `deadline_tests.rs`, `reconnect_tests.rs`, `drop_tests.rs`,
  `checkpoint_report_tests.rs` and `live_tests.rs` are byte-identical
  between 7bb6341 and 3b39cd5; the third round's analysis of them stands.

## Scope against main (034704c)

- `git diff --name-only origin/main 3b39cd5`: every file is a `*_tests.rs`
  file, `TIDY.md` or under `reviews/T23/`. No library code differs.
- A recursive diff of `crates/` at main and at 3b39cd5 differs only in
  `fault_tests.rs`, `fault_tests/query_start_tests.rs`, the new
  `fault_tests/deadline_tests.rs` and the four PostgreSQL test files above.
- `fault_tests.rs` against main: three `refused!` lines and the
  `streamed_reports_a_writer_whose_append_never_returns` test with its
  constant removed, `mod deadline_tests;` added. The four tests are in
  `deadline_tests.rs` under the same names (see the table below).
- `query_start_tests.rs` against main: only the 422d974 hunk (bound,
  clock, import). Every other line, including all of Q2's tests and
  assertions, is as on main.
- Merges lost nothing of Q2: every Q2 file (`window_tests.rs`,
  `query_start_tests.rs`, `faulty_stream_tests.rs`, the client, server,
  memory store and PostgreSQL tests) is identical to main except the one
  hunk above.
- Test count: the sorted multiset of test names (`#[test]`/`#[tokio::test]`
  functions plus `refused!`/`kept!` invocations) is 3008 at main and 3008
  at 3b39cd5, and the two lists are identical (`diff` empty). The macro
  count falls from 186 to 183 because three `refused!` tests became
  `#[test]` functions of the same names. No `#[ignore]` at either commit.

## Runs

In a scratch worktree at 3b39cd5 (own target directory, under the run
lock, removed afterwards): `cargo test -p gotoes-testkit --lib --
fault_tests::deadline_tests fault_tests::query_start_tests`: 30 passed.
Variant (worktree only, reverted): with `took < NEVER_STARTED_BOUND` the
never-started test fails with "took 5s", so the case takes exactly its
5 s deadline on the paused clock and `<= 5s` is the tightest bound that
holds.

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
| `query_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` (renamed from `live_start_tests` by Q2) | main 034704c: `Fault::StartNeverReturns`, `query_start::from_now_on_an_empty_store`, "no start reported within 5s", `took < 8s` real time | same fault, case and message; `took <= 5s` on the paused clock | stronger |

The paused clock measures these bounds faithfully: every wait in the cases
involved is a Tokio timer (`tokio::time::timeout`/`timeout_at`/`sleep` in
`streamed.rs`, `lifecycle_close.rs`, `query_start.rs`, `appends.rs`), and
each fault's never-ending call is a pending future
(`std::future::pending`, `Poll::Pending`, a held Tokio mutex), so no
blocking wait escapes the clock. A case whose deadline was longer than its
bound would move the paused clock past the bound and fail; a case with no
deadline would park the runtime until nextest's timeout. The runtime
changed from two worker threads to one paused current-thread runtime; a
case failing early for another reason on that runtime would not match the
asserted name and reason, so it cannot count as refusing the fault.

The messages asserted are the kit's own (`lifecycle_close.rs:27,49`,
`appends.rs:214,246`, `query_start.rs:47`, `streamed.rs:92`); no Rust test
asserts behaviour without support in the Go tests or the kit's source.

`checkpoint_report_tests.rs` gained a comment only beyond the change above.

## Findings

- Missing: none.
- Weakened: none.
- Unsupported assertions: none.
