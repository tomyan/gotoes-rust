Commit: 5f9835c67246fdedf0eb787ecbcf1e45edf14b45
Verdict: pass

Cold review of slice T28 (findings 191 to 204 of the sixteenth factoring review, and the test for DO4's survivor A14), base 736ad5a2, Go reference 8fb72a1. This is the confirm pass, round 2. I read the diff from 39efd103 to 5f9835c6 and took the rest of the slice as reviewed in round 1.

## Round 2 (5f9835c6)

What was checked:
- `scripts/check full` on a scratch worktree of 5f9835c6 with its own target directory: exit 0 (3618 tests passed, nextest 18.29 s; workers stage passed).
- `scripts/commit-check` against origin/main 736ad5a2: exit 0.
- The commits since 39efd103:
  - 3ff4ad4f (`docs:`) adds only `reviews/T28/cold.md`.
  - ae840092 (`tidy:`) changes two doc comments and nothing else.
  - e77c069b (`test:`) reflows three doc comments in a test file.
  - 5f9835c6 (`docs:`) changes one `MAPPING.md` row.
  - None of them changes code, behaviour or public surface.

Each round-1 finding, on the new commit:
1. **`ErasureHealth`'s doc named the wrong type: fixed.** `crates/gotoes-sqlite/src/health.rs:26-27` now reads "Not the PostgreSQL store's `ErasureReport`, which is what one failed run measured". That is true: the PostgreSQL type is `gotoes-postgres/src/reader_failure.rs:153`.
2. **The link to `crate::ReaderFailure` in the shared file: fixed.** `crates/gotoes-postgres/src/erasure_overdue.rs:6` names `ReaderFailure` without a link, and the paragraph is reflowed. `cargo doc -p gotoes-sqlite --no-deps --document-private-items` now gives no warning.
3. **The stale `MAPPING.md` row: fixed.** `MAPPING.md:805` now says `ERASURE_OVERDUE_ALERT` is `erasure_overdue::ERASURE_OVERDUE_ALERT` in the crate-private `gotoes-postgres/src/erasure_overdue.rs`, beside `alerting` and the detail's texts, and that `gotoes-sqlite` compiles that file by `#[path]`. All of that matches the code. The row still names the module `reader_error_log` for `READER_ERROR_ESCALATION` (the module is `reader_failure_log`). That error predates this slice and covers a crate-private item, so it is not a finding here.
4. **The half-reflowed doc lines: fixed.** `listener_deadline_tests.rs:80-86`, `:377-379` and `:386-387` are reflowed.

The round-1 note stays with the lead, as the coordinator says: commit 76dda83d made the moved text tests run in both crates. That is recorded in TIDY "2027-01-01, slice T28", item 2.

No finding remains that changes behaviour, public API or the truth of a statement.

## Round 1 (39efd103): fail

- `scripts/check full` exited 0 and `scripts/commit-check` exited 0.
- The A14 variant (clamp only at the storage call, no clamp in `ask` or `rearm`) makes the new test `alarm::calls_tests::given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call` fail.
- Behaviour matches Go:
  - `erasure_overdue::alerting` and `detail` match `erasureOverdueAlerting` (`health_evaluate.go:157-162`) and `describeErasureOverdue` (`health_details.go:37-44`).
  - The `SQLite` measure keeps Go's bound (`erase_expired.go:87-91`).
  - The prefix now added to the measure's error detail is discarded by the erasure loop, so no application sees it.
- No public item changed.
- The new FACTORY.md text agrees with `scripts/check`.

Findings:
1. **(fail)** `gotoes-sqlite/src/health.rs:26-27` said "the PostgreSQL store's `ErasureHealth`" where the type is `ErasureReport`.
2. **(low)** `gotoes-postgres/src/erasure_overdue.rs:6` linked `crate::ReaderFailure`, which does not exist in `gotoes-sqlite`.
3. **(low)** `MAPPING.md:805` placed `ERASURE_OVERDUE_ALERT` in its old module.
4. **(low)** Three doc lines in `listener_deadline_tests.rs` were left half-reflowed.

Note: 76dda83d (`refactor:`) moved tests into a file that both crates compile, so the run gained three tests. The commit rules pass, and the move is recorded in TIDY's T28 section, item 2.
