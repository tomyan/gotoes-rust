# PostgreSQL batch appends against Go, 2026-12-10

Slice T19: `TIDY.md`, "2026-12-10, slice H3", item 3. H3's report (`2026-12-10-latency.md`, "Shortfalls" 1) found the Rust port's embedded PostgreSQL appends of 100-event batches slower than Go's beyond the noise: median 17.8 ms against 13.9 ms. This report measures it again and finds where the time goes.

**Result.** The gap is not in the Rust client. The time of a 100-event append is set by the plan PostgreSQL uses for the append statement, and that plan changes when autovacuum first analyses the case's new table. Before that analysis, the prepared statement's generic plan reads the whole table by a sequential scan on every append; after it, the plan uses the key index. When the analysis comes depends on autovacuum's 60 s cycle, not on the harness. With autovacuum's naptime at 1 s, so that each new table is analysed within about a second, the two are the same: median 3.62 ms for Rust against 3.72 ms for Go, and Rust's p99 faster beyond the noise. The Rust harness's process used about half the processor time of Go's for the same appends. No library change is recommended for the port's client. The plan itself is a defect of the store's design, Go's and the port's alike (below, and `TIDY.md`, "2026-12-10, slice T19").

- Rust: this repository at main `2cc97bc` with slice T19's test commit (no library change since H3); the harness `crates/gotoes-bench` unchanged.
- Go: `gotoesdev/gotoes` at `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9`; the harness `bench/go` unchanged.
- The machine is H3's: 4 vCPUs in a Firecracker virtual machine, PostgreSQL 16, `bench/start-postgres`'s cluster (Unix socket, `fsync=off`). Rust 1.97.0, Go 1.24.7. Nothing else ran during the rounds. `perf` 6.8.12 (Ubuntu's `linux-tools-6.8.0-155-generic`, installed for this) sampled on the processor clock.

## Raw lines

- `2026-12-10-batch-append-default.jsonl`: `ROUNDS=3 bench/run`, unchanged: Go and Rust alternately, three rounds each, every case, each run on a new cluster with PostgreSQL's default settings apart from H3's.
- `2026-12-10-batch-append-naptime-1s.jsonl`: the same, with the one difference that the cluster starts with `-c autovacuum_naptime=1s` (a copy of `bench/run` and `bench/start-postgres` outside the repository, changed only there).

The focused runs below were made with a scratch copy of both harnesses that runs only the embedded PostgreSQL append-100 case (100 warm-up calls, 2000 counted, as in the full run), or the append-1 and append-10 cases, and were not kept; their figures are given here.

## 1. The gap holds in the full run

`2026-12-10-batch-append-default.jsonl`, embedded PostgreSQL, append-100, in ms (median of three runs, lowest to highest in brackets):

| | Go | Rust |
|---|---|---|
| median | 13.95 (13.29 to 14.07) | 17.59 (17.31 to 17.96) |
| p90 | 29.21 (27.68 to 29.22) | 32.06 (31.74 to 32.08) |
| p99 | 34.35 (32.44 to 35.36) | 37.49 (36.77 to 39.69) |

Rust is slower beyond the noise at the median, p90 and p99, as in H3. Note the p90 at twice the median in both: the samples of one run are not one population.

## 2. Alone, both are the same, and the cluster's history decides the figure

The append-100 case alone, each harness on a new cluster, twice each, alternately: medians Go 24.8 and 27.2 ms, Rust 24.7 and 28.6 ms. Both slower than in the full run, and equal. The processor time of the harness's process (`time`): Go 4.47 s user and 1.85 s system, and 4.58 s and 1.96 s; Rust 2.32 s and 0.66 s, and 2.43 s and 0.66 s. Rust's client spends about half of Go's processor time on the same 2100 appends.

The case run several times in turn on one cluster:

| Order on one cluster | Medians, ms |
|---|---|
| Go, Rust, Go, Rust | 24.65, 4.69, 24.08, 4.31 |
| Rust, Go, Rust, Go | 23.14, 5.16, 24.05, 4.29 |
| Go, Rust, Go, Rust | 21.67, 5.03, 23.99, 4.79 |

The runs alternate between about 24 ms and about 5 ms whichever harness makes them. So the figure is set by the state of the cluster when the case runs, and the full run's gap can come from where its append-100 case falls in that state. The WAL does not explain it: each run wrote about 270 MB and created about 16 new segments, slow and fast alike, and the one checkpoint fell in the third run.

Preceding the case with the other harness's append-1 and append-10 cases on the same cluster, as the full run does with its own: Go then Go 20.1 ms, Rust then Rust 25.9 ms, Go then Rust 23.2 ms, Rust then Go 22.5 ms. The figure follows neither harness.

## 3. Where the time goes: a sequential scan in the server

`perf record -a` over a slow run (Go, 23.4 ms) and the fast run after it on the same cluster (Rust, 5.7 ms): the `postgres` processes took 24.9% of the four processors over the slow run's 46.8 s (about 47 processor-seconds) and 25.9% over the fast run's 18.4 s (about 19). The harness took 2.7% (Go) and 3.7% (Rust). The slow run's server time is mostly `hash_bytes`, `HeapTupleSatisfiesVisibility`, `hashtext`, `ExecHashGetHashValue` and `ExecScanHashBucket`: a hash join over a sequential scan.

With autovacuum off and `auto_explain` logging every statement over 20 ms, both harnesses were slow and equal (Rust 22.54 ms, then Go 22.50 ms on the same cluster, no alternation), and 2076 append statements were logged; the log was not kept. A logged plan from the Rust run (the thousandth statement logged, so late in that run, since only statements over 20 ms were logged):

```text
CTE existing
  ->  Hash Join  (cost=4.25..68.48 rows=1 width=76)
        Hash Cond: ((e.owner = i.owner) AND (e.namespace = i.namespace) AND (e.aggregate_type = i.aggregate_type) AND (e.aggregate_id = i.aggregate_id) AND (e.id = i.id))
        ->  Seq Scan on bench_rust_11491_0 e  (cost=0.00..47.12 rows=912 width=232)
        ->  Hash  (cost=2.00..2.00 rows=100 width=164)
              ->  CTE Scan on input i  (cost=0.00..2.00 rows=100 width=164)
```

The `existing` part of the append statement (`append_statement_sql.rs`, Go's `append_statement_sql.go`), which looks for each event's key among the stored rows, is planned as a hash join over a sequential scan of the table estimated at 912 rows. Both stores prepare the append statement (`statement_cache.rs`, Go's `append_statement_cache.go`), and PostgreSQL keeps a prepared statement's generic plan once it has chosen one, after the fifth run, while the new table still held a few hundred rows. The plan is made again only when something invalidates it, such as `ANALYZE` of the table. Until then every append reads the whole table, so the append's time grows with the table: this is the p90 at twice the median.

A second run with autovacuum off and every statement's plan logged (`auto_explain.log_min_duration = 0`), Rust harness alone, one batch size to a cluster:

- **Batches of 100** (median 22.8 ms): all 2100 append statements, warm-up included, had the hash join over the sequential scan.
- **Batches of 10** (median 5.4 ms, p90 23.6 ms): two plans, interleaved about evenly after the first 300 statements, as the store's pooled connections each keep a generic plan of their own. One is the sequential scan. The other is a nested loop over the index on `(owner, namespace)` alone, filtering the other key columns; every event of the harness has one owner and one namespace, so it too reads every row. Late in the run (statements 2001 to 2100) the sequential scan took a median of 4.4 ms and the index scan 26.7 ms; in the first 100 statements, 0.46 and 1.6 ms. Neither uses the unique index on the whole key (`schema.rs`'s `UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)`).
- **Batches of 1** were not logged with their plans; their figures barely change when the table is analysed (section 4), so this plan is not what sets them.

The plans after the table has been analysed were not logged.

With autovacuum at its default, the analysis comes at the first visit of an autovacuum worker to the database after the table has more changed rows than `autovacuum_analyze_threshold` (50) and `autovacuum_analyze_scale_factor` of its size allow, and a worker visits each database about once every 60 s (`autovacuum_naptime`). A case lasts 10 to 50 s, so the analysis falls early in one case and late or not at all in another. In the full run each harness's append-100 case starts at a time after the cluster's start that its earlier cases fix, and the Go harness runs more memory-store cases first than the Rust harness, so the two stand at different places in that cycle from round to round. That would make the difference systematic. It was not checked directly: the harnesses do not record when a case starts.

## 4. With the table analysed promptly, no shortfall

`2026-12-10-batch-append-naptime-1s.jsonl`, embedded PostgreSQL, in ms:

| Case | Go median | Rust median | Go p99 | Rust p99 | Rust slower beyond the noise | Rust faster beyond the noise |
|---|---|---|---|---|---|---|
| append-1 | 0.633 (0.613 to 0.682) | 0.506 (0.493 to 0.519) | 1.19 | 1.17 | - | median, p90 |
| append-10 | 0.885 (0.877 to 0.923) | 0.882 (0.774 to 0.930) | 2.94 | 3.48 | max | - |
| append-100 | 3.72 (3.59 to 3.74) | 3.62 (3.57 to 3.65) | 8.97 | 7.78 | - | p99 |

Against the default run (section 1 and `2026-12-10-batch-append-default.jsonl`), the medians of appends of 100 fall from 13.95 to 3.72 ms (Go) and from 17.59 to 3.62 ms (Rust), and of 10 from 2.60 to 0.885 ms (Go) and 2.52 to 0.882 ms (Rust); appends of 1 barely change (0.656 to 0.633 ms and 0.515 to 0.506 ms). Append-10's maximum, a single sample, is the only append figure where Rust is slower beyond the noise.

## 5. Something else both runs show: HTTP live delivery to ten streams

Both of today's full runs have Rust slower beyond the noise for `http` `live-10` and `live-10-last`, on both stores, at the median and p90. On PostgreSQL: medians 842 against 1015 µs (default) and 792 against 921 µs (naptime 1 s); on memory: -8.9 against 4.8 µs and -7.9 against 3.6 µs. H3's final rounds did not show it (PostgreSQL 792 against 794 µs; memory 13.7 against 2.7 µs, Rust faster). Not investigated here: it is outside this slice, and is entered in `TIDY.md` for the lead.

## Recommendation

1. **The port's client: no change.** The shortfall H3 found is not in `gotoes-postgres`'s client; with the plan out of the way the Rust append of 100 events is as fast as Go's, and uses less processor time.
2. **The measurement method.** Start the measuring cluster with `-c autovacuum_naptime=1s` (`bench/start-postgres`), or have both harnesses `ANALYZE` a case's table after its warm-up calls, so that a figure measures the store and not when autovacuum comes. Not done here: the brief allowed changes to `gotoes-bench` only where the measurement needs them, and this is a change of method for the lead.
3. **The store's design, Go's and the port's (founder; for `GO-FINDINGS.md`).** On a table that has not been analysed since it was small, each batch append reads the whole table while the generic plan lasts: with autovacuum at its defaults, up to a minute or more after a new table starts taking batches; with autovacuum off, or a table too busy to be analysed, for as long as the connection keeps the statement. Possible remedies, none measured here: running `ANALYZE` on the table when the schema is applied and again once it holds some rows; making the `existing` lookup one that only an index can serve (a `LATERAL` lookup per input row, or an `EXISTS` with the key columns); or planning the batch statement as a custom plan (`plan_cache_mode = force_custom_plan` on the append's connection, which costs the planning Go measured at about 0.7 ms against 0.05 ms). Whichever is chosen, the lookup should be one the unique index on the whole key serves: for batches of 10 the planner also chose the index on `(owner, namespace)` alone, which reads every row of a table with one owner and namespace. It is Go's behaviour, so the port keeps it until Go decides.
