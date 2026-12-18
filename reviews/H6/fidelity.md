Commit: f6d2187474a3924bea1bdac66b1bb7d5078195f7
Verdict: pass

# Slice H6 fidelity review, round 3 (confirm)

## History

- **Round 1, at 7954ec1:** failed on three differences in measurement that the report did not state:
  1. the case order through HTTP;
  2. the timers that Rust's HTTP append runs under;
  3. the owner term in Go's SSE store filter.
- **Round 2, at 5fe0935:** passed once the report stated all three.

This round checks `git diff 5fe0935 f6d2187 -- . ':!reviews'`. The diff changes only these files:

- `TIDY.md`
- `docs/measurements/2026-12-18-latency.md`
- the headers of `2026-12-18-latency-postgres-log.txt` and `2026-12-18-latency-postgres-log-go.txt`

No harness code, `bench/` script or crate changed, so how each case is measured is as round 1 found it. I ran no measurement, build or test.

## The three differences, at f6d2187

| # | Difference | Where stated | Changed in this diff? | Still accurate? |
|---|---|---|---|---|
| 1 | Through HTTP, Rust runs its batch cases before its live cases and Go has none (`crates/gotoes-bench/src/run.rs:34-40, 86-92`; `bench/go/main.go:55-65, 80-85`). This favours Go. | report, "Method", "What runs before each case"; `TIDY.md` item 5 | no | yes |
| 2 | Rust's HTTP append runs under the client's per-attempt timeout and the listener's write timeout; Go's runs under neither. This costs Rust. | "Two more differences through HTTP"; `TIDY.md` item 6 | no | yes |
| 3 | Go's SSE store query adds owner `default`. This costs Go. | the same paragraph; `TIDY.md` item 6 | no | yes |

I checked the log facts that finding 1's paragraph relies on against the files at this commit. Only their line numbers moved, because the headers grew by three lines.

- **Checkpoint:** `checkpoint starting: wal` at 10:58:45.799 is now line 661 of the Rust log. There is still no `checkpoint complete` line. The new header says the log was copied before the stop, which agrees with "has not ended when the log ends".
- **Autovacuum during HTTP live-1:** `_7`'s connection reset at 10:58:47.718 is line 680, and its analysis at 10:58:48.388 is line 681.
- **Go log:** it still has no checkpoint line.

`TIDY.md` item 3(f) now gives a side for each of the three differences. It says the case order and Rust's timers work against Rust, and Go's owner filter against Go. All three agree with round 1.

## Other changes in the diff

None of these changes how a case is measured:

- the wording of the slow-append claim in "Found while measuring" and in `TIDY.md` item 2;
- which tables' first-analysis times the log shows ("One change" paragraph, `TIDY.md` item 7);
- the "Result" sentence on figures where Rust's middle is above Go's;
- the logs' recipe, which now copies `server.log` before `bench/stop-postgres`.

## Anything left unstated

Nothing. Every difference between the harnesses found in round 1 (warm-up, count, timed span, clock start and stop, order, store and table per case, deadlines, pause, store and server settings, cluster) is stated in this report or in H3's. The confirmation run's description and the statement of which code paths changed since H3 are unchanged and correct.

Verdict: pass.
