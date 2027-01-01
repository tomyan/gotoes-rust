Commit: deb4d57c17ff6f72f3a3185d7351bd1d1eae5e96
Verdict: pass

Second confirm pass of the cold review of slice DO3. I checked the first round's findings (made at bd425306) and the first confirm pass's findings A and B (made at f1cf312d) against deb4d57c, and reviewed `git diff f1cf312d deb4d57c` as new text. Base 3563ea94. Go reference 8fb72a1, which has no Durable Object store. The diff since f1cf312d touches only MAPPING.md (Area O's binding note), TIDY.md (DO3 item 2), scripts/workers-check.mjs (`requireTool`) and this file.

`scripts/check full` was run in a scratch worktree at deb4d57c, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=4. It exited 0, after 374 s. The workers stage took 31 s: the build 26 s, and wrangler answered after 0.9 s. Every check answered 200, `rollback` and `retry` among them. `integers` showed the exact refusal text, and `clock` waited 51 ms for a 50 ms sleep.

## Earlier findings (round 1, at bd425306)

1. **The stage downloads wasm-bindgen at build time: resolved.** FACTORY.md line 56 is unchanged since f1cf312d, and still records the download and the lead's approval. The runner's build error still names it.
2. **Area O's note covered one of the two platform differences: resolved.** MAPPING.md line 418 names both: the integer beyond ±`SEQ_LIMIT` refused as `Real`, and text that is not UTF-8 read as U+FFFD. The third difference, which the first confirm pass found untrue (A), is gone.
3. **"`Unreadable`'s doc is true of both": resolved.** TIDY.md line 1945 is unchanged, and still leaves the doc open with finding 180's docs half.
4. **The stage's own timeout left wrangler and workerd running: resolved.** The signal handler (workers-check.mjs lines 97 to 110) is unchanged. The gap found in the first confirm pass (B) is closed; see below.
5. **The source of `REQUEST_DEADLINE_MS` named the wrong check: resolved.** Unchanged.
6. **`integers` accepted any error: resolved.** Unchanged. The run showed `a historical read failed: Storage { detail: "Invalid column type Real at index: 0, name: seq" }`.
7. **`clock` did not assert that a zero sleep is ready at once: resolved.** Unchanged.
8. **The wrangler version was not checked: resolved.** Unchanged (workers-check.mjs line 241).

## Findings of the first confirm pass (at f1cf312d)

A. **The "third platform difference" (a whole-number real) does not exist: resolved.**
   - MAPPING.md line 418 drops the clause.
   - TIDY.md line 1946 now says "Two remain", and "records both". It says why a whole-number real is not a third: every column is declared `INTEGER` or `TEXT`, so SQLite stores such a real as an integer or as text in both stores. It also says the adversary's note under V28 said otherwise.
   - This matches what I checked with SQLite in the first confirm pass.
   - A grep of MAPPING.md, TIDY.md, FACTORY.md and the crate's sources finds no other statement of the third difference. The remaining "third" in checks/columns.rs line 30 refers to the third test case.

B. **`requireTool`'s `spawnSync` had no deadline: resolved.**
   - workers-check.mjs line 134 now passes `timeout: VERSION_DEADLINE_MS, killSignal: "SIGKILL"`.
   - `VERSION_DEADLINE_MS` is 30 000 (lines 53 to 55), and its source is stated: the measured answer was under a second, with room for a loaded machine.
   - I checked that Node's `spawnSync` returns at the deadline even when a grandchild still holds the pipes. I ran `sh -c "sleep 6 & sleep 10"` with a 1 s timeout and SIGKILL: it returned after 1002 ms with `ETIMEDOUT`. `node_modules/wrangler/bin/wrangler.js` starts the CLI as a child Node process (line 42), so this is the case that matters.
   - On a timeout, `run.error` is set and `requireTool` throws. The stage fails hard, and nothing is swallowed.
   - A SIGTERM from the outer `timeout` during the call is handled once `spawnSync` returns, at most 30 s later.

## New findings

None that change behaviour, public API or the truth of a statement. Two notes, neither blocking:

- FACTORY.md line 56 ("Every wait has a deadline, with its source in the runner: the build 10 minutes, the start 1 minute, each request 30 s, the alarm 15 s, the stop 10 s") does not list the new 30 s version-check deadline. The sentence stays true, since every wait has a deadline and its source is in the runner, but the list is no longer complete. Adding "each version check 30 s" would make it complete.
- If `wrangler --version` ever hangs, SIGKILL at the deadline reaches only wrangler's launcher (`bin/wrangler.js`), not the child Node process it starts. That child is left running after the stage fails. This needs a hung version command. The stage still fails at the deadline, so no wait is unbounded.

No public item changed. `public-surface.txt` and the MAPPING rows are unchanged; only Area O's prose note changed. Items 3 and 4 of the review list have nothing to report.
