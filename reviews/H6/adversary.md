Commit: f6d2187474a3924bea1bdac66b1bb7d5078195f7
Verdict: pass

# Slice H6, test-adversary review, round 2 (confirmed at f6d2187)

This confirms my round-2 pass at `5fe0935` against `f6d2187`, which changed the report, the logs' headers and `TIDY.md` for the cold reviewer's findings. I checked the diff (`git diff 5fe0935 f6d2187 -- . ':!reviews'`) against the raw lines and both PostgreSQL logs. I ran no measurement and made no worktree.

The commit changes no harness and no script. Everything round 2 cleared still holds; the details are under "Round 2's findings" below.

## What the commit changes, and whether it is accurate

### "Result" sentence

It now names two figures where the middle of Rust's runs is above Go's in both runs without being beyond the noise in either:

| Figure | First run, Rust / Go | Confirmation run, Rust / Go |
|---|---|---|
| PostgreSQL embedded append-10 p99 | 2521.1 / 2457.5 µs | 2701.3 / 2618.1 µs |
| PostgreSQL embedded append-100 maximum | 307.7 / 267.2 ms | 290.4 / 247.6 ms |

It names the memory HTTP single-append maximum separately: beyond the noise in the first run (shortfall 3), and with Rust's middle above Go's in the confirmation run too.

This is accurate:

- **First run, memory HTTP single-append maximum.** Rust ranges 411.4 to 534.3 µs and Go 344.6 to 370.7 µs, so the ranges do not overlap. The first-run row of round 1's table was therefore wrong to call it "without being beyond the noise", and the correction is right.
- **Confirmation run.** The ranges overlap: Rust 445.4 to 1362.9 µs, Go 205.4 to 1249.9 µs. The middles are 559.8 against 397.1 µs.

### Slow-append claim in "Found while measuring" and TIDY item 2

The claim is now limited to the three logged cases (`_2` and `_7` in the Rust log, `_2` in the Go log). The measured runs' maxima are said to be of the same size, and the report says it is likely but not shown that they have the same cause.

The measured runs' lines hold only each case's maximum, so this states no more than they show.

### Which tables' first-analysis times the log shows ("Method" and TIDY item 7)

The report now says the times are those of `_1`, `_2` and `_6`, and not of `_7` or of any Go table. This is correct:

- The Rust log has a connection reset for the end of `_0`, `_1` and `_5`.
- It has none for the end of `_6`, the case before `_7`.
- The Go harness's closes leave no reset lines in the Go log.

The three times it gives (2.07, 1.80 and 2.07 s) are unchanged and match the log.

### Logs' recipe

Both logs' headers now say the log was copied before `bench/stop-postgres`, so it has no shutdown lines. That matches both files, which end without shutdown lines.

The copy was made after the harness exited, so the Go log covers the whole harness run. "The logged Go run has no checkpoint" therefore still stands: the Go log was made with `log_checkpoints=on` and has no checkpoint line.

### TIDY item 3(f)

It now says which side each harness difference works against:

- the case order and Rust's timers work against Rust;
- Go's owner filter works against Go.

This matches the report's "Method".

## Round 2's findings: unchanged and still accurate

- **Case order favours Go.** The paragraph "What runs before each case: a difference that favours Go" is unchanged, including the checkpoint at 10:58:45.799 that runs through Rust's HTTP live cases, the analysis of `_7` during Rust's HTTP live-1, and the Go log having "no checkpoint at all". Its remedy is TIDY item 5.
- **Autovacuum timing left in the measurement.** It is still stated in "Method", now with the scope of the log made exact. Its remedy is TIDY item 7.
- **Interpretation.** No sentence calls overlapping ranges equal. The report claims "beyond the noise" only where the tables show it.
- **The two other differences through HTTP.** The paragraph is unchanged: Rust's client and listener timers, and Go's SSE owner filter.

No new bias appears. The report's conclusions claim no more than the raw lines show.

## Class (c) variants that passed

These are unchanged from round 2. They do not fail the slice and are listed for the founder:

- **Time since the cluster started.** Go runs more memory-store cases first, so its PostgreSQL cases start later after the cluster starts. At a 1 s naptime, the autovacuum launcher's timing is effectively random for each case. A test that would refuse it: have both harnesses record each case's start time.
- **Replans after autovacuum's analyses during live cases.** Autovacuum analyses each live table about once a second, and each analysis invalidates cached plans, in both harnesses alike. A test that would refuse it: TIDY item 7's `ANALYZE` after the warm-up, with a naptime long enough that no analysis falls inside a case.
- **Autovacuum workers during memory-store cases.** Workers start about once a second during the memory-store cases, in both harnesses alike. A test that would refuse it: start the cluster only for the PostgreSQL cases.

No worktree was created.
