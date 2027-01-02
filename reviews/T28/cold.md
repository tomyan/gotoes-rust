Commit: 9648c14de2e227bb53e7556511b925a3957f0253
Verdict: pass

Cold review of slice T28 (findings 191 to 204 of the sixteenth factoring review, and the test for DO4's survivor A14), base 736ad5a2, Go reference 8fb72a1. This is confirm pass 3. I read the diff from 5f9835c6 to 9648c14d. Earlier passes reviewed the rest of the slice.

## Pass 3 (9648c14d)

Since 5f9835c6, the only commit that changes anything outside `reviews/` is 9648c14d (`test:`, after the adversary's round 1). It touches two test files and nothing else:
- `crates/gotoes-postgres/src/erasure_overdue/tests.rs:105-108`: the layout test gains the case `-00:30`, expecting `2027-01-01T09:30:15-00:30`. Go's `time.RFC3339` writes that offset the same way. `format_rfc3339` (`erasure_overdue.rs:79`) takes the sign from `offset.is_negative()`, so it writes `-00:30`. The case fails against the adversary's M11, which takes the sign from `whole_hours()`: that gives `+00:30` here.
- `crates/gotoes-sqlite/src/health/tests.rs:242-265`: `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero` gains two cases:
  - one second inside the margin, expecting zero (not yet erasable);
  - half a second past it, expecting 500 ms.

  Both follow from `overdue`: the bound is `erasable_before(now)`, compared as seconds and nanoseconds by `EARLIEST_EXPIRY_BEFORE`. Both agree with Go's `erasureOverdue` (`erase_expired.go:85-98`: `erasure_expires_at < ErasableBefore(now)`, age `erasableBefore.Sub(oldest)`).

What was checked:
- `scripts/check full` on a scratch worktree of 9648c14d with its own target directory: exit 0 (3618 tests passed, nextest 18.48 s; workers stage passed).
- `scripts/commit-check` against origin/main 736ad5a2: exit 0.

No library code, public item or statement changed. No finding.

## Pass 2 (5f9835c6): pass

- `scripts/check full` exited 0 and `scripts/commit-check` exited 0.
- All four round-1 findings were fixed:
  1. `ErasureHealth`'s doc names `ErasureReport` (ae840092).
  2. `erasure_overdue.rs:6` names `ReaderFailure` without a link. `cargo doc -p gotoes-sqlite --document-private-items` gives no warning (ae840092).
  3. `MAPPING.md:805` places `ERASURE_OVERDUE_ALERT` in `erasure_overdue` (5f9835c6).
  4. The listener tests' docs are reflowed (e77c069b).
- The row's older module name `reader_error_log` for `READER_ERROR_ESCALATION` predates T28 and covers a crate-private item, so it was not a finding.

## Round 1 (39efd103): fail

- `scripts/check full` exited 0 and `scripts/commit-check` exited 0.
- The A14 variant (clamp only at the storage call) makes the new test `alarm::calls_tests::given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call` fail.
- Behaviour matches Go:
  - `alerting` and `detail` match `erasureOverdueAlerting` and `describeErasureOverdue`.
  - The `SQLite` measure keeps Go's bound.
  - The prefix added to the measure's error detail is discarded by the erasure loop, so no application sees it.
- No public item changed.

Findings:
1. **(fail)** `gotoes-sqlite/src/health.rs:26-27` named "the PostgreSQL store's `ErasureHealth`" where the type is `ErasureReport`.
2. **(low)** `erasure_overdue.rs:6` linked `crate::ReaderFailure`, which does not exist in `gotoes-sqlite`.
3. **(low)** `MAPPING.md:805` placed the constant in its old module.
4. **(low)** Three half-reflowed doc comments in `listener_deadline_tests.rs`.

Note, passed to the lead by the coordinator: 76dda83d (`refactor:`) moved tests into a file that both crates compile, so the run gained three tests. This is recorded in TIDY "2027-01-01, slice T28", item 2.
