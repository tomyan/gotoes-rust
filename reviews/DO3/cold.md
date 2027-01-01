Commit: f1cf312dc44387ba4195870eb10b61f694588348
Verdict: fail

Confirm pass of the cold review of slice DO3. I checked the first round's findings (made at bd425306) against f1cf312d, and reviewed `git diff bd425306 f1cf312d` as new code. Base 3563ea94. Go reference 8fb72a1, which has no Durable Object store.

`scripts/check full` was run in a scratch worktree at f1cf312d, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=4. It exited 0, after 6 min 30 s. The workers stage took 32 s: the build 26 s, wrangler answered after 1.0 s, the checks 2.5 s. Each of the 24 checks answered 200, `rollback` and `retry` among them. `integers` showed the exact refusal text, and `clock` waited 51 ms for a 50 ms sleep.

I also sent SIGTERM to the runner while wrangler was serving the checks. Its handler printed `FAILED: stopped by SIGTERM` and exited 1. No wrangler or workerd process was left, and the `/tmp/gotoes-workers-*` directory was removed.

## Earlier findings

1. **The stage downloads wasm-bindgen at build time: resolved.**
   - FACTORY.md line 56 now records the download: from where, of which version, into which cache, on every fresh CI run, and the lead's approval under decision 114.
   - The text no longer says the stage needs no network.
   - worker-build 0.10.0's `src/binary.rs` (`cache_path`, `dirs_next::cache_dir()`) confirms the cache path `~/.cache/worker-build/wasm-bindgen-<target>-<version>`.
   - When the build fails, the runner's error names the download (workers-check.mjs lines 240 to 247).

2. **Area O's note covered one of the two platform differences: resolved**, in that the note (MAPPING.md line 418) now names the text that is not UTF-8 read as U+FFFD. The third difference added beside it is not true: new finding A.

3. **"`Unreadable`'s doc is true of both": resolved.**
   - TIDY.md line 1945 withdraws the claim.
   - It records that the doc names rusqlite's kinds while the binding also makes `Boolean`, and leaves the doc open with the rest of finding 180's docs half.

4. **The stage's own timeout left wrangler and workerd running: resolved, with one gap (new finding B).**
   - workers-check.mjs lines 96 to 106 add a handler for SIGTERM, SIGINT and SIGHUP. It kills the process groups of every tracked child (`spawnTracked`, used by `run` and `start`) and removes the persisted directory.
   - I confirmed it by the SIGTERM test above.

5. **The source of `REQUEST_DEADLINE_MS` named the wrong check: resolved.** Lines 42 to 44 now name `live` and its two 1 s waits on `POLL_DEADLINE`. `live` took 2016 ms in my run.

6. **`integers` accepted any error: resolved.**
   - checks/limits.rs lines 214 to 218 compare the whole text: `a historical read failed: Storage { detail: "Invalid column type Real at index: 0, name: seq" }`.
   - The run showed that text, and the doc (lines 188 to 190) now says what is asserted.

7. **`clock` did not assert that a zero sleep is ready at once: resolved.**
   - checks/clock.rs lines 94 to 96 poll `sleep(Duration::ZERO)` once with `now_or_never` and require it to be ready.
   - Lines 87 to 89 bound the 50 ms sleep under 450 ms (`SLEEP_SLACK`, whose source is stated). A sleep rounded up to a second now fails.

8. **The wrangler version was not checked: resolved.**
   - workers-check.mjs line 238 runs `wrangler --version` and requires the version that package.json pins (`4.177.0`, line 31). package-lock.json's `node_modules/wrangler` is the same version.
   - The comment in scripts/check (lines 93 to 95) now says this.

## New findings

A. **MAPPING.md line 418 (Area O, the binding note) and TIDY.md line 1946 (DO3 item 2): the "third platform difference" does not exist for the store's tables.**
   - The added text says that "a real with no fraction, written by the application's own SQL, reaches Rust as an integer and is read as one, where the SQLite store refuses it as `Real`". TIDY gives `SET erasure = 1.0` (from `reviews/DO3/adversary.md`, V28) and says the note "records all three".
   - Every column the store reads has INTEGER or TEXT affinity (`crates/gotoes-sqlite/src/common/sql/schema.rs` lines 20 to 62). Both stores create these tables with the same statements.
   - SQLite converts a REAL with no fraction, stored in an INTEGER-affinity column, to an INTEGER when it stores it. In a TEXT column it stores the real as text. So the SQLite store reads `SET erasure = 1.0` as the integer 1, the same as this store, and refuses nothing.
   - I checked it with SQLite itself. On a table `t(a INTEGER, b TEXT, ...)`, inserting `1.0, 1.0` and then running `UPDATE t SET a = CAST(3 AS REAL)` reads back `(3, 'integer', '1.0', 'text')`.
   - The shared SQL selects only plain columns (`read.rs`, `select.rs`, `schema.rs`), so no computed real reaches the reader either.
   - This is why the tests (row_tests.rs line 212, columns.rs line 42) use `1.5`: a whole number would not be refused by either store.
   - The note and item 2 should go back to the two real differences. The adversary's "consequence for the record" under V28 is what is wrong. The binding's doc (binding.rs lines 114 to 124) does not claim this difference and is correct.

B. **scripts/workers-check.mjs line 131: `requireTool`'s `spawnSync` has no deadline, and the new signal handler stops the outer timeout from ending the runner while it runs.**
   - `spawnSync(command, args, { encoding: "utf8" })` passes no `timeout`. This slice adds a third call of it, `wrangler --version` (line 238), to the `worker-build --version` call.
   - Before the handler, the stage's `timeout --foreground 900` SIGTERM killed `node` at once, whatever it was doing.
   - Now the handler (line 98) replaces the default action. Node cannot run a JavaScript handler while `spawnSync` blocks, and `timeout --foreground` never escalates to SIGKILL. So a hung `--version` call keeps the stage running with no deadline.
   - I checked this with a Node script that has a SIGTERM handler and calls `spawnSync("sleep", ["5"])`, run under `timeout --foreground 1`. It ran for 5.0 s, and the handler never ran.
   - This breaks CLAUDE.md's rule that every wait has a deadline. FACTORY.md line 56 ("When that outer limit, or Ctrl-C, stops the runner, its signal handler kills wrangler and workerd") does not hold during these calls. A `timeout` option on the `spawnSync`, with its source stated, would close it.

No public item changed. `public-surface.txt` and the MAPPING rows are unchanged; only Area O's prose note changed. So items 3 and 4 of the review list have nothing to report.

The new checks look right:
- `rollback` asserts the storage's refusal text, no stored events, the counter `(0, None)`, the alarm already set for `quote-1`, and then sequence 1.
- `retry` asserts `Error::Storage`, and an alarm within [before + `INTERVAL`, after + `INTERVAL` + 1 ms]. This matches the `run_alarm` row's failure rule (MAPPING.md line 434).
- The stricter `append` compares the whole `Health` with the doc at traits.rs line 183, and the `Debug` text with store.rs line 150.
