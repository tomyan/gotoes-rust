Commit: 35867c732d658dcdebdb04f1844e34513c56621b
Verdict: fail

Cold review of slice SQ3 (base f07c0e3, Go reference gotoesdev/gotoes 8fb72a1).

Gate: I ran `scripts/check full` at the commit, in a scratch worktree with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. The first run failed at the workers stage only because the new worktree had no `node_modules` (`wrangler is missing: run npm ci`). After `npm ci` in the worktree, the second run exited 0 ("full gate passed"; the workers stage passed, including `unusable`).

What I checked and found to match Go: the health rule in `crates/gotoes-sqlite/src/health.rs`, against `eraseExpiredAndReport` (`postgresstore/shared_reader_erasure.go:64-88`), `erasureOverdue` (`erase_expired.go:80-99`), `recordErasureRun` (`health_inputs.go:126-137`), `endProblem` (`health_inputs.go:152-162`), `erasureOverdueAlerting` (`health_evaluate.go:157-162`), `describeErasureOverdue` (`health_details.go:37-44`) and `publishLocked` (`health.go:175-192`). The checks cover: the age measured after the failure on a second clock read; the problem's `since` and the age that carries over; zero when the measure fails; strictly-greater comparisons; the detail made once and kept; the state's `since` changing only when the state changes; and the problem reset at a successful run. The lock order of `erase_expired`, `close` and `health` has no cycle. The departures from Go (health at and after `close`, the two-run rule, no report from the Durable Object store) are in the rows and are with the founder (TIDY "2027-01-01, slice SQ3" item 3). They are not findings here.

## Findings

1. **A refused open changes the file: it is left in WAL mode. The docs and the approved rows say nothing is changed.**
   `crates/gotoes-sqlite/src/open.rs:160-167` runs `PRAGMA journal_mode = WAL` on the connection before `open_connection` calls `prepare` (`open.rs:206`), which is where the database is checked and may be refused. SQLite writes the journal mode into the file header at once, and outside the transaction that `prepare` rolls back. So a file refused with `OpenError::Unusable(..)` or `OpenError::SeedMismatch` has been changed from its rollback journal to WAL. That includes a later store's file, a slice SQ1 file, and a SQLite file that is not this store's at all.
   This contradicts three statements:
   - `open.rs:158`: "Nothing in the file is changed then."
   - The `seeded_after` row of `MAPPING.md` (Area Q, line 370): "the open is refused with `OpenError::SeedMismatch`, and nothing is changed", and "every refusal rolling the transaction back so that nothing is written".
   - The `seeded_after` doc, "A database created before is checked, not changed".
   How I know: in the scratch worktree I added a throwaway integration test, then removed it. It made two files with `rusqlite::Connection` in the default journal mode:
   - a file with `schema_version` holding 2;
   - a store file switched back to `DELETE`, opened with `seeded_after(5)`.
   Output: `before: delete`, `refused: Some(Unusable(UnknownSchemaVersion { found: 2 }))`, `after: wal`; and `before: delete`, `refused: Some(SeedMismatch { seed: Seq(5), stored: None })`, `after: wal`.
   No committed test sees this. The refusal tests either make the file through the store, so it is already in WAL mode, or read only the tables.
   The fix is not the port's to choose:
   - either put the file in WAL mode only after `prepare` has accepted the database;
   - or change the rows and docs to say that a refused open leaves the file in WAL mode.

2. **The ported tests name Go tests and cases that do not exist at 8fb72a1.** CLAUDE.md asks that "A ported test names the Go test it came from".
   - `crates/gotoes-sqlite/src/health/tests.rs:5-6`, `:65`, `:92` and `:159`, and `crates/gotoes-sqlite/src/health/tests/rule_tests.rs:1-2` and `:16-18`, cite:
     - `TestErasureOverdueAlerting` (`postgresstore/reader_error_test.go`), with the cases "two runs over the threshold alert", "one run over the threshold does not", "an unknown age alerts after the threshold", "an unknown age does not alert before it", "both runs over the threshold alert", "only this run over it does not", "only the previous over it does not" and "exactly the threshold does not";
     - `TestHealthErasureOverdue` (`health_test.go`).
   - `grep -rn "TestErasureOverdueAlerting\|TestHealthErasureOverdue"` over `/home/user/gotoes` finds nothing. The Go tests of this rule are:
     - `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` (`postgresstore/reader_error_test.go:139`), whose cases are named "over the threshold, twice", "over the threshold, first time", "due for the threshold, twice", "unknown, failing for the threshold" and so on;
     - the health tests in `postgresstore/health_erasure_test.go` (for example line 55, `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds`).
   - `gotoes-postgres`'s port (`crates/gotoes-postgres/src/health/tests/erasure_tests.rs:33`, `:85`) names the real tests. The comments here should too.

3. **The health module names the wrong Go file for `erasureOverdueAlerting`.** `crates/gotoes-sqlite/src/health.rs:6-7` says "`erasureOverdueAlerting` (`reader_error.go`)". The function is in `postgresstore/health_evaluate.go:157`. `reader_error.go` only calls it, in `logErasureError` at line 155. The slice commit f529d673's message repeats the error, as does the brief. The message cannot be changed now, but the module doc can.

## Not findings (for the record)

- `Error::Unusable` is held unresolved and retried by a query, as `Storage` was before (`common/query.rs:66-69`). This keeps the earlier behaviour, and TIDY item 5 records that the `QueryStream` row does not say it.
- No `#[allow]`, `#[expect]` or ignored test was added. The public items of both crates match the approved rows of Areas Q and O, and the public-surface files list them.
