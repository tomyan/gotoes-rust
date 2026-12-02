Commit: f5fa306fcb672bfb8a4192d43353cc19a7d98123
Verdict: fail

Confirm cold review of slice E1. The rework is 8b1565c (factory) and f5fa306 (slice), on top of 1c9a8c7, which the first cold review (ddd9455) failed. I judged the whole slice, `git diff 70c947a..f5fa306` outside `reviews/`. Go reference: gotoesdev/gotoes at d9c89c7.

## Gate

`scripts/check full` at f5fa306: exit 0. 797 tests passed, the setup script took 0.71 s, and the test stage took 16 s.

An earlier run failed with exit 1: the 30 s bound killed 260 tests. A cargo-mutants run of another agent, on a copy of this worktree, was running at the same time, and the load average was 10 on 4 cores. Once that run had ended, the gate passed. No `/tmp/gotoes-test-pg.*` directory and no postmaster was left after the run.

## Earlier findings

1. **`apply_schema` succeeds where Go's timestamp migration fails.** Recorded as a founder item; the behaviour is unchanged.
   - TIDY.md, "2026-12-02, slice E1", item 1 states the difference correctly against `timestamp_migration.go:52-65`: the `default:` branch catches both a missing column (empty string) and any other type.
   - The MAPPING row for `migrateTimestamps`, the module documentation (`apply_schema.rs:9-13`) and the test's comment (`apply_schema_tests.rs:86-89`) say the point is pending.
   - I accept it as recorded, pending the founder, as the lead asks.
2. **The catalogue value that is not UTF-8.** Recorded as founder item 2 in TIDY.md. The MAPPING row now points to it instead of to an open point that did not exist. Fixed.
3. **`# Errors` of `apply_schema`.** `apply_schema.rs:44-49` now says the cause is the server's message without `pq: `, or the driver's own text. Fixed.
4. **A failed start leaves a postmaster running.** Fixed. `scripts/test-postgres:65` stops the server (`-m immediate -w -t 5`) before the `rm -rf`. The deadlines are now 10 + 5 + 5 s, which is under nextest's 30 s.
5. **The watcher's stop deadline has no stated source.** It now has a comment (`scripts/test-postgres:75-77`), but the measurement the comment cites is not recorded where the comment says it is: see finding C.

## Findings

### A. MAPPING still says no test can tell the lock from no lock (truth of a statement)

- `MAPPING.md:335` (row `dropRetiredColumns`) ends: "No test can tell the lock from no lock."
- Commit f5fa306 calls the same sentence in 1c9a8c7's message "untrue". It adds `apply_schema_failure_tests.rs:33-67`, which tells them apart: another session holds ACCESS SHARE and the lock times out at the lock step. The commit message reports that mutants m01 and m02 (LOCK removed, SHARE MODE) are now refused by that test.
- The rework corrected the commit message but not the approved row.

### B. The nextest configuration states the setup script's old deadlines (truth of a statement)

- `.config/nextest.toml:21-22`: "The script's own deadlines are 20 s for initdb and 10 s for the start; nextest kills it after 30 s".
- Commit 8b1565c changed them to 10 s for initdb, 5 s for the start and 5 s for the stop after a failed start (`scripts/test-postgres:56,61,65`). FACTORY.md was updated; this comment was not.
- The comment's purpose is to show that the script's deadlines fit inside nextest's 30 s. It now gives numbers the script does not use, and it leaves out the new stop.

### C. The deadlines' source names a document that does not hold the measurements (CLAUDE.md, "the code says where the number came from")

- `scripts/test-postgres:50-51` says "slice E0 measured initdb at 0.6-0.86 s, a start at 0.12 s and a stop at 0.11 s on a 4-core container (PLAN.md, section 4)". Line 75 cites the 0.11 s stop again for the watcher's 10 s.
- PLAN.md section 4 (lines 66-82) has only three timings: "about 2 ms" (the lock timeout), "about 0.9 s" and "about 0.75 s". The 0.6-0.86 s and 0.12 s figures are in FACTORY.md:76, not PLAN.md.
- The 0.11 s stop is recorded nowhere in the repository. I searched every tracked `.md` file and the commit messages: the only other place it appears is 8b1565c's own message. E0's spike was not kept (1e0d8ef).
- So the number behind the new 5 s stop deadline, and behind the watcher's 10 s, which was cold finding 5, has no source anyone can check.
- A smaller instance of the same problem: `apply_schema_failure_tests.rs:44-46` says the E0 check "saw a 1 ms lock timeout reported" after 2 ms (PLAN.md, section 4). PLAN.md:76 gives "about 2 ms" and does not say which `lock_timeout` was set.

## The rework checked and found as stated

- **Library code.**
  - The only change under `src/` outside the tests is documentation (`apply_schema.rs` module documentation and `# Errors`).
  - No option, flag or timing knob was added for tests.
  - `tokio`'s `net` feature is added under `[dev-dependencies]` only.
  - `public-items.txt` is unchanged.
- **Boundary index test** (`apply_schema_tests.rs:297-349`) matches Go's `from_latest_schema_type_test.go:22-62`:
  - the same row distribution, 10000 rows, `ANALYSE`, the same `EXPLAIN` text and parameters, and the same three assertions;
  - only the values are renamed into the quote domain.
  - It runs `ANALYSE` in the same simple-query message as the `INSERT`, inside the implicit transaction, where Go uses two `Exec` calls. That is allowed and does not change the plan.
- **The event trigger** (`apply_schema_failure_tests.rs:104-157`) applies to the whole database, as its comment says.
  - While it exists, it fires on every `ALTER TABLE` of the concurrent tests: each `apply_schema` and the view test's `ADD COLUMN`. It inserts only when `object_identity` is `public.<this test's table>`, so for the other tests it reads `pg_event_trigger_ddl_commands()` and changes nothing.
  - Its body names `{table}_guard` only inside the branch, and PL/pgSQL plans a branch only when it runs, so another session's `search_path` cannot make the trigger fail.
  - The two tests that put `pg_catalog` after their own schema run no `ALTER TABLE` after doing so.
  - It is dropped before the assertions. If the test is killed first, the trigger stays, but it still acts only on that table, and the cluster is deleted after the run.
- **Waits in the new tests.**
  - The lock test's wait is bounded by `lock_timeout = 100ms` on its own session.
  - The socket test fails hard, not hangs, if the `START TRANSACTION` message is not found: the transaction then starts, and `expect_err` panics.
  - Every test is still under nextest's 10 s kill. `connect_timeout` is 5 s.
- **Commit messages.**
  - 8b1565c: the CI pin to `ubuntu-24.04` is in all three jobs. FACTORY.md and PLAN.md now say why, and correct the earlier `ubuntu-latest` claim. The stop on a failed start is as described.
  - f5fa306: 797 tests matches the gate. The founder items and the finding-by-finding account are as stated, apart from finding A above, which the message corrects for 1c9a8c7 but leaves in MAPPING.
- **Whole slice.** My first review's "checked and found as stated" points still hold at f5fa306: the query texts, the golden schema file being byte-identical to Go's, the public surface, the lint relaxations, and no skipping without PostgreSQL. The parts they rest on are unchanged since 1c9a8c7, except documentation.
