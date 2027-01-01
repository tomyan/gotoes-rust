Commit: ed7379cbb9ab9584dfda5b85c8ad9900475cbe22
Verdict: pass

## Confirm pass at ed7379cb (base for this round 21e293cc)

Gate: I ran `scripts/check full` at ed7379cb in a scratch worktree. It had its own `CARGO_TARGET_DIR`, `npm ci` run in it, and `CARGO_BUILD_JOBS=4`. It exited 0 ("full gate passed"), with every workers check passing. I removed the worktree and its target afterwards.

### Earlier findings

1. **Resolved.** `crates/gotoes-sqlite/src/open.rs` now passes `into_wal` (`open/wal.rs`) to `open_connection` as its `accepted` step. That step runs after `prepare`, so a refused database never reaches `PRAGMA journal_mode = WAL`. `open_in_memory` passes a no-op. The new test `given_a_refused_open_then_the_file_keeps_its_journal_mode` (`open/tests/lock_tests.rs`) covers three kinds of refusal: a schema version of 2, a missing column, and a seed mismatch. It checks that the file is still in `delete` mode. I also re-ran my own first-round probe as a throwaway test, then removed it. A store file switched back to `DELETE` and refused with `SeedMismatch` stays in `delete`.

   The adversary's point, now `TIDY.md` item 9, was that `OpenOptions::open` would not wait for a lock. I measured this at this commit. I opened a rollback-mode file while another connection held either a read transaction or `BEGIN IMMEDIATE`. In both cases the open waited 1.003 s, then failed with `OpenError::Storage` ("database is locked") and left the file in `delete` mode. This matches the doc of `open`: a wait of up to 1 s, then `Storage`.
2. **Resolved.** The Go tests that `health/tests.rs` and `health/tests/rule_tests.rs` now cite all exist at 8fb72a1:
   - `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue` (`postgresstore/reader_error_test.go:139`);
   - `TestHealth_GivenErasureRefusedForWantOfDelete_…_UntilARunSucceeds` (`health_erasure_test.go:55`);
   - `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_…` (`health_erasure_test.go:71`).

   The case names in `rule_tests.rs` are Go's own, with Go's values: `over` is the threshold plus 1 s, `under` is the threshold itself, and "no row due" uses `lasted` of 2 h.
3. **Resolved.** `health.rs:7` now names `health_evaluate.go`. Commit f529d673's message still says `reader_error.go`; that cannot change, and it has no effect on the code.

### New in this round

- **New tests in `health/tests.rs`.** A clone reports the same health, and a `close` made through a clone clears it for every handle. A failed run that finds nothing due clears the condition, which follows the Go health test at line 71: here the run fails on another connection's write lock after the 1 s busy timeout.
- **New check of the oldest age.** `overdue` is now also checked when two events are due, and it measures the older one.
- **New test for `":memory:"`.** `open(":memory:")` is refused with `the journal mode is memory, not wal`, which agrees with the `OpenError` row.
- **`TIDY.md` items 9 and 10.** Both go to the founder. Item 9 says whether the switch to WAL waits "was not measured"; my measurement above answers it (it waits 1 s, then `Storage`). That is information for the founder, not a defect.
- **No other changes.** The round adds no public item and does not change `MAPPING.md`. It relaxes no lint (no `#[allow]`, `#[expect]` or `#[ignore]` added).

No finding remains.

---

## First round at 35867c732d658dcdebdb04f1844e34513c56621b (Verdict: fail)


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
