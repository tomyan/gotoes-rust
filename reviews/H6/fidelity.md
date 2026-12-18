Commit: 5fe09359887d12add144357e943006866b35807c
Verdict: pass

# Slice H6 fidelity review, round 2 (confirm)

Round 1 (at 7954ec1) failed on three differences in measurement that the report did not state. This round checks the answers at 5fe0935: `git diff 7954ec1 5fe0935 -- . ':!reviews'`. That diff changes only `TIDY.md`, `docs/measurements/2026-12-18-latency.md`, the Rust log `2026-12-18-latency-postgres-log.txt` (now the whole server log) and the new Go log `2026-12-18-latency-postgres-log-go.{txt,jsonl}`. No harness code, `bench/` script or crate changed, so round 1's comparison of the two harnesses still holds. I ran no measurement, build or test.

## Round 1 findings

| # | Finding | Now stated in | Accurate? |
|---|---|---|---|
| 1 | The case order and what runs before each HTTP live case | "Method", "What runs before each case: a difference that favours Go"; `TIDY.md` H6 item 5 | yes, see below |
| 2 | The Rust HTTP append's client attempt timeout and listener write timeout; Go has neither | "Method", "Two more differences through HTTP"; `TIDY.md` item 6 | yes |
| 3 | Go's SSE store filter adds the owner `default` | the same paragraph; `TIDY.md` item 6 | yes |

**Finding 1.** The report now says:
- Rust runs append-1, append-10, append-100, live-1 and live-10 through HTTP (`crates/gotoes-bench/src/run.rs`). Go runs append-1, live-1, live-10, then its long-poll and `embedded-raw` cases (`bench/go/main.go`, `runStore`). This matches `run.rs:34-40, 86-92` and `main.go:55-65, 80-85`.

I checked each fact the report gives against the logs at this commit:
- The Rust log has `checkpoint starting: wal` at 10:58:45.799 (`2026-12-18-latency-postgres-log.txt:658`). The log has no matching `checkpoint complete` line, which agrees with "has not ended when the log ends".
- The analysis of `_7` at 10:58:48.388 (line 678) falls after `_7`'s connection closed, so inside HTTP live-1.
- The Go log has no checkpoint line. Its only line with "checkpoint" is the `alter system` command in its header. The Go run was made the same way as the Rust one (header lines 1-13).
- The logged Rust run's PostgreSQL HTTP live-1 p99 was 1701187 ns (`2026-12-18-latency-postgres-log.jsonl`). The highest Rust HTTP live-1 p99 in the measured runs is 1189.1 µs (first run). The report also notes that this run's HTTP append-1 was high (p99 1689028 ns), which is true.
- The report says the difference favours Go: it works against Rust only. That direction is right. The remedy is entered as `TIDY.md` item 5.

**Finding 2.** The report says:
- The Rust side has the client's per-attempt timeout (`gotoes-client`, `exchange.rs`, 30 s by default) and the listener's write timeout (`gotoes-server`, `write_timeout.rs`, through `Server::write_timeout_listener`). This matches `exchange.rs:97-106`, `settings.rs:63` and `write_timeout.rs:148`.
- Go's `eventclient` sets no timeout, and the harness's `/events` server has no write timeout (`bench/go/targets.go`). Go's 15 s write timeout covers only the SSE handler. This matches `internal/eventclient/client.go:28-35`, `targets.go:177` and `sse/config.go:62`.
- The report says this costs Rust and was not measured. Both are right.

**Finding 3.** The report says:
- Go's handler queries with owner `default` plus namespace `quotes` (`targets.go:153-155`), and the Rust route queries with the namespace only (`live.rs:119`). This matches.
- Every appended event has that owner. This agrees with Go's default owner `"default"` (`postgresstore/config.go:134-135`). It also follows from Go's SSE cases delivering every event: the harness fails a case on any missed delivery, and none failed.
- The report says this costs Go a little for each event matched, which is the right direction.

## Other changes in the diff

None of these changes how a case is measured.
- **"One change" paragraph:** the naptime now "shortens" the time before a table's first analysis, but does not remove it. I checked the first-analysis times it cites (`_1` 17.924 after 15.851, `_2` 20.139 after 18.340, `_6` 38.608 after 36.536) against lines 100, 127, 131, 157, 389 and 440 of the Rust log. The proposed `ANALYZE` is entered as `TIDY.md` item 7.
- **"Result", "Shortfalls" item 3 and "Since H3":** reworded. Item 3 now lists Go's maxima in round order: 347.8, 370.7, 344.6 µs.
- **"Found while measuring":** now includes the Go run's slow statement, 248.255 ms on `_2` (Go log line 160), and its harness maximum, 251.3 ms (the `-go.jsonl` line for postgres embedded append-100, `max_ns` 251286907).

## Anything left unstated

In round 1 I compared every item of the brief: warm-up, count, timed span, clock start and stop, order, store and table per case, deadlines, pause, store and server settings, and cluster. These three were the only differences the reports did not state. Every difference is now stated: the three above, and those H3 already stated. The confirmation run and the code-path statement were already right in round 1 and have not changed.

Verdict: pass.
