Commit: 2edec457e0a188a066e17474cc86470d8022f036
Verdict: pass

# Slice H3, fourth round: do the Go and Rust harnesses still measure the same thing?

Base `6f5d8b6`; Go `d9c89c7` (checkout clean). Third round at `ef772ce` (pass, with three low wording points). Compared at `2edec45`.

`git diff ef772ce 2edec45 -- . ':!reviews'` touches `TIDY.md` (items 2 and 5 reworded, item 8 added), `docs/measurements/2026-12-10-latency.md`, and two code files: `crates/gotoes-bench/src/append.rs` (doc comment only) and `crates/gotoes-bench/src/live/tests.rs` (test `7164e60`). No file under `bench/go` changed, and no Rust harness code outside comments and that test file changed. So both harnesses do what they did at `ef772ce`, and the comparison of cases stands as it was. `cd bench/go && go test -count=1 ./...` and `go vet ./...` pass. The workspace suite and `scripts/check` were not run, as instructed.

This slice ports no Go tests, so there is no table of Go tests. The table below lists the cases measured.

## The test change (`7164e60`)

Two count-0 cases were removed: `(2, 0)` from `given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails`, and `0` from `given_a_stream_that_yields_an_error_then_the_measurement_fails`. The comment added to each gives the reason: with no counted event, the case can end once every stream has delivered the last, uncounted event, before the duplicate or the error arrives. That is how the harness works on both sides: the last event is there to catch a fault after the last counted one, and a fault after the last event itself is not caught (`live.rs:197-231`, `live.go:94-131`). The measurements use 1000 counted events, so no measured configuration is affected. Each test keeps cases with 1 and 3 events, which check the same fault. The Go harness has no test of either fault (`harness_test.go`), so no Go test is weakened. "0 failures in 30 runs after" (`TIDY.md` item 8) was not checked, since the suite was not run here.

## Earlier observations

| Observation (round 3) | Status | Evidence |
|---|---|---|
| 1. `append.rs` said "its timer is made before the clock starts". | resolved | It now says "its deadline is set before the clock starts, and Tokio makes and registers its timer the first time the call waits, which is inside the span timed". In Tokio 1.54.1, `timeout` computes the deadline and makes the `Sleep` before the inner future runs; the timer entry is made and registered on the first poll that waits (`time/sleep.rs:423-426`). `started` is taken inside the timed future (`append.rs:57-70`). The sentence is true. |
| 2. "HTTP server run[s] under the case's deadline". | resolved | The report now says "its HTTP server takes no context and is stopped when the case returns". `serve` takes no context (`targets.go:149`), and `runCase` defers its stop (`main.go:121-125`). True. |
| 3. "every call ... has a deadline of 30 s", with the memory store and the live streams as exceptions. | resolved | The report now says each append has 30 s, "as do a PostgreSQL case's connection, schema, start and close; the memory store's start and close do not wait, and take none. A live stream's opening and each delivery have the deadlines of 10 s and 5 s". `targets.rs:31-35` (memory `shut`, no deadline), `:45-51` (memory start), `:64-75` and `:40` (PostgreSQL steps under `within`); `live.rs:35,39,168,203` (10 s and 5 s), as in Go (`live.go:26,28,68,101`). `TIDY.md` item 5 now says "in Rust on each PostgreSQL setup step and close too". True. |

## The report's other new statements

- Long-poll loss counts. The report and `TIDY.md` item 2 now count cases, not result lines: "2 of the 12" in `2026-12-10-latency-main-thread.jsonl`, "1 of the 8" in `2026-12-10-latency-threads.jsonl`, "none of the final rounds' 12". Checked against the files. Main thread: 3 rounds of 4 cases (one and ten streams, each store); `live-1` of round 1 (sequence 708) and `live-10` of round 2 (sequence 819) failed, both on memory. Threads: memory only, 2 rounds of 2 thread settings of 2 cases, 8; `live-10` of round 1 at 4 threads (sequence 1020) failed. Final (`2026-12-10-latency.jsonl`): 3 rounds of 4 cases, 12, no failure line. A failed ten-stream case has an error line and no `live-10-last` line, as the report says. All three counts are true.
- "the streams have 10 s to open", added to the live case's description: `OPEN_DEADLINE` (`live.rs:35`) and `openDeadline` (`live.go:26`) are both 10 s. True.
- The "Deadlines" paragraph's account of what the deadlines cost inside the span (Tokio's timer on the first wait; `lib/pq`'s goroutine per statement under a context with a deadline) is unchanged from round 3, where it was checked.
- `TIDY.md` item 8 lists the adversary's survivors as tests not written; it makes no statement about how the two harnesses differ.

## Cases

| Case | Store | Transport | Status | Notes |
|---|---|---|---|---|
| append-1, append-10, append-100 | memory | embedded | same | Unchanged. |
| append-1 | memory | http | same, differences stated | Unchanged. |
| append-10, append-100 | memory | http | Go n/a, stated | `eventclient.AddEventBatch` returns `ErrNotSupported`. |
| live-1, live-10, live-10-last | memory | embedded | same, differences stated | Unchanged. |
| live-1, live-10, live-10-last | memory | embedded-raw | Go only, stated | |
| live-1, live-10, live-10-last | memory | http | same, differences stated | |
| live-1, live-10, live-10-last | memory | http-longpoll | Go only, stated | The loss counts are now correct (above). |
| append-1, append-10, append-100 | postgres | embedded | same, differences stated | Unchanged. |
| append-1 | postgres | http | same, differences stated | |
| append-10, append-100 | postgres | http | Go n/a, stated | |
| live-1, live-10, live-10-last | postgres | embedded | same, differences stated | |
| live-1, live-10, live-10-last | postgres | embedded-raw | Go only, stated | |
| live-1, live-10, live-10-last | postgres | http | same, differences stated | |
| live-1, live-10, live-10-last | postgres | http-longpoll | Go only, stated | |
| statistics | all | all | same | Unchanged. |
| run order, store per case, transports | all | all | same, stated | Unchanged. |

## Observations (low; none changes what a figure means)

1. The doc comment on `Shut::shut` (`targets.rs:27`) says "Closes the store, within `CALL_DEADLINE`". The memory store's implementation (`:31-35`) has no deadline, as the report now says. This was there at `ef772ce`.
2. The report's parenthetical "a run has four long-poll cases: one and ten streams on each store" explains the 12s; the threads file's 8 comes from runs on the memory store only (2 cases a run). The count is right; the parenthetical does not say why it differs.
3. Carried from earlier rounds, unchanged: Tokio's 2 ms pause lasts 2 to 3 ms (stated, outside the span); Go's arrival channel is buffered (65536) and Rust's is unbounded (both read the clock before sending); Go's readers pass the case's context to `Next`.

## Verdict

Pass. The harness code is unchanged apart from one comment and the removal of two count-0 test cases, whose reason is true and which leave no measured configuration or Go test unchecked. The three low points of round 3 are resolved, and the report's corrected long-poll counts and its other statements about what differs are true of the code and the committed data.
