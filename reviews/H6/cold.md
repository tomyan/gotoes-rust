Commit: 5fe09359887d12add144357e943006866b35807c
Verdict: fail

Cold review of slice H6, confirm pass (round 2), against 5fe0935. Round 1 was at 7954ec1.

## What changed

`git diff 7954ec1 5fe0935 -- . ':!reviews'` touches only `docs/measurements/` and `TIDY.md`. Nothing under `bench/`, `crates/` or `scripts/` changed. So the round-1 `scripts/check full` result (exit 0 at 7954ec1) covers this commit's code, and it was not run again. The table rows of the report are unchanged; I compared them line by line with 7954ec1's, and round 1 checked those against `bench/summarise`.

## Round-1 findings, at 5fe0935

1. **Heading said 250 to 320 ms.** Fixed. It now gives 230 to 412 ms (line 173).
2. **Go side claimed without evidence.** Partly answered. A Go harness run was added with PostgreSQL logging (`2026-12-18-latency-postgres-log-go.txt`/`.jsonl`). It shows one slow statement, 248.3 ms on `bench_go_10703_2`, ending at 17.574. It starts 2.7 ms after the end of the first vacuum, at 17.323, and ends 132 ms after the first analysis, at 17.442. The harness maximum is 251.3 ms (251286907 ns). What remains is finding A below.
3. **"Four slices".** Fixed. Line 39 now says "five slices".
4. **"Medians are equal".** Fixed in the report (line 162) and in `TIDY.md` (line 1578): both now say "within the noise of each other".
5. **Shortfall 3 values out of round order.** Fixed. Line 164 now gives them in round order: Go 347.8, 370.7, 344.6 and Rust 419.0, 411.4, 534.3. The confirmation run is Go 205.4, 1249.9, 397.1 and Rust 559.8, 445.4, 1362.9. All of these match the raw lines.
6. **Memory store's live-10-last in both runs.** Fixed. Line 169 now separates `live-10` (both runs) from `live-10-last` (first run).
7. **"Main 8732b4b".** Fixed. The log header now says "The slice's branch at 8732b4b (main 0ab46dd with commit 8732b4b ...)".
8. **Slow statements not shown to be append-100 batches.** Fixed. The Rust log `.txt` now keeps the statement text and the `DETAIL` lines. Each of the three slow statements names its table: `bench_rust_18487_2`, `bench_rust_18487_7` and `bench_go_10703_2`. Each binds parameters up to `$1001`, which is 1 + 100 × 10 parameters: 100 rows.
9. **The `tidy:` kind.** Disclosed in `TIDY.md` item 3(g) for the lead.
   - The author's case: "factory: [does] not cover a script that is not the gate".
   - Against it: `scripts/commit-check`'s header lists "tooling" under `factory:`.
   - This is the lead's call, as before, and does not decide the verdict.

## New numbers and claims checked against the raw lines and logs, and found to hold

- **Line 5, the three figures named.** The values hold: 2521.1/2457.5 and 2701.3/2618.1 µs, 307.7/267.2 and 290.4/247.6 ms, 419.0/347.8 and 559.8/397.1 µs. Finding A is about which figures are named.
- **Line 28, first analyses.**
  - `_1` at 17.924 after the reset at 15.851 is 2.07 s.
  - `_2` at 20.139 after 18.340 is 1.80 s.
  - `_6` at 38.608 after 36.536 is 2.07 s.
  - The append-10 case ran from 15.851 to 18.340, about 2.5 s.
  - The p90s of 1726.1 and 1876.5 µs against medians of 793.6 and 775.7 µs come from the table.
- **Line 32, the case order.**
  - The Rust order holds (`crates/gotoes-bench/src/run.rs`, `CASES` and the transport loop).
  - The Go order holds (`bench/go/main.go`, `runStore`, which skips HTTP cases with size > 1).
  - 2100 × 100 = 210 000 rows.
  - The Rust log has `checkpoint starting: wal` at 10:58:45.799 and no `checkpoint complete` before its last line, 10:58:56.647.
  - `_7` is analysed at 10:58:48.388, after its case's reset at 47.718 and before `_8`'s first analysis at 49.144.
  - The Go log has no checkpoint line.
  - The logged Rust run's HTTP live-1 p99 is 1701187 ns. The measured runs' highest Rust HTTP live-1 p99 is 1189.1 µs. The logged run's HTTP append-1 p99 is 1689 µs, above the measured runs' highest, 1553.5 µs.
- **Line 34, timers and filters.**
  - `Settings::DEFAULT_REQUEST_TIMEOUT` is 30 s. The attempt is wrapped in `tokio::time::timeout` (`exchange.rs`).
  - `targets.rs:94` applies `write_timeout_listener`.
  - Go's `eventclient.New` builds `&http.Client{}` with no timeout (`internal/eventclient/client.go:32`).
  - `bench/go/targets.go` builds `&http.Server{Handler: mux}` with no write timeout.
  - `sse.DefaultWriteTimeout` is 15 s (`sse/config.go:62`).
  - Go's read grant filters on `Owners: ["default"]` and the namespace, and the Rust harness filters on the namespace alone (`live.rs:119`).
- **Line 173 and `TIDY.md` item 2, the logged runs.** The maxima 321.1, 246.5 and 251.3 ms come from the two log `.jsonl` files. "Within 6 ms" holds: 5.6, 2.5 and 2.7 ms. "113 to 150 ms" holds: 150, 113 and 132 ms. No lock-wait line appears in either log. The one checkpoint, at 45.799, is after all three statements.
- **`TIDY.md` items 5 to 7.** They agree with the report and the logs.

## Findings

A. **The new "Result" sentence calls a shortfall "not beyond the noise"** (`docs/measurements/2026-12-18-latency.md:5`). It says "three figures have Rust's middle above Go's in both runs without being beyond the noise", and one of the three is "the memory store's HTTP single append's maximum (419.0 against 347.8 µs ...)". That figure is beyond the noise in the first run: it is shortfall 3 (line 164), and `bench/summarise` names `max` in that row's "slower" column (line 77).
   - The set is drawn inconsistently. The memory store's embedded single-append median also has Rust's middle above Go's in both runs (first run 1.9 against 1.8 µs; confirmation run 1828 against 1822 ns). It is left out, presumably because it is a shortfall in one run, which is exactly the case of the HTTP maximum.
   - A recomputation over both files gives exactly two figures with Rust's middle above Go's in both runs and beyond the noise in neither: the PostgreSQL embedded batch of 10's p99 and the batch of 100's maximum.
   - Change it to "two figures", and give the HTTP maximum as the shortfall it is ("beyond the noise in the first run, and above Go's middle in the confirmation run"). Shortfall 3 already says the latter.

B. **The heading and the TIDY title generalise from three logged cases to every measured case** (`docs/measurements/2026-12-18-latency.md:173`, and `TIDY.md` item 2's title at line 1579).
   - Line 173's heading reads "In both harnesses, the maximum of each PostgreSQL append-100 case, 230 to 412 ms, is an append beside its table's first automatic vacuum and analysis". The paragraph ends "So it is one append a case, beside the first analysis, in Go's store and the port's alike".
   - TIDY's title reads "One append of 100 events a case takes 230 to 412 ms beside ...".
   - Timing beside the first vacuum and analysis is shown only for the three append-100 cases of the two logged runs. Those three are 242.5 to 318.4 ms, inside 230 to 412.
   - For the 18 append-100 cases of the two measured runs (2 runs × 3 rounds × Go embedded, Rust embedded, Rust HTTP), the files hold only each case's maximum. Nothing shows when that maximum ran, or that it was one append.
   - The logged runs make the explanation likely, but the sentence states it as observed for each case. Say what was observed: "In the two logged runs, the maximum of each append-100 case is one append beside the table's first vacuum and analysis; the measured runs' maxima, 230 to 412 ms, are in the same range."

C. **"Each append table" is said where three tables are shown** (`docs/measurements/2026-12-18-latency.md:28`; `TIDY.md` item 7, line 1584).
   - Line 28 says "each append table's first analysis is logged 1.8 to 2.1 s after the case before it ended" and names `_1`, `_2` and `_6`. TIDY item 7 says "the first analysis of each append table still comes about 2 s into its case".
   - The Rust log has no reset marking the end of the case before `_7`, between 36.536 and 40.795, so `_7`'s place in its case is not shown.
   - The Go log has no reset lines at all, so none of Go's tables are shown.
   - `_0` and `_5` are first analysed after their own case's reset (16.850 after 15.851; 36.557 after 36.536).
   - "Each" claims more than the log shows. Write "for the three append tables whose preceding case's end is logged (`_1`, `_2`, `_6`)", or similar.

D. **TIDY item 3(f) says the reviews' differences all work against Rust** (`TIDY.md` line 1580). It says "the two differences the reviews found in it (items 5 and 6) date from H3 and work against Rust".
   - Item 6 includes Go's owner filter. Item 6 itself and the report (line 34) say it "costs Go a little".
   - "In it" means `crates/gotoes-bench`, but item 6's Go-side timers and filter are in `bench/go/targets.go`.
   - Change it to "items 5 and 6 date from H3; item 5 and item 6's timers work against Rust, item 6's owner filter against Go".

E. **The logs' "whole log" claim needs one more line** (`2026-12-18-latency-postgres-log.txt:11` and `-go.txt`).
   - The headers say "Below this header, the server's log unchanged", and the report (line 12) says "the rest is the server's whole log".
   - The recipe ends with `bench/stop-postgres "$d"`, which deletes `$d` and the `server.log` inside it. Yet neither log has the shutdown lines a fast stop writes (`received fast shutdown request`, `shutting down`, the shutdown checkpoint).
   - So each log was copied before the stop, and the recipe does not show that step. This bears on line 32's "has not ended when the log ends".
   - Add the copy step to the recipe, and say the log runs to the copy, not to the server's stop.

Not findings:
- The British spelling holds.
- The new Go-side claims were checked against the Go checkout at d9c89c7 (`internal/eventclient/client.go`, `sse/config.go`).
- No code, harness or public item changed.

## Verdict

Fail on A and B. Each states something the files do not support, and each is a one-sentence fix. C to E are smaller corrections of the same kind.
