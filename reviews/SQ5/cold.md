Commit: 2df74e17a6a6dc95cff819d2095bb4dbdf678f3c
Verdict: pass

Cold review of slice SQ5, confirm pass. Base 1a7382a54adb475fbca77c8f2aa499d368efa545; Go reference main 8fb72a1. Go has no SQLite store, so the behaviour is settled by founder decision 115 (a) and by the lead's ruling (option C) recorded in TIDY "2027-01-02, slice SQ5". Earlier passes: 541b2abf (fail, two findings) and 98a305f4 (pass, no findings).

Gate: `scripts/check fast` in a scratch worktree at 2df74e17, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`, exited 0 ("fast gate passed"; 3673 tests run, 3673 passed). The worktree and its target directory have been removed.

Earlier findings: both from 541b2abf stay resolved. `src/` holds no code change against the base other than tests and documentation. No `block_in_place` and no `runtime.rs` are left, and `lifecycle.rs` is as the base has it. The 98a305f4 pass had no findings.

Changes since 98a305f4 (`git diff 98a305f4 2df74e17`, not counting reviews/): `crates/gotoes-sqlite/src/open/tests/lock_tests.rs` (+52) and one paragraph added to TIDY SQ5 point 3. Neither MAPPING.md nor any library code changes.

- The new tests, `given_another_connection_releasing_its_lock_after_the_timeout_when_appended_then_storage` and `..._when_opened_then_storage`: the other connection takes the write lock with `BEGIN IMMEDIATE`, and `released_late` releases it on its own thread 1.5 s later. The append, or the open, must return `Error::Storage` / `OpenError::Storage`, and once the lock has been released the next append, or open, must succeed. A single wait of 1 s (`open.rs:236` `BUSY_TIMEOUT`) ends before the release, and a second wait would end at about 2 s, after it. So the store is refused, and a variant that begins the transaction again gets the lock and fails the test. The 500 ms margin either side is wider than the busy handler's steps of up to 100 ms. The `RELEASED_AFTER_TIMEOUT` doc ("half a timeout after it, and half a timeout before a second wait of 1 s would end") is accurate. Each test thread joins the releasing thread before it asserts, so no thread is left running. The tests are bounded by nextest's per-test deadline and take about 1.5 s each. The adversary's round 2 (`reviews/SQ5/adversary.md`, attempts 1 to 4) reports the retry variants as caught by these tests. That agrees with my own reading of them, and it supports TIDY's "both fail on that variant".
- TIDY's new sentence in point 3 describes the tests, and the survivor they answer, accurately.
- The rest of the slice is as the 98a305f4 pass found it. There are no new or changed public items. The only MAPPING change is a note on the `SqliteStore` traits row, which changes nothing promised and which the code bears out. There are no new dependencies, no `#[allow]` or `#[expect]`, and no test skipped or loosened. The crate docs ("Runtimes" in `lib.rs`, `OpenOptions::open`, `traits.rs`) say what the code does. The brief's requirement of a test that fails on an early refusal, run under a timeout, is met by `tests/served/locked.rs` (at least 900 ms by `std::time::Instant`, under `tokio::time::timeout` of 5 s).

Findings

None.
