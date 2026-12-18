Commit: f6d2187474a3924bea1bdac66b1bb7d5078195f7
Verdict: pass

Cold review of slice H6, second confirm pass, against f6d2187. Earlier rounds were at 7954ec1 and 5fe0935.

## What changed

`git diff 5fe0935 f6d2187 -- . ':!reviews'` touches only these files:
- `docs/measurements/2026-12-18-latency.md`;
- the headers of the two log `.txt` files;
- `TIDY.md`.

No code, harness or script changed since 7954ec1. So the round-1 `scripts/check full` result (exit 0) still covers the code, and it was not run again. No table row changed.

## Findings A to E of 5fe0935, at f6d2187

A. **Fixed.**
   - `docs/measurements/2026-12-18-latency.md:5` now names two figures with Rust's middle above Go's in both runs and beyond the noise in neither: the PostgreSQL embedded batch of 10's p99 and the batch of 100's maximum.
   - These are exactly the two my recomputation over both `.jsonl` files found.
   - The memory store's HTTP single-append maximum is now given as beyond the noise in the first run (shortfall 3), with Rust's middle above Go's in the confirmation run (559.8 against 397.1 µs). This matches the raw lines.

B. **Fixed.**
   - The heading at line 173 now limits the claim to "the three logged append-100 cases, two in the Rust log and one in the Go log".
   - For the measured cases it says only that their maxima, 230 to 412 ms, "are of the same size".
   - The paragraph ends by saying that the same cause in the measured runs "is likely and not shown".
   - `TIDY.md` item 2's title now reads "is in the logged cases one append beside ...".

C. **Fixed.**
   - Line 28 now limits the 1.8 to 2.1 s figure to `_1`, `_2` and `_6`, and says it is not shown for `_7` or for any table of the Go log.
   - `TIDY.md` item 7 gives the figure as "1.8 to 2.1 s for the three tables of the logged Rust run whose case's start the log shows".

D. **Fixed.** `TIDY.md` item 3(f) now says:
   - the case order and Rust's timers work against Rust;
   - Go's owner filter works against Go;
   - the owner filter is in `bench/go`.

E. **Fixed.**
   - Both log headers now give the copy step: `cp "$d/server.log" log.txt` before `bench/stop-postgres`, "which deletes the directory".
   - They say the log is "as copied before the stop, unchanged (so it has no shutdown lines)".
   - Report line 12 says "the server's log, copied before the cluster was stopped".
   - Line 32's "has not ended when the log ends" is now accurate as written.

## Nothing new claims more than the files show

Each changed sentence was checked against the raw lines and the two logs:
- the 559.8 and 397.1 µs figures;
- the resets and analysis times of `_1`, `_2` and `_6`;
- the absence of reset lines before `_7` and in the Go log;
- the copy step against the logs' last lines, which have no shutdown lines.

No new number was introduced.

## Remark, not a finding

`TIDY.md` item 3(c) still says "each run's whole server log ... are kept". Read as the server's log over the whole harness run, it is true: the copy was taken after the run's last case, and the shutdown that follows is not part of the run. The log headers now state exactly what was kept. Dropping "whole" would match them word for word.

## Finding 9 of 7954ec1

The `tidy:` kind of 8732b4b is left with the lead, as disclosed in `TIDY.md` item 3(g). `scripts/commit-check` accepts it. It does not decide the verdict.
