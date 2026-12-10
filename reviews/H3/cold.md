Commit: 99a0999426fa17cdf1bd021d0f47d32443f5d883
Verdict: fail

Cold review of slice H3, second round (confirm pass). Base 6f5d8b6, Go
reference gotoesdev/gotoes d9c89c7. First round: e8428c4, verdict fail.

What I checked and found true at this commit:

- `scripts/check full` (CARGO_BUILD_JOBS=4): exit 0, "full gate passed".
  `cd bench/go && go test ./...` and `go vet ./...` pass.
- No library code or public item changed; the diff from e8428c4 touches only
  `crates/gotoes-bench`, `bench/`, `docs/measurements/`, `TIDY.md` and
  `reviews/H3/`.
- `bench/summarise docs/measurements/2026-12-10-latency.jsonl` reproduces
  both tables of the report exactly. The file has 168 lines, as three rounds
  should give (Rust 24 a round; Go 32: memory and PostgreSQL each with 6
  embedded, 4 HTTP, 3 long-poll, 3 embedded-raw), and no failure lines.
- The "Noise" paragraph is true of the data: median spreads 19% (quartiles
  13% and 35%, largest 157% on Rust HTTP `live-10`) on memory and 11%
  (7%, 19%, largest 33%) on PostgreSQL, with the two memory HTTP `live-1`
  rows left out for medians below zero; p99 within 1.5 in 18 of 28 and 23
  of 28 rows, at most 4.28 and 2.22.
- Shortfall 1's figures, the main-thread figures (58.8 against 13.3 µs;
  PostgreSQL append-100 Rust 4.0 to 16.1, Go 14.2 to 15.8 ms) and the
  worker-thread figures (3.7, 6.1, 5.1, 5.3 µs; Go 10.7, 16.0, 11.6, 11.0
  µs) agree with the committed files. `2026-12-10-latency-main-thread.jsonl`
  is byte for byte the first round's `2026-12-10-latency.jsonl`.
- The Rust cases now run in a spawned task (`main.rs`), so on a worker;
  `bench/threads` sets `TOKIO_WORKER_THREADS`, which `#[tokio::main]` reads.
- The Rust HTTP server is now served through `Server::write_timeout_listener`
  (`targets.rs`), as `gotoes-dev-server` does (`main.rs:54,64-69`); the
  default write timeout is 15 s (`settings.rs:53`).
- Go's `embedded-raw` stores use `eventserver.NewFlexibleTypeRegistry`,
  whose `UnmarshalEvent` returns the event undecoded when the base registry
  does not know the schema type (`internal/eventserver/registry.go:66-72`),
  so the statement that it delivers undecoded holds.

## Earlier findings

1. Shortfall definition contradicted by the text. **Resolved.** The rule is
   now the three rounds only (report line 33), the table and the text agree
   (one "slower" row: PostgreSQL embedded `append-100`), and `TIDY.md` item 5
   states the same rule.
2. p99 rank. **Partly resolved.** The report (line 31) is now right. Not
   fixed in code: `crates/gotoes-bench/src/options.rs:17-18` still says
   "2000 appends a case, whose p99 is the 20th largest sample"; it is the
   21st (rank `ceil(0.99 * 2000) = 1980`). See new finding A.
3. Noise statements. **Resolved** (checked above).
4. "Median of the three runs" with two-run rows. **Resolved.** Every row
   now has 3 runs a harness (or 0), the table has a Runs column, and
   `bench/summarise`'s docstring says the middle of two runs is their mean.
5. Not served as `gotoes-dev-server` serves. **Resolved** (checked above),
   and the 15 s write timeouts on both sides are stated.
6. Main-thread appender and "every task on one thread". **Resolved.** The
   cases run on a worker; the earlier figure is kept as a harness shortfall
   with its data committed, and the threads experiment is re-run and
   committed.
7. Waits without a deadline. **Mostly resolved.** Rust: every append,
   connect, schema, start and close is under `within` (30 s, source stated in
   `deadline.rs`). Go: appends under `callDeadline`, each case under
   `caseDeadline`; `bench/run` and `bench/threads` under `timeout`; the 10 s
   of `bench/stop-postgres` now has its source. Two statements about these
   deadlines are not true; see new findings B and C.
8. Last event's duplicate or error not seen. **Resolved.** Both harnesses
   append one more, uncounted event (`live.rs:94-97`, `live.go:72-78`); the
   report and the module comments say so.
9. Claims not supported by committed data. **Mostly resolved.** The check
   files are gone; the earlier run and the threads experiment are committed;
   the statements file says how it was made; the long-poll losses 370 and
   399 are marked as from runs whose lines were not kept. Left: `TIDY.md`
   item 4's "53 to 59 µs against Go's 13 to 15 µs" (new finding E).
10. Faster list incomplete. **Resolved.** The table has a "faster beyond the
    noise" column and the text points at it.

Low items of round one: the `pause` parameter is gone (`live::PAUSE`);
`bench/run` removes the Go binary by `trap`; the `docs:` subject of e31a2cd
is recorded in `TIDY.md` item 5. All resolved.

## New findings

A. **`options.rs:17-18` states the wrong rank for p99.** "whose p99 is the
   20th largest sample": by the rule in `stats.rs` and the report (line 31),
   with 2000 samples p99 is the 1980th, the 21st largest. A statement in the
   code that is false. Carried over from round one, finding 2.

B. **"whose timer is outside the span timed" is false for the Rust appends
   that do not finish on their first poll.** Report line 27 and
   `crates/gotoes-bench/src/append.rs:23-24`. `within` is
   `tokio::time::timeout(CALL_DEADLINE, call)` around a future that takes
   `Instant::now()` inside (`append.rs:55-59`, `:64-68`). In Tokio 1.54.1,
   `timeout` only builds an unregistered `Sleep` (`time/timeout.rs:86-99`);
   `Timeout::poll` polls the inner future first and polls the `Sleep` only
   when the inner future is pending (`time/timeout.rs:210-224`); and the
   `Sleep` makes and registers its timer entry on its first poll
   (`time/sleep.rs:404-...`, `timer` is `None` until then). So on every
   append that is pending at its first poll (all HTTP appends, all
   PostgreSQL appends), the timer is made and put into the timer wheel after
   `started` and before the call returns: inside the span. Go makes its
   deadline's timer in `context.WithTimeout` before `started`
   (`bench/go/append.go:29-31`), so the two harnesses differ here. The cost
   is small against spans of 60 µs and more, but the statement is not true.
   Either say so, or have the timer registered before the clock starts (for
   example a pinned `tokio::time::sleep` polled once before `started`, then
   raced against the call). The live appends (`live.rs:197-201`) are not
   affected: their span starts at the return.

C. **"Every call has a deadline of 30 s (`deadline.rs`, `callDeadline` in
   `append.go`)" is not true of the Go harness.** Report line 27, and
   `TIDY.md` item 5 ("a 30 s deadline on every call"). In Go only the appends
   get `callDeadline` (`append.go:29`, `live.go:94`). The store's setup,
   `memorystore` `Start`, `postgresstore.ApplySchema` and `Start`
   (`bench/go/targets.go:55-77`), get the case's context, whose deadline is
   10 minutes (`main.go:67-70,85`); `store.Close()` and `db.Close()` take no
   context. In Rust the same steps each have 30 s (`targets.rs:64-77`,
   `targets.rs:38-41`). The sentence should say which calls have which
   deadline.

D. **Go's long-poll client lost an event in the committed worker-thread
   data, which the report and `TIDY.md` leave out.**
   `2026-12-10-latency-threads.jsonl` holds a failure line: round 1, threads
   4, memory, `http-longpoll`, `live-10`, "sequence 1020 was not delivered to
   every stream within 5s". The report ("Found while measuring", last item)
   and `TIDY.md` item 2 list the losses as 708 and 819 (and 370 and 399,
   not kept) and "none in the final rounds". Both are incomplete about how
   often it happens in the data committed with them. Add it.

E. **`TIDY.md` item 4's figures are not those of the committed run.** "The
   first measurements had Rust at 53 to 59 µs against Go's 13 to 15 µs." The
   committed `2026-12-10-latency-main-thread.jsonl` gives one-stream medians
   of 51.3, 58.8 and 60.0 µs for Rust and 11.2, 13.3 and 18.5 µs for Go.
   53.5 and 14.7 are from the earlier run whose lines were not kept (round
   one, finding 9). Low: quote the committed range, or say where 53 and 15
   come from.

F. **The Go harness swallows close and serve errors that the Rust harness
   fails on.** `bench/go/targets.go:58,78` (`_ = store.Close()`,
   `_ = db.Close()`), `:178` (`_ = server.Serve(listener)`), `:179`
   (`_ = server.Close()`). The Rust harness fails a case whose store does not
   close in time (`run.rs` `shut`, `targets.rs:38-41`) and whose server
   stopped during the case (`targets.rs` `stop`). Low: none of these comes
   before a sample is taken, so no figure depends on it; but a Go server that
   stops serving is seen only as failed appends, and a close error not at
   all.

G. **Low: the source of `caseDeadline` understates the longest case.**
   `bench/go/main.go:67-68`: "the longest took about 20 s (2100 batches of
   100 events on PostgreSQL)". With Go's PostgreSQL embedded `append-100`
   median 13.9 ms and p90 31.5 ms, the calls at or above the median alone
   take at least 900 x 13.9 ms + 210 x 31.5 ms, about 19 s, so the case
   takes more than that. Ten minutes stays well clear either way.

## Verdict

Fail on A, B and C: each is a statement in the report or the code that is
not true of the code. D and E are statements incomplete or not matched by
the committed data; F and G are low. The measurements, the tables, the
noise figures and the shortfall classification are true of the committed
raw data.
