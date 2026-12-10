Commit: 86ea1f5ca61710d39986b6c2aa4cff32da9812fd
Verdict: fail

Cold review of slice H3, third round (confirm pass). Base 6f5d8b6, Go
reference gotoesdev/gotoes d9c89c7. Second round: 99a0999, verdict fail
(findings A to G).

What I checked at this commit:

- `scripts/check full` (CARGO_BUILD_JOBS=4): exit 0, "full gate passed".
- `git diff 99a0999 86ea1f5 -- . ':!reviews'` touches only comments in
  `crates/gotoes-bench` and `bench/go/main.go`, two test cases in
  `crates/gotoes-bench/src/live/tests.rs`, the report and `TIDY.md`. No
  library code or public item changed.
- `bench/summarise docs/measurements/2026-12-10-latency.jsonl` reproduces
  every table row of the report exactly (diff of the `|` lines is empty).
- Commit `7164e60` removes the count-0 cases of the duplicate and
  stream-error tests. With no counted event, `measure_live` does not
  promise to see a fault after the last, uncounted event, so those cases
  asserted something the code does not do; the adversary's entry 14 asked
  for this. The remaining cases (counts 3 and 1) still test what the
  report states ("a second delivery or an error after the last counted one
  is seen"). Not a loosening.
- `TIDY.md` item 8 lists the adversary's survivors m10, m11, m14, n02, n03,
  n04, n05b, n08, n09, n10, n12, n13, n14, n16, n17 as `reviews/H3/adversary.md`
  names them, and entry 14 as done.

## Earlier findings

A. p99 rank in `options.rs`. **Resolved.** `options.rs:17-18` now says
   "the sample at rank 1980, the 21st largest", which is
   `ceil(0.99 * 2000)` by the rule in `stats.rs`.

B. "whose timer is outside the span timed". **Resolved.** `append.rs:22-26`
   and the report's "Deadlines" paragraph now say the deadline is set before
   the clock starts and Tokio makes and registers the timer the first time
   the call waits, inside the span. True of `within`
   (`deadline.rs`, `tokio::time::timeout`) and Tokio 1.54.1. The added
   statement about Go is also true: under a context whose `Done()` is not
   nil, `lib/pq` v1.10.9 `conn.watchCancel` (`conn_go18.go:102-105`)
   starts a goroutine for each statement; the Go appends run under
   `context.WithTimeout` (`append.go:29`). Live spans start at the append's
   return in both harnesses (`live.rs:197-203`, `live.go:94-101`).

C. "Every call has a deadline of 30 s". **Resolved.** The "Deadlines"
   paragraph and `TIDY.md` item 5 now say which calls have which deadline.
   Checked: Rust appends, and PostgreSQL connect, schema, start and close,
   under `within` (`targets.rs:38-41,63-76`); the memory store's `start`
   and `close` are synchronous (`targets.rs:31-35,45-51`); live opening
   10 s and delivery 5 s in both harnesses (`live.rs:35,39`,
   `live.go:26,28`); Go's store start and schema get the case context of
   10 minutes (`main.go:86-87`, `targets.go:52-77`); Go's server is stopped
   by a deferred `stop` when the case returns (`main.go`, `runCase`); Go's
   `Close` calls take no context.

D. Long-poll loss in the threads data left out. **Resolved in substance**:
   sequence 1020 in `2026-12-10-latency-threads.jsonl` is now named in the
   report and `TIDY.md` item 2. The counts that go with it are not right;
   see new finding H.

E. `TIDY.md` item 4's figures. **Resolved.** "51.3 to 60.0 µs against Go's
   11.2 to 18.5 µs" are the one-stream medians of the committed
   `2026-12-10-latency-main-thread.jsonl` (Rust 51339, 58759, 60004 ns; Go
   11223, 13347, 18471 ns).

F. Go swallows close and serve errors. **Resolved** as a statement: the
   report's list of differences and `TIDY.md` item 5 now say the Go harness
   ignores them and the Rust harness fails on them (`targets.go:58,78,178,
   179`; `targets.rs` `shut`, `stop`). No figure depends on them.

G. `caseDeadline`'s source. **Resolved.** `main.go:67-69` now says "about
   30 to 40 s". From the committed quantiles (median, p90, p99, max of 2000
   calls), Go's PostgreSQL embedded `append-100` cases take between about
   17 and 48 s of counted calls in each round; 30 to 40 s lies within that,
   and ten minutes is well clear.

## New finding

H. **The long-poll loss counts are not counts of cases, under any reading
   of "case".** Report line 124 and `TIDY.md` item 2: "in 2 of the 18
   long-poll cases of `2026-12-10-latency-main-thread.jsonl`", "in 1 of the
   12 of `2026-12-10-latency-threads.jsonl`", "none in the final rounds'
   18".
   - The Go harness runs four long-poll cases a run (memory and PostgreSQL,
     `live-1` and `live-10`; `main.go:79-98`). The main-thread file holds
     three runs, so 12 cases, of which 2 failed; the threads file holds
     memory only, 2 rounds at 1 and 4 threads, so 8 cases, of which 1
     failed; the final rounds hold 12 cases.
   - Counted as result lines (`live-10` writes `live-10` and `live-10-last`,
     so 6 a run), the main-thread file has 18 slots of which 3 are missing
     (round 1 memory `live-1`; round 2 memory `live-10` and its
     `live-10-last`, replaced by one failure line), and the threads file 12
     slots of which 2 are missing.
   So "2 of 18" and "1 of 12" mix the two counts. Checked by listing the
   `http-longpoll` lines of each file: 17 lines in the main-thread file (2
   failure lines), 11 in the threads file (1 failure line), 18 in the final
   file (none). Say "2 of the 12 long-poll cases", "1 of the 8" and "none of
   the final rounds' 12" (or count lines throughout).

## Verdict

Fail on H only: a count in the report and in `TIDY.md` that the committed
data does not give. Findings A to G of the second round are resolved. The
tables, the deadline statements, the noise figures and the shortfall
classification are true of the code and the committed raw data, and the
gate passes.
