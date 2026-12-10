Commit: ef772ce841c7ea09e711434b28e044baa358c4a0
Verdict: pass

# Slice H3, third round: do the Go and Rust harnesses measure the same thing?

Base `6f5d8b6`; Go `d9c89c7` (checkout clean). Second round at `99a0999` (fail: F4). Compared at `ef772ce`.

`git diff 99a0999 ef772ce` touches `TIDY.md` ("2026-12-10, slice H3", items 2, 4 and 5), `docs/measurements/2026-12-10-latency.md`, `reviews/H3/`, and three code files: `bench/go/main.go`, `crates/gotoes-bench/src/append.rs` and `crates/gotoes-bench/src/options.rs`. In those three files every added or removed line is a comment: the diff has no other `+` or `-` lines. So both harnesses do what they did at `99a0999`, and the comparison of cases below stands as it was in the second round. `cd bench/go && go test -count=1 ./...` and `go vet ./...` pass. The workspace suite and `scripts/check` were not run, as instructed.

This slice ports no Go tests, so there is no table of Go tests. The table below lists the cases measured.

## Earlier findings

| Finding | Status | Evidence |
|---|---|---|
| F1. Go's embedded stores decode each delivered payload; Rust's do not; not stated. | resolved (round 2) | No change since. |
| F2. The Rust cases ran on the main thread, outside the workers; not stated. | resolved (round 2) | No change since. |
| F3. The Go tests claimed to be the same cases as the Rust ones. | resolved (round 2) | No change since. |
| F4. The report said each call's deadline timer was outside the span timed. On the Rust side it is not, and on the Go side the deadline adds work inside the PostgreSQL append span. | resolved | That sentence is gone. The report's new "Deadlines" paragraph says: "in Rust, Tokio registers the deadline's timer the first time an append waits, which every HTTP and PostgreSQL append does, after the clock has started; in Go the timer is made before the clock starts, but under a context with a deadline `lib/pq` starts a goroutine for each statement, inside the span of a PostgreSQL append. Neither touches the live spans". Checked against the code. In Tokio 1.54.1, `Timeout::poll` polls the inner future first (`time/timeout.rs:216`), and `Sleep::poll_elapsed` makes `Timer::new` and calls `init` (registration) on its first poll (`time/sleep.rs:404-427`). `append.rs` takes `started` inside the timed future (`:58`, `:67`). In Go, `context.WithTimeout` comes before `started` (`append.go:29-32`). In `lib/pq` v1.10.9, `watchCancel` starts a goroutine whenever `ctx.Done() != nil` (`conn_go18.go:102-105`), and query, exec, begin and prepare call it. The live spans start at `returned` (`live.rs:197-203`, `live.go:94`). `append.rs`'s doc comment says the same. See observation 1 for one point of wording. |

The cold reviewer's round-2 findings that bear on the comparison are also addressed in this diff. These are checked here only as far as they describe what differs:

- C (Go deadlines): the report now says which Go calls have which deadline. In Go, `Start`, `ApplySchema` and `Start` get `caseCtx` (`main.go:84-85`, `targets.go:55-77`), `store.Close`/`db.Close` take no context, and the appends get `callDeadline`. That matches the code. See observation 2.
- F (errors Go ignores): "What differs" now states that Go ignores the `Close` and `Serve`/`Close` errors (`targets.go:58,78,178-179`), and that Rust fails on the matching errors (`run.rs` `shut` → `targets.rs:39-41`; `targets.rs` `stop`). This is true. No sample is taken after them.
- D (third long-poll loss): `2026-12-10-latency-threads.jsonl` holds the failure line for sequence 1020 (round 1, 4 threads, memory, `http-longpoll`, `live-10`). The report and `TIDY.md` item 2 now cite it. "1 of the 12" counts result rows (`live-1`, `live-10` and `live-10-last` each), as "2 of the 18" already did.
- E: the main-thread medians cited (Rust 51.3, 58.8, 60.0 µs; Go 11.2, 13.3, 18.5 µs) are those in `2026-12-10-latency-main-thread.jsonl`.
- G: the `caseDeadline` comment now says the longest case takes "about 30 to 40 s". That fits Go's PostgreSQL `append-100` (2100 calls, median 13.9 ms, p90 31.5 ms).

## Cases

| Case | Store | Transport | Status | Notes |
|---|---|---|---|---|
| append-1, append-10, append-100 | memory | embedded | same | Unchanged since round 2. Rust's memory `add_event` never waits, so its deadline timer is never registered. |
| append-1 | memory | http | same, differences stated | The deadline difference is now stated (F4). |
| append-10, append-100 | memory | http | Go n/a, stated | `eventclient.AddEventBatch` returns `ErrNotSupported`. |
| live-1, live-10, live-10-last | memory | embedded | same, differences stated | Unchanged since round 2. |
| live-1, live-10, live-10-last | memory | embedded-raw | Go only, stated | |
| live-1, live-10, live-10-last | memory | http | same, differences stated | |
| live-1, live-10, live-10-last | memory | http-longpoll | Go only, stated | All three losses in the committed data are now cited. |
| append-1, append-10, append-100 | postgres | embedded | same, differences stated | The deadline work inside the span is now stated on both sides (F4). |
| append-1 | postgres | http | same, differences stated | As above. |
| append-10, append-100 | postgres | http | Go n/a, stated | |
| live-1, live-10, live-10-last | postgres | embedded | same, differences stated | |
| live-1, live-10, live-10-last | postgres | embedded-raw | Go only, stated | |
| live-1, live-10, live-10-last | postgres | http | same, differences stated | |
| live-1, live-10, live-10-last | postgres | http-longpoll | Go only, stated | |
| statistics | all | all | same | Unchanged. `options.rs` now gives the p99 of 2000 as rank 1980, the 21st largest. This agrees with `stats.rs` (`div_ceil`) and with `stats.go`. |
| run order, store per case, transports | all | all | same, stated | Unchanged. |

## Observations (low; none is a statement that changes what a figure means)

1. `append.rs`'s doc comment says "its timer is made before the clock starts, and Tokio registers it the first time the call waits". In Tokio 1.54.1, the `Sleep` and its deadline are made before the clock starts, inside `timeout`. The timer entry (`Timer::new`, an `Arc` clone of the handle and a few field writes) is made on the first poll, just before `init` registers it (`time/sleep.rs:423-426`), so it too falls inside the span. The report's wording ("Tokio registers the deadline's timer the first time an append waits") is exact. The doc comment is exact if "timer" means the `Sleep`. Suggested wording: "its `Sleep` is made before the clock starts; Tokio makes and registers its timer entry the first time the call waits, inside the span timed".
2. The report says Go's "HTTP server run[s] under the case's deadline of 10 minutes". `serve` takes no context (`targets.go:146-180`). The server is bounded by the case only because `runCase` returns once its context-bound calls fail, and the deferred `stop` then runs. The client's requests do carry the call's or case's context. The statement holds in that indirect sense.
3. The report says "In Rust every call to a store, the server or the cluster has a deadline of 30 s: each append, and a case's connection, schema, start and close". `TIDY.md` item 5 says "in Rust on each setup step and close too". Two exceptions:
   - The Rust memory store's `start` and `close` are synchronous and have no deadline (`targets.rs:32-35`, `:45-51`). They cannot wait.
   - The live readers' stream calls have no 30 s deadline in either harness. They are bounded by the measurer's open and 5 s delivery deadlines (`live.rs:164-231`), which the report states.
4. Carried from round 2 and unchanged:
   - Tokio's 2 ms pause lasts 2 to 3 ms. This is stated, and the pause is outside the span.
   - The arrival channels differ: Go's is buffered (65536) and Rust's is unbounded. Both harnesses read the clock before sending.
   - Go's readers pass the case's context to `Next`.

## Verdict

Pass. F4 is resolved: the report states what each harness's deadline does inside the append span, and that statement is true of Tokio 1.54.1, Go's `context` and `lib/pq` v1.10.9. The harness code is unchanged apart from comments. The report's other statements about what differs are true of the code. Observations 1 to 3 are wording points with no effect on any figure.
