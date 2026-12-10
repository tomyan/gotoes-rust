Commit: e8428c4e8a216883a4d6b5726ca58b00a736935f
Verdict: fail

Cold review of slice H3 (latency harnesses and report), base 6f5d8b6, Go
reference gotoesdev/gotoes d9c89c7.

What I checked and found true:

- `scripts/check full` at this commit: exit 0 ("full gate passed").
  `cd bench/go && go test ./...` passes. A small run of the Go harness
  (`-appends 20 -deliveries 20 -warmup 2`, memory store) writes the 13
  lines the code says it writes.
- No library code changes: the diff touches only `crates/gotoes-bench`,
  `bench/`, `docs/measurements/`, `TIDY.md` and `Cargo.lock`. No public item
  is added (`public-surface.txt` is empty).
- `bench/summarise docs/measurements/2026-12-10-latency.jsonl` reproduces
  the report's tables and "Failed cases" byte for byte. The 149 lines are
  what three rounds should give (24 Rust lines and 26 Go lines a round, less
  one in round 2 where the failed `live-10` case wrote one error line in
  place of `live-10` and `live-10-last`).
- `stats.rs` and `stats.go` compute the same nearest-rank figure: rank
  `ceil(p*n/100)`, counted from 1.
- The quotes, the order of the cases, the warm-up and count, the 2 ms pause,
  the 5 s delivery deadline and the 10 s open deadline are the same in both
  harnesses. The Go facts the report states are true at d9c89c7:
  `eventclient.AddEventBatch` returns `ErrNotSupported`
  (`internal/eventclient/client.go:119-120`); the long-poll stream starts
  after `SinceSequence` and does not read `FromNow` (`client.go:139-150`); a
  poll with no event comes back as an event with sequence 0
  (`client.go:385-389`); the `sse` handler makes its query before it writes
  its headers (`sse/handler.go:62` and `:84`); it requires a heartbeat and
  has no default for it (`sse/config.go:83`). The Rust client's
  `query_events` completes once the start frame is read
  (`crates/gotoes-client/src/store.rs:78-82`). The figures under
  "Shortfalls" 1 to 3 agree with the tables and with the two check files.
- Versions in "Machine" agree with this machine (rustc 1.97.0, go 1.24.7,
  Tokio 1.54.1 in `Cargo.lock`, PostgreSQL 16.15, 4 CPUs, 16 GB).

## Findings

1. **The report contradicts its own definition of a shortfall.** The
   definition (`docs/measurements/2026-12-10-latency.md:48`, and
   `bench/summarise`): a figure is slower beyond the noise "only when the
   Rust harness's best run is slower than Go's worst". For PostgreSQL, HTTP,
   `live-10` p99 the raw lines give Rust 1902488, 3217633, 2185904 ns and Go
   1858236, 1341985, 1596350 ns: Rust's best is above Go's worst, and the
   table marks "p99" for `live-10` and `live-10-last`. The text then says it
   is "not beyond the noise as defined here" (line 102) because "the pooled
   ranges touch", pooling in the three extra runs of
   `2026-12-10-latency-postgres-live-check.jsonl`, a rule the method does not
   state; and line 105 says "Nowhere else is the Rust port slower beyond the
   noise". `TIDY.md` "2026-12-10, slice H3" item 4 repeats "not beyond the
   noise as the report defines it". By the report's stated definition and
   its own table, this case is a shortfall. Either the definition (with the
   pooling) or the classification has to change so that the table, the text
   and `TIDY.md` say the same thing.

2. **p99 is not the 20th largest of 2000 samples.** Rank
   `ceil(0.99 * 2000) = 1980` of 2000 ascending is the 21st largest (1000
   samples: rank 990, the 11th largest; 10000: rank 9900, the 101st). The
   Go test confirms the rule: 100 samples give p99 = 99, the 2nd largest
   (`bench/go/harness_test.go:12-21`). Wrong in the report
   (`2026-12-10-latency.md:25`, "the 20th largest ... the 10th ... the
   100th"), in `crates/gotoes-bench/src/options.rs:17-18` ("whose p99 is the
   20th largest sample") and in `TIDY.md` item 4 ("so that p99 is the 100th
   largest").

3. **The noise statements are not true of the raw data.**
   `2026-12-10-latency.md:48`: "about 5 to 30% on the memory store's appends
   and live cases". From `2026-12-10-latency.jsonl`, (max - min) / median of
   the run medians: Go embedded `live-1` 54%, Go embedded `append-1` 47%,
   Rust http `live-10-last` 72%, Rust embedded `live-10` and
   `live-10-last` 36%, Rust embedded `append-1` 35%. Line 25: the p99 spread
   on the memory store's appends and live cases "is mostly within a factor
   of 1.5": of the 22 memory rows (excluding long poll), 10 are within 1.5;
   others are 2.0 (Rust `append-1`), 2.36 (Go `append-10`), 4.33 (Rust
   `live-1`), 4.13 (Rust `live-10`), 4.76 (Rust `live-10-last`), 4.34 (Rust
   http `live-1`). Since the shortfall rule depends on these spreads, the
   stated noise must match the data.

4. **"Each figure is the median of the three runs" is not true of every
   row.** `2026-12-10-latency.md:25`. The memory `http-longpoll` `live-1`,
   `live-10` and `live-10-last` rows have two runs (rounds 1 and 2 failed),
   and `statistics.median` of two values in `bench/summarise:29` is their
   mean, which is not a run's figure. The table does not show this: its
   Count column is the sample count, not the number of runs.

5. **The Rust HTTP transport is not served "as `gotoes-dev-server` serves
   them".** `gotoes-dev-server` wraps its listener in
   `server.write_timeout_listener(...)`
   (`crates/gotoes-dev-server/src/main.rs:55,64-69`); the harness passes the
   bare `TcpListener` to `axum::serve` (`crates/gotoes-bench/src/targets.rs:70`).
   The statement is false in the report (`2026-12-10-latency.md:29`) and in
   the doc comment at `targets.rs:60-61` ("as the development server serves
   one"). It also affects the comparison: Go's `sse` handler applies its
   write deadline to every frame (`sse/handler.go:85,99,122`, default 15 s
   from `sse/config.go:69-70`), so the Go stream pays for a write timeout
   that the Rust stream does not. The "What differs" paragraph does not list
   this.

6. **Shortfall 1's explanation says the code does something it does not.**
   `2026-12-10-latency.md:101`: "With `TOKIO_WORKER_THREADS=1` (every task on
   one thread)". `main` is `#[tokio::main]` (multi-thread runtime,
   `crates/gotoes-bench/src/main.rs:34`). The run, including every append of
   a live case (`live.rs:188`), runs in the runtime's `block_on` on the main
   thread, not on a worker; the readers are spawned tasks on the workers
   (`live.rs:79-81`). With one worker there are still two threads and every
   delivery is still a wake across threads. So "every task on one thread" is
   false, and the conclusion drawn from it ("about half of the gap is the
   cross-thread wake of a parked worker, which Go's scheduler avoids") rests
   on a misread of the setup. The harness also always appends from outside
   the worker pool, which Go's harness does not do (its main goroutine runs
   on the same scheduler as the readers). That is a difference in method
   that bears on the one shortfall found at the median, and it is not listed
   under "What differs between the two". `TIDY.md` item 3 repeats the
   attribution.

7. **Waits without a deadline in the harnesses.** CLAUDE.md: "Every wait has
   a deadline, and the code says where the number came from."
   - Rust: the appends being measured (`append.rs:54`, `append.rs:60`) and
     the append of each live event (`live.rs:188`; the 5 s deadline starts
     only after it returns) are awaited with no deadline of the harness's
     own. Over HTTP the client's 30 s request timeout bounds them; on the
     embedded PostgreSQL store nothing bounds the statement. Also unbounded:
     `apply_schema` (`targets.rs:48`) and `store.close()` (`run.rs:87`).
   - Go: everything runs under `context.Background()` (`main.go:46`). The
     Go client is built with "No timeout - let context handle it"
     (`internal/eventclient/client.go:32-34`), so the HTTP appends
     (`append.go:26`, `live.go:92`) have no deadline, and neither have the
     PostgreSQL `AddEvent`, `ApplySchema` and `Start` calls
     (`targets.go:60-75`).
   - `bench/run:24` runs each harness with no deadline. `bench/stop-postgres:8,10`
     waits `-t 10` and does not say where 10 comes from (`start-postgres`
     does, for its own numbers).
   A hung append would hang the run rather than fail it.

8. **The Method says a duplicate delivery or an error always fails the run.
   For the last event it does not.** `2026-12-10-latency.md:22`: "A delivery
   of any other sequence, a second delivery to one stream, an error ...
   fails the run." Both harnesses check arrivals only while waiting for the
   next event (`live.rs:190-207`, `live.go:98-117`). After the last event's
   deliveries they abort or cancel the readers (`live.rs:98-100`,
   `live.go:58-59`) without reading what is still queued. A second delivery
   of the last event, or an error after it, is not seen. The statement is
   true only for events that have another event after them.

9. **Claims that the committed data does not support.** The "earlier full
   run" figures (`2026-12-10-latency.md:48,101,102,103`: 53.5 against 14.7 µs;
   Rust 1.5 to 2.3 ms, Go 1.4 to 2.0 ms), the `TOKIO_WORKER_THREADS` and
   `GOMAXPROCS` runs (line 101), and the earlier long-poll losses at 370 and
   399 (line 110, `TIDY.md` item 2) have no raw lines under
   `docs/measurements/`. The report also does not say how the two check
   files were made. The harness has no option to run one case, and
   `...-append-check.jsonl` has no `round` field, so it was not written by
   `bench/run`. It came in with commit 7a31552, before the live-stream change
   in 74ba45e. The brief asks for statements true of the committed raw data:
   either commit the data or mark these figures as not reproduced here.

10. **The list of cases where Rust is faster is incomplete.**
    `2026-12-10-latency.md:105` names only the memory store through HTTP and
    PostgreSQL embedded. By the same rule, Rust is also faster on the
    embedded memory store's appends: `append-1` p99 (5.2 to 10.4 against
    24.8 to 32.7 µs), `append-10` p90 and p99, and `append-100` p90 and
    p99. If the sentence is meant to list every case, it leaves these out.

## Low (do not by themselves fail the slice)

- `crates/gotoes-bench/src/live.rs:71` `measure_live` takes `pause` as a
  parameter. `run.rs:127` always passes `LIVE_PAUSE`, and only the tests
  pass anything else (`live/tests.rs:12`, 1 ms). It is a timing knob that
  exists for tests (CLAUDE.md, "No test-only behaviour"), here in a binary
  rather than a library.
- Commit e31a2cd changes harness code (`bench/go/main.go`,
  `bench/summarise`) under a `docs:` subject.
- `bench/run` deletes `$go_bin` only on success (`bench/run:33`). When a
  harness fails it exits at line 27 and leaves the binary in `/tmp`.
