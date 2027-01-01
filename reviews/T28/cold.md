Commit: 39efd103fab209f16f469b7ecfa2e819e89e0a2d
Verdict: fail

Cold review of slice T28 (findings 191 to 204 of the sixteenth factoring review, and the test for DO4's survivor A14), base 736ad5a2, Go reference 8fb72a1.

## What was checked

- `scripts/check full` on a scratch worktree of 39efd103 with its own target directory: exit 0 (3618 tests passed, nextest 20.08 s; workers stage passed).
- `scripts/check`'s commit rules (`scripts/commit-check`) against origin/main 736ad5a2: exit 0. Each commit has the right kind for the files it changes.
- The A14 variant (clamp only at the storage call, `self.storage.set(settable(at))` and `self.state().set(settable(at), reads)` in `Alarm::carry_out`, no clamp in `ask` or `rearm`), applied in the scratch worktree: the new test `alarm::calls_tests::given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call` fails. Reverted before the worktree was removed.
- Behaviour against Go. `erasure_overdue::alerting` and `detail` (`crates/gotoes-postgres/src/erasure_overdue.rs:34-59`) match `erasureOverdueAlerting` (`postgresstore/health_evaluate.go:157-162`) and `describeErasureOverdue` (`postgresstore/health_details.go:37-44`). PostgreSQL's callers (`reader_failure_log.rs:44-50`, `health/details.rs:47-53`, through `reader_failure::go_ages`, `reader_failure.rs:188-191`) give the same values as the old code for every `ErasureReport` and for the non-erase steps. The `SQLite` store's measure keeps Go's bound (`erase_expired.go:87-91`, `erasure_expires_at < $1`) through `EARLIEST_EXPIRY_BEFORE` (`common/sql/read.rs:72-78`). Its error detail gains the prefix "the earliest expiry is not a time: ", but `lifecycle.rs:154` discards that error (`.ok()`), so nothing an application sees changes. TIDY "2027-01-01, slice T28" item 1 records why the slice kept the bound rather than taking the review's unbounded query, and the reason holds. `alarm::after` (`alarm.rs:98-104`) is the three lines it replaces, and the rounding in `alarm_at` and `retry_at` is unchanged.
- Public surface: `public-items.txt` is unchanged. `gotoes-sqlite/public-surface.txt` gains only `src/error/local.rs: impl Error {`, the same as the Durable Object crate's. No public item was added or changed, so there is no row to check for idiom.
- No `#[expect]` was added or changed.
- FACTORY.md's new fast-gate text (`FACTORY.md:27`, `:33`) agrees with `scripts/check:31-44`: `timeout --foreground 30` applies only to the test run, and format, structure and lints have no limit. No limit was changed. The measured figures it quotes agree with the review: T27 19.3 s to 23.3 s, the review 16.98 s to 17.84 s.

## Findings

1. **A doc comment names the wrong type (truth of a statement).** `crates/gotoes-sqlite/src/health.rs:26-27`, the doc of the renamed `ErasureHealth`: "Not the PostgreSQL store's `ErasureHealth`, which is what one failed run measured." The PostgreSQL store has no `ErasureHealth`. Its type for one failed run's measurements is `ErasureReport` (`crates/gotoes-postgres/src/reader_failure.rs:153`, `pub struct ErasureReport`). Finding 193 asked for the rename precisely so the two would not be confused, and this sentence now confuses them. It should read "Not the PostgreSQL store's `ErasureReport`". Introduced in 8d4563eb.

2. **An intra-doc link that resolves in only one of the two crates that compile the file (truth, low).** `crates/gotoes-postgres/src/erasure_overdue.rs:6`: "[`ReaderFailure`](crate::ReaderFailure)". `gotoes-sqlite` compiles this file with `#[path]` (`crates/gotoes-sqlite/src/lib.rs:103-107`), and it has no `crate::ReaderFailure`. `cargo doc -p gotoes-sqlite --no-deps --document-private-items` warns "unresolved link to `crate::ReaderFailure` ... no item named `ReaderFailure` in module `gotoes_sqlite`", and that is the only warning it gives. The gate's docs stage does not document private items, so it passes. A file shared by `#[path]` should name items that exist in both crates, or name them without a link ("`gotoes-postgres`'s `ReaderFailure`").

3. **A stale location in a crate-private row (low).** `MAPPING.md:805` gives `ERASURE_OVERDUE_ALERT` beside `reader_error_log::READER_ERROR_ESCALATION`. After 76dda83d the constant is `erasure_overdue::ERASURE_OVERDUE_ALERT`, in a file shared with `gotoes-sqlite`. The row's module name was already wrong before this slice (the module is `reader_failure_log`). The slice moved the item and left the row as it was. Not public surface.

4. **Doc lines left half-reflowed, the defect finding 202 fixes (low; no behaviour).** `crates/gotoes-postgres/src/database_tests/live_tests/listener_deadline_tests.rs:83`, `:377` and `:386`. 2ebcf219 lengthened `[`REPORTED`]` to `[`REPORTED`](super::REPORTED)` without reflowing the paragraphs, so `:377` is 92 columns while the lines around it are about 76.

## Notes (not findings)

- 76dda83d (`refactor:`) moves `gotoes-sqlite/src/health/tests/text_tests.rs` to `gotoes-postgres/src/erasure_overdue/tests.rs`. The file is then compiled in both crates, so the refactor commit adds three tests to the run. The commit rules count test-attribute lines, so they pass. TIDY "2027-01-01, slice T28" item 2 records the move and why the review's order (test moves before the refactor) could not be followed. The lead may want to confirm that this is what founder decision 15 allows.
- The open items the lead listed (finding 188, 176 (a) and (e), DO3's V11, V20, N8 and item 4) are left open and named in the T28 TIDY section.

Findings 2 to 4 alone would not fail the slice. Finding 1 is a false statement in library documentation, so the verdict is fail. The fix is one word in a `tidy:` commit, with a second `tidy:` for finding 2 if the lead wants it.
