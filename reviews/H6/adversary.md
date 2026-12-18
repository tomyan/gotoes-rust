Commit: 7954ec1a1a93b851620244ca4651072a8cf5d186
Verdict: fail

# Slice H6, test-adversary review, round 1

The slice adds no library code, so the question here is whether the method, the scripts or the harnesses favour one side in a way `docs/measurements/2026-12-18-latency.md` does not state. I worked from the scripts, the two harnesses (`bench/go`, `crates/gotoes-bench`), the raw lines and the PostgreSQL log in `docs/measurements/`. I ran no timing measurement and made no worktree. I ran only `bench/summarise` and the slice's noise script on the committed raw lines, and short Python reads of those lines, all in the scratch directory.

Checks that hold:

- `bench/summarise` on the two files joined (six rounds a harness) gives no "Rust slower beyond the noise" figure, as the report says.
- `2026-12-18-latency-noise.py` gives exactly the report's noise figures for each file.
- The round values in Shortfalls 1 and 2 match the raw lines.
- The timings the report gives for the two slow statements in the PostgreSQL log match the log: they start 6 ms and 2.5 ms after the first vacuum, and end 150 ms and 113 ms after the first analysis.
- Nothing the harnesses build changed between `8732b4b` and `6807575`: only `gotoes-dev-server`, `deploy/` and documents changed.

Three candidates are real, unstated and class (b). That fails round 1.

## Unstated biases, class (b)

### 1. The Rust run's PostgreSQL HTTP live cases come straight after cases Go does not run: an autovacuum analysis of a 210 000-row table and a WAL checkpoint run beside them. This favours Go.

The report says "the same cases in the same order in both harnesses" (Method). That holds for the cases the two share. The cases just before them differ.

- In the Rust harness, PostgreSQL HTTP live-1 follows PostgreSQL HTTP append-10 and append-100 (`crates/gotoes-bench/src/run.rs`, `run_store`, every case for each transport).
- In the Go harness, it follows HTTP append-1, because Go skips HTTP batches (`bench/go/main.go`, `runStore`: `transport == "http" && c.size > 1`).

So Rust's HTTP live-1 starts just after a case that appended 210 000 events to its own table. Go's starts after a case that appended 2100.

The log of a Rust run (`2026-12-18-latency-postgres-log.txt`) shows the effect:

- **Autovacuum's analysis of the previous table runs into Rust's live case.** Table `_7` (HTTP append-100) ends at 10:58:47.718 (the connection reset). Autovacuum analyses `_7` again at 10:58:48.388, about 0.67 s into `_8` (HTTP live-1). A live case's 100 warm-up events at 2 to 3 ms apiece take about 0.3 s, so this analysis of a 210 000-row table probably falls among the counted samples. Go's run has no such table before its HTTP live-1.
- **A checkpoint is running.** "checkpoint starting: wal" at 10:58:45.799, about 73% of the way through `_7`. No "checkpoint complete" line follows before the log ends, so the checkpoint was still running through `_8` and `_9` (HTTP live-1 and live-10).
- **Go's run probably has no checkpoint at all.** The WAL count fits a WAL-triggered checkpoint at about 539 MB: PostgreSQL 16 triggers at max_wal_size / (1 + checkpoint_completion_target), that is 1 GB / 1.9. T19 measured about 270 MB of WAL for 210 000 events, about 1.3 KB an event.
  - Rust's run reaches about 412 000 events at the checkpoint. That is all of `_0` to `_6` plus 73% of `_7`, about 535 MB.
  - Go's whole PostgreSQL run is about 245 000 events (no HTTP batches), about 320 MB. That is below the trigger, and a run of about 70 s never reaches the 5-minute timed checkpoint.
  - The faster autovacuum this slice turns on adds WAL of its own, which brings the checkpoint earlier.
- **The logged run's HTTP live-1 is the worst Rust HTTP live-1 in any file.** p99 1701 µs and maximum 6577 µs (`2026-12-18-latency-postgres-log.jsonl`), against p99 639 to 1189 µs and maxima 1032 to 3307 µs in the six Rust runs of the two main files. This is weak evidence: the same logged run's HTTP append-1, before the checkpoint, is also high.
- **It may hide a Rust advantage.** In the first run, Rust's HTTP live-1 median is 401.5, 595.0 and 439.1 µs against Go's 567.0 to 588.7 µs. A single Rust round decides that the figure is not "faster beyond the noise".

The report says only "the run's one checkpoint came later", which is about the slow statements. It does not say that the checkpoint falls in Rust's HTTP batch and live cases, or that Go's run has none.

- **Class:** (b). It works against Rust, so it does not hide a shortfall. It can change the "faster beyond the noise" columns of PostgreSQL HTTP live at the margins.
- **To remove it:**
  - State it in the report, under "What differs between the two", with the log lines above.
  - Better, take it out of the method, which is a harness change for the lead. Either run the Rust HTTP batch cases after the HTTP live cases, or begin each PostgreSQL case only when the cluster is quiet. For example, issue `CHECKPOINT` and wait for autovacuum to finish with the previous table before the next case starts, in both harnesses.
  - At least, confirm with `log_checkpoints` on one Go run that Go's run has no checkpoint.

### 2. "The autovacuum cycle, now taken out of the measurement" does not hold for appends of 10, or for the upper percentiles of appends of 100

The report says this under "Since H3", and Method says naptime 1 s makes autovacuum analyse each new table "within about a second". In the log, each table's first analysis ends about 1.8 to 2.1 s after the previous case ended:

| Table | Previous case ended | First analysis | Time into the case | Case ended |
|---|---|---|---|---|
| `_1` | 15.851 | 17.924 | 2.07 s | 18.340 |
| `_2` | 18.340 | 20.139 | 1.80 s | 25.868 |
| `_6` | 36.536 | 38.608 | 2.07 s | |

The delay is the backends' statistics flush plus the launcher's cycle across two databases. As a result:

- About 80% of an embedded append-10 case runs before its table's first analysis.
- About a quarter of an append-100 case does too.
- Before the first analysis, the batch statement runs on the generic plan T19 found (`2026-12-10-batch-append.md`, section 3).

The raw lines carry T19's signature, a p90 about twice the median, in both harnesses: PostgreSQL embedded append-10 has median 793.6 µs and p90 1726.1 µs for Go, 775.7 and 1876.5 µs for Rust (first run). The p90 of append-100 is about 1.45 times its median. When the first analysis falls depends on where the launcher stands when each case starts. That is effectively random from run to run, so it does not systematically favour either side. But the PostgreSQL append-10 p90 and p99, and the append-100 p90, still measure where autovacuum stands, and its random phase widens the ranges that the rule judges.

- **Class:** (b). An interpretation the raw lines and the log do not support, and an unstated part of the method that affects reported figures at the margins.
- **To remove it:**
  - State in the report that the first ~2 s of each PostgreSQL append case still run before the first analysis, and that the append-10 p90/p99 and append-100 p90 depend on it.
  - Or adopt T19's alternative in both harnesses (`ANALYZE` the case's table after the warm-up calls), which needs the lead's approval.

### 3. "Everywhere else the Rust port is as fast as Go or faster" and "it favours neither side" read overlapping ranges as equality, and that leans towards Rust

These figures have Rust's median of runs above Go's in both runs (computed from the two jsonl files):

| Figure | First run, Go / Rust | Confirmation run, Go / Rust | Note |
|---|---|---|---|
| PostgreSQL embedded append-100, maximum | 267.2 / 307.7 ms | 247.6 / 290.4 ms | |
| PostgreSQL embedded append-10, p99 | 2457.5 / 2521.1 µs | 2618.1 / 2701.3 µs | |
| Memory HTTP append-1, maximum | 347.8 / 419.0 µs | 397.1 / 559.8 µs | Listed only for the first run |

For the append-100 maximum, "Found while measuring" says "The Go and Rust ranges overlap, so it favours neither side". Yet 4 of Rust's 6 embedded maxima (287.4 to 349.3 ms) are above 5 of Go's 6 (230.5 to 283.3 ms). The rule can say only that three rounds cannot tell the two apart. It cannot say they are as fast. These are mostly single samples, which is why this is (b) and not (a).

- **Class:** (b). Interpretation at the margins.
- **To remove it:** in the Result, write "elsewhere no figure is slower beyond the noise" in place of "as fast as Go or faster", and name the three figures above. In "Found while measuring", say "the ranges overlap; Rust's is higher in both runs (median of runs 15 to 17% above Go's)" in place of "favours neither side".

## Candidates that are not unstated biases

| Candidate | Finding | Class |
|---|---|---|
| Go first in every round | The confirmation run with Rust first addresses it, and the report says so. In the first run, Go's round 1 was the slowest of its three in 24 of 96 cases (median, p90, p99 of each row), fewer than a third. So the 3.95 load average at the start, left over from the gate, did not handicap Go's first round. In the confirmation run, round 3 is the slowest for both harnesses (Go 61, Rust 44 of 96): drift over time, not order. | Stated |
| Load on the machine | Stated, with readings at the start and end. | Stated |
| Cluster settings between the two harnesses' runs | Identical: both start through the same `bench/start-postgres`. The logged run's extra logging is a separate file, and its `.txt` states how it was made. | No bias |
| Build profile and runtime | Rust release profile, Tokio 4 workers; Go `GOMAXPROCS` 4, `GOGC` default. Stated, and the same on both sides. | No bias |
| Warm-up | 100 calls a case in both harnesses (`plan.warmup` / `p.warmup`), unchanged since H3, and stated there. | No bias |
| Time since the cluster started | Go runs more memory-store cases first (`http-longpoll`, `embedded-raw`), so its PostgreSQL cases start later after the cluster starts. At naptime 1 s the launcher's phase is effectively random per case either way. | (c) |
| Autovacuum's analyses during live cases | The log shows an analysis about every 1.1 s on each live table. Each invalidates cached plans, so one append or query a second pays a replan. Both harnesses get the same; at most it touches maxima. | (c) |
| Memory-store cases with autovacuum waking every second | The idle cluster's autovacuum workers start about once a second during both harnesses' memory cases. Same on both sides. | (c) |
| Statistics: three rounds and the non-overlap rule | With three rounds against three, the ranges fail to overlap by chance with probability 1 in 20 per figure in each direction. Over about 100 compared figures a run, that is about 5 spurious figures each way. The report treats a shortfall seen in one run only as unconfirmed, and claims a "faster" figure only when both runs show it, which is symmetric. The six-round pooled rule is stricter (2 in 924) and is used only to say there is no shortfall. The report states it, with the batch-of-10 caveat that Rust is above Go in every round. | Stated, no bias |
| Rust HTTP single append through `add_event_batch` against Go's `AddEvent` | Not a plan difference: the Rust store's `add_event` is also a batch of one (`crates/gotoes-postgres/src/store/append.rs`, `add_event`). H3's method states the route's batch of one. | No bias |
| Timed spans | Unchanged since H3, and stated in its "What differs". | Stated |
| Main moving to `6807575` after the runs | `git diff --stat 8732b4b 6807575` touches only `gotoes-dev-server`, `deploy/` and documents, none of which the harnesses build. | True as stated |

## Class (c) variants that passed

These do not fail the slice and are listed for the founder:

- **Time since the cluster started.** Go's PostgreSQL cases start later. This would be refused by both harnesses recording each case's start time, which T19 already noted they lack.
- **Plan invalidation by autovacuum's analyses during live cases.** This affects both harnesses alike. It would be refused by option 2's `ANALYZE` after the warm-up, together with a naptime long enough that no analysis falls inside a case.
- **Autovacuum workers starting during memory-store cases.** This affects both harnesses alike. It would be refused by starting the cluster only for the PostgreSQL cases.

No worktree was created.
