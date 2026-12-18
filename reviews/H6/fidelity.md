Commit: 7954ec1a1a93b851620244ca4651072a8cf5d186
Verdict: fail

# Slice H6 fidelity review, round 1

Scope: this slice ports no Go test. I checked instead that each case is measured the same way in the Go harness (`bench/go`, against Go d9c89c7 at /home/user/gotoes) and the Rust harness (`crates/gotoes-bench`), as at this commit. I also checked the report's description of the confirmation run and its statement of which code paths changed since H3. I did not run any timing measurement. No build or test was needed: the slice changes no Rust or Go code, only `bench/start-postgres` and documents.

## What matches (no finding)

| Item | Go | Rust | Same? |
|---|---|---|---|
| Warm-up and count | `main.go:29-31` defaults 2000 / 1000 / 100; `bench/run` passes none | `options.rs:19-23` `DEFAULT_PLAN` 2000 / 1000 / 100 | yes |
| Append span | `append.go:216-229`: params and context made first; `time.Now` immediately before `t.single`/`t.batch`, `time.Since` immediately after | `append.rs:29-46`: `quote`/`batch` built first; `Instant::now` inside `within`, immediately before the call, `elapsed` immediately after | yes (the Tokio deadline timer inside the span is stated in H3, "Deadlines") |
| HTTP append encoding | `targets.go:187-193` `rawParams` (JSON encode) inside the span | client serialises inside the call | yes, stated (H3, "What differs", item 2) |
| Sequence check | `append.go:58-70` | `append.rs:51-71` | yes |
| Live span | `live.go:96-99`: `returned` after `t.single` returns; arrival `at` taken by the reader as soon as `Next` returns or the frame's blank line is read (`targets.go:113-114`, `267-268`) | `live.rs:197-200`: `returned` inside `within`, after `add_event` returns; `at` taken as soon as the stream yields (`live.rs:130-131`) | yes; Go's decode inside the span embedded and the SSE frame read without decoding are stated (H3, "What differs", items 1 and 3) |
| Open before append | `live.go:65-69`, `126-142`; 10 s | `live.rs:84-89`, `164-187`; 10 s | yes |
| Delivery deadline, append deadline in live | 5 s from `returned`; `callDeadline` 30 s (`live.go:94-102`) | 5 s from `returned`; `CALL_DEADLINE` 30 s (`live.rs:197-203`) | yes |
| Pause, warm-up, last uncounted event | `time.Sleep(2ms)` before each of `warmup+count+1` appends (`live.go:72-87`) | `tokio::time::sleep(2ms)` likewise (`live.rs:94-103`) | yes; the Tokio 2 to 3 ms is stated (H3, item 5) |
| `live-10-last` | max of each event's samples (`live.go:79-85`) | max (`live.rs:97-101`) | yes |
| New store and table per case | `main.go:86-88`, `103-115`, `targets.go:52-79` | `run.rs:87-91`, `targets.rs:45-77` | yes |
| Store settings | `memorystore.New`, `postgresstore.NewWithTable` defaults; live poll 100 ms, watermark 1 s (`postgresstore/shared_reader.go:17`, `watermark_checkpoint.go:51`) | `MemoryStore::new`, `PostgresStore::new` defaults; the same constants (`shared_reader.rs:32`, `persisted_watermark.rs:51`) | yes |
| Connect timeout | `connect_timeout=5` (`main.go:44`) | `CONNECT_DEADLINE` 5 s (`options.rs:27`, `68`) | yes |
| Store and case setup deadlines | 10 min case deadline (`main.go:70`) | 30 s for each step (`targets.rs:64-76`) | differ; stated (H3, "Deadlines") |
| Cluster | `bench/run:20-29` gives each harness's run a new `bench/start-postgres` cluster, with `autovacuum_naptime=1s` for both | same | yes |
| Worker threads | GOMAXPROCS 4 | Tokio 4 workers; cases in a spawned task (`main.rs:48-51`) | yes, stated (report, "Machine"; H3, "Method") |
| Go-only cases | `embedded-raw` and `http-longpoll` get the same warm-up, count, span, pause and deadlines through the same `measureLive` (`main.go:80-88`, `targets.go:88-99`, `205-235`) | none | as stated (H3, "Transports" and item 1) |

Confirmation run: report line 27 describes a copy of `bench/run` outside the repository, with `cd` naming the repository and the loop `for harness in rust go; do`. Line 45 describes editing that line of `bench/run` itself. The two give the same run, and either can be reproduced. The raw file `2026-12-18-latency-rust-first.jsonl` has Rust before Go in each of the three rounds, and `2026-12-18-latency.jsonl` has Go first. No finding.

Code paths since H3 (`git diff 1bcc30e 0ab46dd`, non-test files): the report is right.
- None of the append paths changed. `routes/append.rs`, the client's append, and the memory and PostgreSQL appends do not appear in the diff.
- `authorisation.rs` changed (it now uses `WriteIntent::from_params`), but that code runs only with authorisation set, and the harness sets none.
- `Shared` gained `shutdown` (`routes.rs`), and the append route does not read it.
- The client's `exchange.rs` lost `open`, which the append does not use.
- The PostgreSQL `error/primary.rs` and `go_time.rs` changes touch only the text of errors and health.
- The live paths changed in B6, B7/B8, Q1 and H4 as described. The server's `routes/visible.rs` limit check (Q1), which sits on the HTTP per-event path, is covered by "the server's route count a `limit`".
- `crates/gotoes-bench` changed only in comments and tests since `3271100`/`1bcc30e` (`append.rs`, `options.rs` doc comments; test files). `bench/go` changed only in a comment (`main.go:67-69`).
- `8732b4b..7954ec1` touches only `gotoes-dev-server`, which `gotoes-bench` does not depend on. `Cargo.lock` is unchanged.

## Findings

1. **The cases are not run in the same order in the two harnesses. What precedes the HTTP live cases on the cluster differs, and with `autovacuum_naptime=1s` this has a visible effect. The report does not state it.** Report line 23 says "the same cases in the same order in both harnesses".
   - Rust runs `append-1, append-10, append-100, live-1, live-10` through HTTP (`crates/gotoes-bench/src/run.rs:34-40`, `86-92`).
   - Go runs `append-1, live-1, live-10` through HTTP, skipping its batch cases (`bench/go/main.go:55-65`, `80-85`). It then runs `http-longpoll` and `embedded-raw`.
   - The raw lines show it: round 1 of `2026-12-18-latency.jsonl` has Go `postgres http append-1` followed directly by `live-1`, and Rust `postgres http append-100` followed by `live-1`.

   So Rust's PostgreSQL HTTP `live-1` starts right after 2100 appends of 100 events onto a 210 000-row table. Go's starts after 2100 single appends. Rust's cluster has also taken about twice the rows by then.

   The slice's own log shows the effect:
   - Autovacuum analyses the HTTP append-100 table `_7` at 10:58:48.388 (`docs/measurements/2026-12-18-latency-postgres-log.txt:96`). That is after that case's connection closed at 10:58:47.718 (line 95), so inside Rust's HTTP `live-1`.
   - A WAL-triggered checkpoint starts at 10:58:45.799 (line 91), during Rust's HTTP append-100. It is spread over the following minutes, which include Rust's HTTP live cases.
   - No Go log was made, so it is not known whether Go's run reaches a WAL checkpoint, or when.

   The same applies on the memory store: Rust's HTTP `live-1` follows HTTP `append-100`, and Go's follows HTTP `append-1`. The report needs to state this difference in order and what precedes each HTTP live case, and accept it with a reason. That reason must cover the autovacuum and checkpoint activity this slice's own setting and log expose. The difference weighs against Rust, so it does not reverse the report's PostgreSQL HTTP live claims, but it is not stated.

2. **The HTTP append span in Rust has per-request timers that Go's does not have. Neither report states the asymmetry.**
   - Rust: the client wraps each attempt in `tokio::time::timeout(request_timeout + extra_time, ...)` (`crates/gotoes-client/src/exchange.rs:97-106`; `settings.rs:63`, default 30 s). The server's listener arms a write `Sleep` per write (`crates/gotoes-server/src/write_timeout.rs:148`, through `crates/gotoes-bench/src/targets.rs:94`). Both are inside the timed span of every HTTP append.
   - Go: `internal/eventclient` makes its `http.Client` with no timeout (`/home/user/gotoes/internal/eventclient/client.go:28-35`). The harness's `http.Server` serving `/events` has no write timeout (`bench/go/targets.go:177`). Go's 15 s write timeout applies only to the `sse` handler's frames (`/home/user/gotoes/sse/config.go:62`, `handler.go:85`, `99`).
   - H3 states the Rust listener's write timeout and Go's SSE write timeout, and the harnesses' own deadlines. It does not state that Rust's HTTP append carries a client request timer and a server write timer while Go's append carries neither.

   The difference is inherited from H3. It is still unstated, and it weighs against Rust.

3. **The store query behind an HTTP live stream differs (low).**
   - Go's `sse` handler is granted `Filters: [{Owners: ["default"], Namespace: "quotes"}]` (`bench/go/targets.go:153-155`). The handler narrows the request to that filter, so Go's store matches the owner as well.
   - The Rust client asks for `Filter::default().with_namespace("quotes")` with no owner (`crates/gotoes-bench/src/live.rs:119`), through a route with no authorisation (`targets.rs:93`).
   - H3 states that "the Go read goes through the `sse` handler's authorisation layer". It does not state that the store-side filter differs by an owner term. The report should state this and accept it, or the Rust harness should ask for the same owner.

Verdict: fail, because of findings 1 to 3. Each is a difference in how a case is measured that the report does not state or accept.
