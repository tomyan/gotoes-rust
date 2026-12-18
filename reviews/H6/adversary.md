Commit: 5fe09359887d12add144357e943006866b35807c
Verdict: pass

# Slice H6, test-adversary review, round 2

The slice is a measurement, so the question is whether the method, scripts or harnesses favour one side in a way the report (`docs/measurements/2026-12-18-latency.md`) does not state. Round 1, at `7954ec1`, found three unstated class (b) biases. This commit answers all three by stating them. It changes no harness and no script. I checked each new statement against the raw lines and against both PostgreSQL logs, then looked for anything else left unstated. I ran no measurement and made no worktree; I only read the committed files.

## Round 1's three findings

### 1. What runs before each case favours Go (stated accurately)

The new paragraph "What runs before each case: a difference that favours Go" in "Method" now says:

- that the Rust harness runs its HTTP batch cases before its HTTP live cases, and that Go has no HTTP batch cases (`run.rs`; `main.go`, `runStore`);
- that a checkpoint started by WAL size begins at 10:58:45.799 and is still running when the log ends;
- that autovacuum analyses `_7` at 10:58:48.388, during HTTP live-1;
- that the logged Go run has no checkpoint;
- that the logged Rust run's HTTP live-1 p99 was 1701 µs, with the caveat that its HTTP append-1 was also high;
- the remedy, which is TIDY item 5.

Each of these matches the files:

- **Checkpoint in the Rust log.** The whole Rust log (`2026-12-18-latency-postgres-log.txt`, now uncut) has one checkpoint line, "checkpoint starting: wal" at line 658. No line reports it complete.
- **No checkpoint in the Go log.** The Go log (`2026-12-18-latency-postgres-log-go.txt`) was made with `log_checkpoints=on` (its header) and has no checkpoint line.
- **Rust's p99 is above every measured run.** 1701 µs is above every Rust HTTP live-1 p99 in the two measured runs; the highest is 1189.1 µs.
- **Rust still faster at HTTP live.** The claim "Rust's PostgreSQL HTTP live figures are faster than Go's despite it" holds:
  - HTTP live-10 median and p90 are beyond the noise in both runs.
  - HTTP live-1 medians are lower in both runs (439.1 against 581.3 µs; 412.7 against 669.3 µs). Only the confirmation run puts live-1 beyond the noise. The report does not claim more than that.

### 2. Autovacuum timing left in the measurement (stated accurately)

"Method" now says the 1 s naptime "shortens that time; it does not take it out of the measurement". It gives the log's times: `_1` at 17.924 after 15.851, `_2` at 20.139 after 18.340, `_6` at 38.608 after 36.536. Those are 2.07, 1.80 and 2.07 s, which matches the "1.8 to 2.1 s" the report states. The rest of the paragraph also holds:

- The append-10 case lasted about 2.5 s.
- The p90 is about twice the median at batches of 10: Go 793.6 and 1726.1 µs, Rust 775.7 and 1876.5 µs, from the first run's tables.
- The report says the effect widens the ranges and favours neither side.
- "Since H3" no longer says "taken out of the measurement".
- The remedy, `ANALYZE` after the warm-up, is TIDY item 7.

### 3. "As fast as Go or faster" (corrected)

"Result" now says "Where the ranges overlap the report does not call the two equal". It names the three figures where the middle of Rust's runs is above Go's in both runs, and its values match my round-1 computation from the two `.jsonl` files:

- PostgreSQL embedded append-10 p99: 2521.1 against 2457.5 µs, and 2701.3 against 2618.1 µs.
- PostgreSQL embedded append-100 maximum: 307.7 against 267.2 ms, and 290.4 against 247.6 ms.
- Memory HTTP append-1 maximum: 419.0 against 347.8 µs, and 559.8 against 397.1 µs.

Other wording has changed to match:

- "Found while measuring" now says "the ranges overlap, though Rust's middle is above Go's in both runs" in place of "favours neither side".
- Shortfall 1's "At 100 events the medians are equal" now reads "within the noise of each other".
- Shortfall 3 now gives the confirmation run's values in round order and says Rust's middle is above Go's there too.

## New content checked

- **The Go run's slow statement.** Each logged run has one append of 100 events over 100 ms on each append-100 table (Go: 248.3 ms on `_2`, at line 160). It started 3 ms after the first vacuum ended (17.574 − 0.248 = 17.326, against 17.323) and ended 132 ms after the first analysis (17.442). Both fall inside the report's "within 6 ms" and "113 to 150 ms".
- **The Go harness's maximum.** For that case it was 251.3 ms (`-go.jsonl`), as stated.
- **No checkpoint beside the slow statements.** "No checkpoint ran beside any of the three" holds. The Rust statements end at 20.289 and 40.908, before the checkpoint at 45.799, and the Go log has none.
- **The Rust log.** It is now the server's whole log. Its time-stamped lines are those of round 1's cut version, so the times quoted in round 1 stand.
- **The two other HTTP differences now stated** (client attempt timeout and listener write timeout on Rust's side; the SSE owner filter on Go's side). These come from the fidelity review. Each costs its own side a little and is stated with its source files. TIDY item 6 records them.
- **The "Since H3" correction.** Rust is faster than Go at the median of memory HTTP `live-10` in both runs, and of `live-10-last` in the first run only. That matches the joined `bench/summarise` output from round 1 and the per-run tables.

## Other candidates

I found no further unstated bias of class (a) or (b). The candidates checked in round 1 stand as they were:

- running Go first, which the confirmation run covers;
- load on the machine;
- cluster settings, which are identical for both harnesses;
- build profile and runtime settings;
- warm-up;
- the three-round rule and the pooled six rounds;
- the timed spans;
- `add_event` against `add_event_batch`, which is not a plan difference.

None of them is an unstated bias.

The report's conclusions no longer claim more than the raw lines show. The remaining interpretive claim is that Rust's PostgreSQL HTTP live figures are faster than Go's "despite" the case order. That holds for the medians in both runs, and the report claims "beyond the noise" only where the tables show it.

## Class (c) variants that passed

These do not fail the slice and are listed for the founder:

- **Time since the cluster started.** Go runs more memory-store cases first, so its PostgreSQL cases start later after the cluster starts. At a 1 s naptime the launcher's phase is effectively random for each case. This would be refused by having both harnesses record each case's start time.
- **Replans after autovacuum's analyses during live cases.** About one analysis a second on each live table invalidates cached plans, in both harnesses alike. This would be refused by TIDY item 7's `ANALYZE` after the warm-up, together with a naptime long enough that no analysis falls inside a case.
- **Autovacuum workers start during memory-store cases.** Both clusters have the same 1 s naptime, so this affects both harnesses alike. This would be refused by starting the cluster only for the PostgreSQL cases.

No worktree was created.
