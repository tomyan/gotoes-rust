Commit: 2edec457e0a188a066e17474cc86470d8022f036
Verdict: pass

Cold review of slice H3, fourth round (confirm pass). Base 6f5d8b6, Go
reference gotoesdev/gotoes d9c89c7. Third round: 86ea1f5, verdict fail
(finding H).

What I checked at this commit:

- `scripts/check full` (CARGO_BUILD_JOBS=4): exit 0, "full gate passed".
- `git diff 86ea1f5 2edec45 -- . ':!reviews'` changes one line of
  `docs/measurements/2026-12-10-latency.md` (line 124) and one line of
  `TIDY.md` (H3 item 2), both the long-poll loss counts. Nothing else
  outside `reviews/` changed; no code, test or public item.

## Earlier findings

A. p99 rank in `options.rs`. **Resolved** (third round); unchanged since.

B. "whose timer is outside the span timed". **Resolved** (third round);
   unchanged since.

C. "Every call has a deadline of 30 s". **Resolved** (third round);
   unchanged since.

D. Long-poll loss in the threads data left out. **Resolved**: sequence 1020
   is named in the report and `TIDY.md` item 2, now with a count the data
   gives (see H).

E. `TIDY.md` item 4's figures. **Resolved** (third round); unchanged since.

F. Go swallows close and serve errors. **Resolved** (third round);
   unchanged since.

G. `caseDeadline`'s source. **Resolved** (third round); unchanged since.

H. Long-poll loss counts. **Resolved.** The report now says "2 of the 12
   long-poll cases of `2026-12-10-latency-main-thread.jsonl`", "1 of the 8
   of `2026-12-10-latency-threads.jsonl`" and "none of the final rounds'
   12", and `TIDY.md` item 2 says "2 of the 12" and "1 of the 8". Checked
   against the `http-longpoll` lines of each committed file:
   - main-thread: three rounds of four cases (memory and PostgreSQL,
     `live-1` and `live-10`) = 12; two failure lines (round 1 memory
     `live-1`, sequence 708; round 2 memory `live-10`, sequence 819).
   - threads: memory only, two rounds at 1 and 4 threads, two cases each =
     8; one failure line (round 1, 4 threads, `live-10`, sequence 1020).
   - final (`2026-12-10-latency.jsonl`): three rounds of four cases = 12;
     no failure line.
   The added parenthetical, "a run has four long-poll cases: one and ten
   streams on each store; a failed ten-stream case writes no `live-10-last`
   line", is true of the main and final runs and of the files (the failed
   `live-10` cases have no `live-10-last` line). The threads file's runs
   are memory only, which the report's line 9 and line 56 already place as
   the worker-thread experiment; its count of 8 is right.

## New findings

None.

## Verdict

Pass. Findings A to H are resolved; the only change since 86ea1f5 outside
`reviews/` is the corrected count, which the committed data gives, and the
gate passes.
