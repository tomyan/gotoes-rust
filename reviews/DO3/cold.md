Commit: bd425306fb8da62ba050881364a977de6a834f62
Verdict: fail

Cold review of slice DO3: `git diff 3563ea94 bd425306`. Go reference 8fb72a1. Go has no Durable Object store, so I used the store contract, Area Q and Area O as the reference.

`scripts/check full` was run in a scratch worktree at bd425306, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=4. It exited 0. Each of the 22 checks answered 200. The Worker's build took 32 s from an empty target. wrangler answered after 1.3 s. The checks took 2.6 s, and `live` took 2019 ms of that.

What holds:
- The runner calls every entry of the Worker's `CHECKS` table: 17 in its `CHECKS` list, plus `alarm-arm`, `alarm-record`, `reopen-write`, `reopen-read`, and `nothing` as the start probe.
- A missing worker-build, a worker-build of another version, or a missing `node_modules/.bin/wrangler` fails the stage.
- The `columns` check tells the old binding from the new. The old `read` refused `SET erasure = 'yes', actor = X'00'` and `SET actor = X'00'` with its own text.
- The binding change matches `gotoes-sqlite/src/connection.rs` for a real and for a blob. Every integer and text column has integer or text affinity. So a real that is a whole number cannot be stored in a column the store reads, and the platform difference is limited to the integer and UTF-8 cases TIDY item 2 names.

## Findings

1. **FACTORY.md line 56 and scripts/workers-check.mjs: the stage downloads wasm-bindgen at build time, so "the stage needs no network once the tools are installed" is false.**
   - worker-build 0.10.0 (`src/binary.rs`, `get_binary`) looks for `wasm-bindgen` 0.2.132 in `$XDG_CACHE_HOME/worker-build`. When it is not there, it downloads it from `https://github.com/wasm-bindgen/wasm-bindgen/releases/...`. There is no checksum beyond the version.
   - I ran `worker-build --release --no-opt` in the Worker with an empty `XDG_CACHE_HOME` and the proxy pointed at a closed port. It printed `Downloading Wasm Bindgen@0.2.132...`, failed five times, and ended with `Error: Failed to download Wasm Bindgen after 5 attempts`.
   - CI starts with an empty cache, so every CI run of the stage fetches this binary.
   - FACTORY names only wasm-opt as something worker-build would download. decision 114 approves Node.js, wrangler and worker-build; it does not approve a binary fetched at run time.
   - The docs should state the download. Or the tool should be pinned and installed beforehand, through `WASM_BINDGEN_BIN` or the cache; that choice is the founder's.

2. **TIDY.md line 1946 (DO3 item 2) says "`MAPPING.md` Area O's note on the binding says so". The note covers only one of the two differences.**
   - Item 2 names two differences: an integer beyond ±`SEQ_LIMIT` read as `Real`, and text that is not UTF-8 read as U+FFFD with no refusal.
   - Area O's note on the binding (MAPPING.md line 418) states only the integer difference.
   - The note's sentence "A value read back that is not an integer within ±`SEQ_LIMIT` ..., text or NULL is refused only when the store reads its column ... as the SQLite store refuses a column of the wrong type" says nothing about text that is not UTF-8. The SQLite store refuses such text (`invalid utf-8 sequence of 1 bytes from index 0 at index 1`, row_tests.rs line 237). This store reads it as `"\u{FFFD}"`: checks/columns.rs line 83, confirmed in the run.
   - This is a behaviour difference an application can meet, and the approved area's text leaves it out.

3. **TIDY.md line 1945 (DO3 item 1) says "`Unreadable`'s doc is true of both". It is not.**
   - `crates/gotoes-sqlite/src/common/database.rs` lines 40 to 49 describe `Unreadable` as "a real, a blob, or text that is not UTF-8", with `kind` "as rusqlite names it: `Real`, `Blob` or `Text`".
   - `crates/gotoes-durableobject/src/binding.rs` line 132 now makes `Unreadable { kind: "Boolean", .. }`, which is none of these. `binding/tests.rs` lines 75 and 90 assert `Invalid column type Boolean ...`, a text rusqlite never gives.
   - Either the doc or the claim has to change. The doc lives in the shared code, which this slice may not edit except for a fault. The claim can simply be corrected.

4. **scripts/workers-check.mjs lines 527, 570 and scripts/check line 96: on the stage's own timeout, wrangler and workerd are left running.**
   - Both children are spawned with `detached: true`, in their own process group. They are killed only in `finally` blocks and `stop()`.
   - `timeout --foreground 900` sends SIGTERM to `node` alone. Node has no handler for it, so it exits without running those `finally` blocks. wrangler dev and workerd are left running and the persisted temporary directory stays. Ctrl-C on `scripts/check` does the same, because SIGINT goes to the foreground group only.
   - I reproduced this with a Node script that spawns a detached `sleep` and kills its group in `finally`: under `timeout --foreground 2` the script exited 124 and the `sleep` was still running.
   - The outer 900 s is not reached only in unusual runs. The inner deadlines add up to more: build 600 s, two starts of 60 s (each able to overrun by up to one 30 s request), 22 requests of 30 s, two alarm waits of 15 s, and four stops of 10 s. So when the Worker hangs, the outer timeout is the deadline that acts, and the process cleanup is skipped.
   - The comment in scripts/check ("fifteen minutes covers the ten the build may take and the rest") holds only for the measured runs. A SIGTERM/SIGINT handler in the runner that stops the process groups would close this.

5. **scripts/workers-check.mjs lines 40 to 41: the stated source of `REQUEST_DEADLINE_MS` is not true.** The comment says "The slowest check, `size`, ... answered in under 2 s". The slowest check is `live`, which waits twice on `POLL_DEADLINE` by design: 2019 ms in my run, and FACTORY line 56 itself says "2 s of it the live check's two waits". `size` took 238 ms. The 30 s deadline is still generous, but its stated reason names the wrong check.

6. **checks/limits.rs lines 415 to 417: the assertion is weaker than its doc.**
   - The doc (lines 386 to 391) says `AfterSeq(2^53)` "reaches the copy, whose sequence the storage cannot give as an exact number". The check asserts only `reached.is_err()`, so any failure passes: a poll that times out in `within`, or a different storage error.
   - The run shows the intended error, `Storage { detail: "Invalid column type Real at index: 0, name: seq" }`, but the check does not require it. Comparing the detail would make it assert what it says.

7. **checks/clock.rs lines 398 to 400 and 418 to 419: the doc says "a sleep of zero is ready at once". The check does not assert that.** It awaits `clock.sleep(Duration::ZERO)` and checks nothing about how long it took. A zero sleep that waited, for example, a full timer tick or several seconds would pass, up to the runner's 30 s request deadline.

8. **scripts/check lines 92 to 93: the comment says the stage "fails when ... the wrangler of package-lock.json (`npm ci`) ... is missing". The runner only checks that `node_modules/.bin/wrangler` exists** (workers-check.mjs line 626). A wrangler of another version, from `npm install` or a stale `node_modules`, runs without complaint. worker-build's version, by contrast, is checked. This is minor, and it matters only for a local run, since CI runs `npm ci`. Either check the version against `package-lock.json`, or reword the comment.

No public item changed. `scripts/public-surface` and MAPPING.md rows are untouched apart from Area O's notes, so items 3 and 4 of the review list have nothing to report. The `#[expect]`s in the Worker (clock.rs line 359, alarm.rs line 146) have true reasons.
