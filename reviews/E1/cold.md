Commit: 1bbe6250a3df46dd21bbab188258865bd024fdc2
Verdict: pass

Second confirm cold review of slice E1. The commits reviewed are f4cf2c8 (factory) and 1bbe625 (slice), on top of 3964b9f (reviews), which recorded the cold failure of f5fa306. I read `git diff f5fa306..1bbe625 -- . ':!reviews'`, which covers `.config/nextest.toml`, `FACTORY.md`, `MAPPING.md`, `TIDY.md`, `scripts/test-postgres` and two test files. Go reference: gotoesdev/gotoes at d9c89c7. I judged the whole slice again only where these commits touch it.

## Gate

`scripts/check full` at 1bbe625 exited 0 on the first run: 799 tests passed (nextest summary 8.7 s) and the machine's load average was about 1. It was not rerun. No PostgreSQL directory from the run was left behind; a `/tmp/gotoes-test-pg.*` directory that appeared afterwards belonged to another agent's run and was gone a minute later.

## Earlier findings

### A. MAPPING said no test can tell the lock from no lock. Fixed.

`MAPPING.md:335` (row `dropRetiredColumns`) now says a test tells the lock from no lock. That test reads the table from another session and sets a short `lock_timeout`, and the error names the lock step only when the lock is taken. That matches `apply_schema_failure_tests.rs:33-67`, which I checked in the previous review.

### B. nextest.toml gave the setup script's old deadlines. Fixed.

`.config/nextest.toml:21-23` now gives 10 s for initdb, and 5 s each for the start and for the stop after a failed start. These are the values at `scripts/test-postgres:57,62,66`.

### C. Citations of PLAN.md section 4 for E0 timings it does not hold. Fixed.

- `FACTORY.md:76` now records the stop at 0.11 s, fast or immediate, beside initdb (0.6 to 0.86 s) and the start (0.12 s).
- `FACTORY.md:78` records the lock-timeout observation: `lock_timeout` set to 1 ms, refused with 55P03 after 1.97 ms.
- I compared these with the E0 report (`e0-report.md`). The table at lines 158-160 gives initdb 0.6–0.86 s, `pg_ctl start` 0.12 s and `pg_ctl stop` (fast or immediate) 0.11 s. Lines 45 and 62 give `SET LOCAL lock_timeout = '1ms'` and the fill refused "after 1.97 ms with code=55P03". Every figure matches.
- Both `scripts/test-postgres:50-52` and the test comment at `apply_schema_failure_tests.rs:44-47` now cite FACTORY.md, "Tests that need PostgreSQL", and that section holds every number they give. Both cite that section, including the watcher's 0.11 s at `scripts/test-postgres:75`. In the test comment, "2 ms" is a rounding of 1.97 ms, and "a 1 ms lock timeout" is the 1 ms setting.
- No other file in the diff cites PLAN.md section 4. The citation at `Cargo.toml:16`, which these commits did not change, still holds: PLAN.md section 4 gives the versions.

## New tests (1bbe625)

The two new tests are at `check_table_failure_tests.rs:97-158`.

- **The indexes test.** A table `pg_index (carrier int)` in the session's own schema, placed ahead of `pg_catalog`, leaves the exists query and the columns query untouched. `COLUMNS_QUERY` reads `pg_attribute` and `pg_attrdef`, at `queries.rs:12-17`. `INDEXES_QUERY` names `pg_index i` and selects `i.indexrelid`, at `queries.rs:21-25`, so it fails on the server with "column i.indexrelid does not exist".
- **The constraints test.** A PL/pgSQL `pg_get_constraintdef(oid)` that raises an exception is resolved before `pg_catalog`'s function of the same signature. Only `CONSTRAINTS_QUERY` calls it (`queries.rs:29-30`). The table that `apply_schema` creates has constraints, so the function runs and the query fails with "quote constraints unavailable".
- **The assertions.** Both tests assert the full `Display` text, the `CatalogueQuery` variant, and a `tokio_postgres::Error` source that holds a server error. `search_path` is changed only after `apply_schema`, so `apply_schema` is not affected.
- **The mutant claim.** The commit message says n05 and n06 each fail one test. I checked this myself, on a copy of the worktree that I have since deleted; the worktree itself was not modified. I applied each diff from `reviews/E1/adversary.md` to `schema_check/database.rs`. Under n05 only the indexes test failed (8 of 9 `catalogue` tests passed). Under n06 only the constraints test failed. The claim is true.
- **Rules.** Both tests say "No Go test" and are in a `*_tests.rs` file. No library code changed: the diff touches no file under `src/` except test files.

## Commit messages and TIDY

- **f4cf2c8.** Its message is accurate. The stop time and the lock-timeout observation are added to FACTORY.md, the script cites that section, and nextest.toml gives the deadlines that 8b1565c set. FACTORY.md:78 also adds a factory rule: a test that needs a lock wait to fail sets a short `lock_timeout`. That is the lead's to record and follows from the observation.
- **1bbe625.** Its message is accurate. The count of 799 tests matches the gate. The MAPPING and comment changes are as described.
- **TIDY.md:89-91.** Note 1 matches what the fidelity reviews say about Go's `internal/testutil` fixture test. "A8" is the LEDGER row for `internal/testutil` (`LEDGER.md:9`). Note 2 matches adversary round 2's m29, which is class (c).

## Findings

None.
