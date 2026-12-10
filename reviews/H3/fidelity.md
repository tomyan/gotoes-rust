Commit: 99a0999426fa17cdf1bd021d0f47d32443f5d883
Verdict: fail

# Slice H3, second round: do the Go and Rust harnesses measure the same thing?

Base `6f5d8b6`; Go `d9c89c7`. First round at `e8428c4` (fail: F1, F2, F3). Compared at `99a0999`: `crates/gotoes-bench/src/{main,run,append,live,deadline,quote,stats,targets,options}.rs` with `bench/go/{main,append,live,quote,stats,targets}.go`, `bench/run`, `bench/threads`, `bench/summarise`, and the library code each harness calls (Go `memorystore`, `postgresstore`, `internal/eventserver` and its `FlexibleTypeRegistry`, `internal/registry/decode_stored.go`, `sse`, `lib/pq` v1.10.9; Rust `gotoes-memorystore`, `gotoes-postgres`, `gotoes-server`, `gotoes-client`; Tokio 1.54.1's `time::timeout` and `Sleep`). The harness code is unchanged from `3271100`, the commit the report names; `99a0999` adds only tests. `bench/summarise docs/measurements/2026-12-10-latency.jsonl` gives tables identical to the report's (96 Go lines, 72 Rust, no failure lines). `cd bench/go && go test -count=1 ./...` and `go vet ./...` pass. The workspace suite and `scripts/check` were not run, as instructed.

This slice ports no Go tests, so there is no table of Go tests; the table below is of the cases measured.

## Earlier findings

| Finding | Status | Evidence |
|---|---|---|
| F1. Go's embedded stores decode each delivered payload; Rust's do not; not stated. | resolved | Stated in "What differs", first item. `embedded-raw` (Go, live cases) appends `rawParams` payloads to a store built with `eventserver.NewFlexibleTypeRegistry` (`main.go` `runCase`: only `embedded` gets the typed registry). `quote_received_v1` is not in the base registry, so `FlexibleTypeRegistry.UnmarshalEvent` returns the event unchanged and `DecodeCopy` only copies the bytes, as the Rust stores clone the stored JSON. The payload is encoded inside `single`, before `returned`, so outside the live span. |
| F2. The Rust cases ran on the main thread, outside the workers; not stated. | resolved | `main.rs` now runs `run::run_all` in `tokio::spawn`; the readers are spawned from that task. Stated in "Method" ("The Rust cases run in a task on one of the runtime's workers, as the Go cases run in a goroutine"); the earlier main-thread run is kept and labelled (`2026-12-10-latency-main-thread.jsonl`), and the memory live figures were re-measured. |
| F3. The Go tests claimed to be the same cases as the Rust ones. | resolved | The comment now reads "The cases of crates/gotoes-bench's stats and quote tests". Added: one sample (median, p90, p99), n = 200, Count and Max of the negative case, signed time of equal instants, carriers 0..3, quote 12's absent owner and id, `batchParams(0, 100)` and `(5, 0)`. Left: the one-sample case does not check Count and Max (Max is checked on three other inputs); `nanos` has no Go function. Neither can hide a difference in what is measured. |

## Cases

| Case | Store | Transport | Status | Notes |
|---|---|---|---|---|
| append-1 | memory | embedded | same | Same payload and keys (`quote(call*size)`: namespace `quotes`, aggregate `delivery`/`delivery-n`, byte-identical JSON), 100 + 2000 calls, payload encoded inside the call on both. Rust's memory `add_event` never waits, so its deadline timer is never made; Go's is made before the clock. |
| append-10, append-100 | memory | embedded | same | As append-1, through `add_event_batch` / `AddEventBatch`. |
| append-1 | memory | http | **finding F4**; otherwise same, differences stated | Encoding inside the call, the id made by the Rust client: stated. Deadline timer: see F4. |
| append-10, append-100 | memory | http | Go n/a, stated | `eventclient.AddEventBatch` returns `ErrNotSupported`. |
| live-1, live-10, live-10-last | memory | embedded | same, differences stated | Start from now fixed at the query on both, filter `quotes`, stream opened before any append, 2 ms pause outside the span, 100 + 1000 + 1 uncounted event, span from the append's return to the reader's clock read, 5 s delivery deadline made after `returned`, same failure checks. Go's decode stated (F1). Both now append from a worker (F2). |
| live-1, live-10, live-10-last | memory | embedded-raw | Go only, stated | Measures Go's store without the decode; see F1. |
| live-1, live-10, live-10-last | memory | http | same, differences stated | Go `sse` handler's headers sent after its query; Rust client completes on the start frame sent after the server's live query. Grant of owner `default`, authorisation layer, Go frame read without decode, Rust decoded event: stated. |
| live-1, live-10, live-10-last | memory | http-longpoll | Go only, stated | `SinceSequence` 0 for `FromNow`, open reported at once, failures written as lines: stated. |
| append-1, append-10, append-100 | postgres | embedded | **finding F4**; otherwise same | Each store by its default constructor on a new table with the schema applied, started; same socket, user, `dbname`, port and 5 s connect deadline. Deadline work inside the span differs on both sides: see F4. |
| append-1 | postgres | http | **finding F4**; otherwise same, differences stated | As memory http. |
| append-10, append-100 | postgres | http | Go n/a, stated | |
| live-1, live-10, live-10-last | postgres | embedded | same, differences stated | Go's per-row `DecodeCopy` into `QuoteReceived` stated (F1). The append's deadline work falls before `returned`, outside the live span, on both. |
| live-1, live-10, live-10-last | postgres | embedded-raw | Go only, stated | |
| live-1, live-10, live-10-last | postgres | http | same, differences stated | Go's HTTP store uses the flexible registry: no struct decode on either side. |
| live-1, live-10, live-10-last | postgres | http-longpoll | Go only, stated | |
| statistics | all | all | same | Nearest rank `ceil(p*n/100)` on both (`div_ceil` / `(p*n+99)/100`); count, median, p90, p99, max; `live-10-last` is each counted event's largest delivery on both; signed samples on both. |
| run order | all | all | same, stated | Per store, memory then PostgreSQL: Rust embedded, http; Go embedded, http, http-longpoll, embedded-raw. The report's Method now lists all four. Cases append-1, 10, 100, live-1, live-10 on both. A new store per case, closed at its end on both (Rust's memory store is now closed by `shut`, not dropped). `bench/run` alternates Go and Rust, each run on a new cluster. |
| how each transport reaches the store | all | all | same, differences stated | Embedded: the store in process. HTTP: a loopback server in process; Rust `gotoes-server` routes with defaults and the write-timeout listener and `gotoes-client` defaults; Go `internal/eventserver` at `/events`, `sse` handler at `/stream`, `internal/eventclient`. All stated. |

## Finding

**F4. The report says each call's deadline timer is outside the span timed; on the Rust side it is not, and on the Go side the deadline adds work inside the PostgreSQL append span. Neither is stated.**

The report ("Method": "Every call has a deadline of 30 s (`deadline.rs`, `callDeadline` in `append.go`), whose timer is outside the span timed") and the doc comment of `measure_appends` in `append.rs` say the same.

- Rust: `deadline::within` is `tokio::time::timeout(CALL_DEADLINE, call)`, and in `append.rs` `started = Instant::now()` is taken inside `call`. In Tokio 1.54.1, `Timeout::poll` polls the inner future first and polls its `Sleep` only when the inner future returns `Pending` (`src/time/timeout.rs`); `Sleep::poll_elapsed` makes the timer entry on that first poll (`Timer::new`, `init`), registers it with the time driver and takes a step of the task's budget (`src/time/sleep.rs`). So for every append that waits, which is every HTTP and every PostgreSQL append (the memory store's append never waits), the timer is made and registered after `started` and before the call returns: inside the span. The timer is deregistered when `within` returns, after the clock stops.
- Go: `context.WithTimeout` makes the timer before `started`, as the report says. But the context then has a `Done` channel, and `lib/pq` v1.10.9 starts a goroutine for each statement run under such a context to watch for its cancellation (`conn_go18.go` `watchCancel`); `postgresstore.AddEvent` and `AddEventBatch` pass the context to every statement (`append.go` `appendBatch`). That goroutine's start is inside the PostgreSQL append span, about four statements a call. (The case's 10-minute context would cause it even without `callDeadline`.) The HTTP client only selects on the channel.

The cost is small against the spans concerned (a timer registration on the Rust side, some goroutine starts on the Go side, against 60 µs to 18 ms), and it does not touch the live spans, which start at `returned`, after the deadline work on both sides. It is unlikely to move any figure beyond the noise, including the PostgreSQL append-100 shortfall. But the report states the opposite of what the Rust code does, and the lead's question was whether the deadline timers are outside the span. To pass, either:

- state it: replace "whose timer is outside the span timed" with what each side does (the Rust timer is made and registered inside the span of an append that waits; Go's is made before it, and under a deadline `lib/pq` starts a goroutine for each statement), in the report and in `append.rs`'s doc comment; or
- make the Rust side match the sentence: pin `tokio::time::sleep(CALL_DEADLINE)`, poll it once before `Instant::now()` so that it is registered, then race the call against it; and state the Go goroutine.

## Observations (no effect on the span measured)

- Tokio's 2 ms pause lasts 2 to 3 ms; stated, outside the span.
- Arrival channels: Go buffered (65536), Rust unbounded; both read the clock before sending.
- Go's readers' `Next(ctx)` is given the case's context, which has a deadline; the Rust readers take none. That is each API's shape; the Go store's live path is the same with any context that has a `Done` channel.
