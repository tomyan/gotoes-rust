Commit: e8428c4e8a216883a4d6b5726ca58b00a736935f
Verdict: fail

# Slice H3: do the Go and Rust harnesses measure the same thing?

Base `6f5d8b6`; Go `d9c89c7`. Compared: `crates/gotoes-bench/src/{run,append,live,quote,stats,targets,options,main}.rs` with `bench/go/{main,append,live,quote,stats,targets}.go`, `bench/run`, `bench/summarise`, and the library code each harness calls (Go `memorystore`, `postgresstore`, `sse`, `internal/eventserver`, `internal/eventclient`, `internal/registry`; Rust `gotoes-memorystore`, `gotoes-postgres`, `gotoes-server`, `gotoes-client`, `gotoes`). The report's tables were regenerated with `bench/summarise docs/measurements/2026-12-10-latency.jsonl` and are identical to the report's. `cd bench/go && go test ./...` and `go vet ./...` pass. The workspace suite was not run, as instructed.

## Cases

| Case | Store | Transport | Status | Notes |
|---|---|---|---|---|
| append-1 | memory | embedded | same | Same payload, keys, numbering (`call*size`), 100 + 2000 calls, clock around the call only, payload encoded inside the call on both sides. |
| append-10 | memory | embedded | same | Rust `EventBatch` keeps typed payloads (`ErasedPayload::Typed`) and encodes them in the call, as Go does. |
| append-100 | memory | embedded | same | As append-10. |
| append-1 | memory | http | same, differences stated | Encoding in the call stated. The Rust client also makes the event's id (`prepare_one`), Go's server makes it; both inside the span; part of "Go has no server of the protocol". |
| append-10, append-100 | memory | http | Go n/a, stated | `eventclient.AddEventBatch` returns `ErrNotSupported`. |
| live-1, live-10, live-10-last | memory | embedded | **finding F1, F2** | Start from now fixed at the query on both (Go `createFromNowLiveStream`, Rust `LiveRead` made in `query`); filter, pause, counts, span and checks match. But Go decodes every delivered payload and the Rust appender runs off the worker pool; neither is stated. |
| live-1, live-10, live-10-last | memory | http | same, differences stated | Go: `sse` handler sends headers after `QueryEventsWithError`, so the open report follows the store's start; Rust: client completes on the start frame, which the server sends after its live query. Grant with owner `default`, authorisation layer, frame-read without decode: stated. |
| live-1, live-10, live-10-last | memory | http-longpoll | Go only, stated | `SinceSequence` 0 for `FromNow`, open reported at once, failures written as lines: stated. |
| append-1/10/100 | postgres | embedded | same | Both stores built by their default constructors on a new table with the schema applied, started; same socket, user, `dbname`, 5 s connect deadline. Pools at library defaults (`database/sql` unlimited, deadpool 2 x CPUs); calls are sequential so one connection serves them. |
| append-1 | postgres | http | same, differences stated | As memory http. |
| append-10, append-100 | postgres | http | Go n/a, stated | |
| live-1, live-10, live-10-last | postgres | embedded | **finding F1, F2** | Go's live streams decode each buffered row through `registry.DecodeCopy` into `QuoteReceived`; Rust yields the stored JSON. |
| live-1, live-10, live-10-last | postgres | http | same, differences stated | Go's HTTP store uses `eventserver.NewFlexibleTypeRegistry`, so no struct decode on that path. |
| live-1, live-10, live-10-last | postgres | http-longpoll | Go only, stated | |
| statistics | all | all | same | Nearest rank `ceil(p*n/100)` both; median, p90, p99, max; `live-10-last` is each event's max over streams on both; signed samples on both. |
| run order | all | all | same, stated in part | memory then postgres; embedded then http; append-1, 10, 100, live-1, live-10. Go adds http-longpoll after http in each store; the report names it as a transport but its Method sentence lists only embedded then HTTP. Each case has a new store, so the extra cases do not change the others. Accepted. |
| Go harness tests | - | - | **finding F3** (minor) | See below. |

## Findings

**F1. Embedded live delivery: Go decodes each payload, Rust does not. Not stated.** The Go harness builds its embedded stores with a `TypeRegistry` holding `QuoteReceived` (`main.go` `runCase`). `memorystore` hands every delivered event out through `registry.DecodeCopy` (`memorystore/delivery.go` `delivered`, called from `live_stream.go` `deliver`), which copies the bytes and runs `json.Unmarshal` into `QuoteReceived`; `postgresstore`'s live streams do the same for each buffered row (`internal/registry/decode_stored.go`). That happens inside the timed span (from the append's return to `Next`'s return), once per stream. Rust's stores yield `StreamEvent` with `Event<Box<RawValue>>`, a clone of the stored JSON with no decode (`gotoes-memorystore/src/live.rs` `poll_next`: `event.clone()`). The report's "What differs" paragraph states the decode difference only for HTTP (and in the other direction). The embedded live figures for both stores therefore include a struct decode on the Go side and not on the Rust side, which favours Rust. It does not reverse the memory-store shortfall, but it makes the measured gap smaller than the like-for-like gap, and the PostgreSQL embedded "Rust is faster at the median" is partly this. The report must state it, or the Go harness's embedded stores should deliver without decoding (for example the flexible registry it already uses for HTTP), so that both sides measure the same work.

**F2. The Rust harness appends from outside the Tokio worker pool. Not stated.** `main.rs` is `#[tokio::main]` and awaits `run::run_all` directly, so the whole measuring loop (`measure_live`, `deliver`, the `add_event` call) runs inside `Runtime::block_on` on the main thread, which is not one of the 4 workers; the readers are `tokio::spawn`ed onto the workers. Every append's wake of a reader is therefore a wake from a non-worker thread through the injection queue, needing a worker to be unparked. In Go the main goroutine is an ordinary goroutine on a P, and a reader it readies goes to that P's `runnext`. The report's shortfall 1 attributes about half of the embedded memory live gap to "the cross-thread wake of a parked worker, which Go's scheduler avoids" and calls it "the harness's runtime choice", but neither "Method" nor "What differs" says that the Rust appender sits outside the worker pool, and the `TOKIO_WORKER_THREADS=1` check did not remove that (the main thread still wakes the one worker). This bears on the only case the report calls slower beyond the noise. The report must state it, or the harness should run the measuring loop as a spawned task (inside a worker) and the shortfall be re-measured.

**F3. The Go harness's tests are a subset of the Rust tests they say they repeat.** `harness_test.go` says "The same cases as crates/gotoes-bench's stats and quote tests". Matched: a hundred samples out of order (all five figures); ranks rounded up for n = 7 and n = 11; negative samples (median, p90, p99); signed time forwards and backwards; quote 4's JSON text; prices of 0, 1, 135, 136, 5001; quote 12's keys; batch(20, 10) length. Not in Go: no-samples is checked only as `ok == false` (same as Rust's `None`, fine); the one-sample case; the n = 200 case; Count and Max of the negative-samples case; carriers in turn for 0..3; `nanos` (Go has no counterpart function, so not applicable); signed time of equal instants; batch(0, 100) and batch(5, 0); quote 12's absent owner and id. Go checks the first id of batch(20, 10), which Rust does not. The differences cannot hide a mismatch in what is measured (the summaries are also identical in code), but the comment claims more than the file holds: either add the missing cases or say "a subset".

## Accepted, and stated in the report

- HTTP append: Go encodes the payload inside the timed call to match Rust's client (`rawParams` in `overHTTP.single`).
- HTTP live: Go's arrival is when its own reader reads the blank line ending a frame, without decoding; Rust's is when the client yields a decoded event.
- HTTP live: Go goes through the `sse` handler with its authorisation layer and a grant of owner `default`, namespace `quotes`, `FromNow`, heartbeat 15 s; Rust through `gotoes-server`'s routes with defaults and no authorisation, as `gotoes-dev-server` serves them.
- Go has no HTTP batch append and no SSE client; long poll measured separately, started after 0, reported open at once, failures recorded as lines.
- Go reaches its stores over its own `/events` API, not the protocol's `/v1/events`.

## Observations (no effect on the span measured)

- The pause before each live append: Go `time.Sleep(2ms)`; Rust `tokio::time::sleep(2ms)`, which Tokio's millisecond timer rounds up, so 2 to 3 ms. Outside the span; the report says "2 ms".
- Arrival channels: Go buffered (65536), Rust unbounded; both take the time before sending.
- Stores are closed after each case except Rust's memory store, which is dropped; after the span.
