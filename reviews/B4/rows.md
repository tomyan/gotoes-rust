Commit: c0cdfe3f43c926db887061e9688a8cad7982abb9
Verdict: fail

Rows-first review (founder decision 24) of slice B4's proposed rows: `MAPPING.md`, area S, "Reads by sequence, the wait and health (slice B4)" (lines 425-436 at this commit), and the edit to slice B1's `Server` row (line 403). Read with `TIDY.md`, "2026-12-05, slice B4", the existing `crates/gotoes-server` (`server.rs`, `routes/`), and Go at `d9c89c7` (`/home/user/gotoes`). No code is built, so `scripts/check full` was not run: the commit changes only `MAPPING.md` and `TIDY.md`. `PROTOCOL.md` is not in this repository; section 9 was read as the task quotes it.

## Findings

### 1. The `HealthReporter` bound shuts out one of the two Rust stores, and the row states the cost wrongly (items 3, 4, 5, 7)

`MAPPING.md:430` (and the edit at `MAPPING.md:403`) bounds every method of `Server<S>` by `S: gotoes::EventStore + gotoes::HealthReporter`. Its notes say the store reports its health "as each Go store does", and that "a store that has no health to report implements `HealthReporter` for itself (or a wrapper does) with a constant `ok`".

- There are two `EventStore` implementations in the workspace: `gotoes_memorystore::MemoryStore` (`crates/gotoes-memorystore/src/traits.rs`) and `gotoes_client::Client` (`crates/gotoes-client/src/store.rs`). `Client` does not implement `HealthReporter`: it has an inherent async `Client::health() -> Result<HealthResponse, Error>` (`crates/gotoes-client/src/read.rs:72`). After this row a `Server<Client>`, which B1's row allows, cannot be built.
- An application cannot add the impl. `HealthReporter` and `Client` are both foreign to it (orphan rule). The "wrapper" the row offers is a newtype that forwards all of `EventStore`: both associated types and all six methods. That is not the small cost the row and `TIDY.md` B4 item 1 describe.
- "Each Go store" is not true of Go's own remote store. `internal/eventclient.Client` implements the `EventStore` methods (`internal/eventclient/client.go:47-164`) and has no `Health`. Only `memorystore` and `postgresstore` implement `HealthReporter`.
- A store with no health of its own that reports a constant `ok` is a defaulted answer (item 5). The health route would then tell a load balancer `ok` for a state it does not know.

`TIDY.md` B4 item 1 puts the bound to the founder but does not mention any of these points. Either the row and item 1 state them (the client store excluded; the orphan rule; the forwarding newtype), or the row takes another shape. The founder needs them to decide item 1.

### 2. The `{seq}` route's refusal rule does not hold for every segment it names (item 7)

`MAPPING.md:432` says "a path segment that is not such an integer ... is 400 `invalid_request`". `into_router` (`crates/gotoes-server/src/server.rs`) registers the static paths `/v1/events/batch`, `/v1/events/query` and `/v1/events/stream`. `axum`'s router matches a static segment before `{seq}`.

- `GET /v1/events/batch` and `GET /v1/events/query` reach those static routes and get `method_not_allowed_fallback`, which is 404 `not_found`, not 400.
- `GET /v1/events/wait` (no sequence) matches `{seq}` = `wait` and is 400.

The row should state which segments are excluded, or the rule should be stated with them excluded. Otherwise the tests the row promises ("each refusal of `{seq}`") test a rule that is false for those paths.

### 3. Decision 33 is not addressed for the path and query integers (item 2)

`PLAN.md` decision 33 says "`7.0`, `1e0` and `-0` are refused wherever the protocol carries an integer". `{seq}` and `timeout_ms` are integers the protocol carries. The rows read both with `i64`'s `FromStr`, which reads `-0` as 0 and `+0` as 0. So:

- `GET /v1/events/-0` is 404 `event_not_found` with `sequence` 0;
- `GET /v1/events/wait/-0` is 400 (as a sequence below 1);
- `timeout_ms=-0` is accepted as 0.

There is a precedent for reading text this way: slice B3 reads `Last-Event-ID` through `Seq::from_str`, the same reading (`MAPPING.md:70`, `crates/gotoes-server/src/resume.rs:84`). Even so, the row has to say whether decision 33 reaches a path segment or a query parameter. Neither row nor `TIDY.md` B4 does. That is a choice where the protocol and the decisions leave the point open, and it is not the port's to settle silently.

### 4. Two unrecorded choices on `timeout_ms` (item 2)

`MAPPING.md:433` refuses "a value that is not such an integer". Two cases follow from that wording, and neither is in `TIDY.md` B4 item 5, which lists only "given twice" and "below 0":

- `timeout_ms=` (empty) is 400. Go's prototype takes the default for an empty value (`internal/eventserver/server.go:334`, `if timeoutStr := r.URL.Query().Get("timeout"); timeoutStr != ""`). The row cites that prototype for behaviour.
- A value above `i64::MAX` is 400. Section 9 says "a server must cap it", and `wait_timeout` would cap any value that fits.

Each is a choice where section 9 is silent. Record them in `TIDY.md`, or change the rule.

### 5. `TIDY.md` B4 item 4 drops the row's caveat (item 7)

`TIDY.md` B4 item 4 says "both Go stores answer `ErrEventNotFound` for it", and calls section 9's 404 rule "which holds". Go's PostgreSQL store answers `ErrEventNotFound` for sequence 0 only once its primary is reachable and the query succeeds. With no primary, `GetEventBySeq` returns `primaryReadEndpoint`'s error first, wrapping `ErrPrimaryUnavailable` (`postgresstore/store.go:156-160`). Any other failure is a wrapped error (`store.go:176-178`). The row (`MAPPING.md:432`) says "once its primary is reachable"; item 4 should say the same.

Because the route answers 404 without asking the store, a sequence below 1 answers 404 where Go's PostgreSQL store, without a primary, answers `primary_unavailable`. That is a difference from Go, and the item should record it as one.

### 6. The bound is put on methods that do not use it (item 4)

`MAPPING.md:430` puts `S: EventStore + HealthReporter` on all six methods: `new`, `with_limits`, `with_stream_settings`, `limits`, `stream_settings` and `into_router`. Only `into_router` (through the handlers) needs either trait. `limits` and `stream_settings` read only `Shared`'s fields, and `Clone` and `Debug` already keep no bound, as the row says. Widening the bound on the accessors and builders makes `Server<S>` harder to name in generic code for no gain. Bound `into_router` (or a separate `impl` block holding it) and leave the rest unbounded, or state in the row why the builders must refuse such a store.

## Checked and found consistent

- Go citations: `memorystore/store.go:131-148` (`GetEventBySeq`, `ErrEventNotFound` for any missing sequence, 0 included) and `:151-161` (`WaitForSequence`, `nil` for any `seq <= nextSeq-1`, 0 and below included). `postgresstore/wait_for_sequence.go`: the 5 s deadline, with an untyped error. `internal/eventserver/server.go:324-351` and `server_test.go:231-252`: 500 with `sequence 999999 not yet available`. `errors.go:128-130`: `event with sequence %d not found`. The Rust memory store's `SequenceNotAvailable` text matches Go's, and its kind is `Other`, which B1's error body answers `internal`.
- The test names cited exist at `d9c89c7`: the three `TestGetEventBySeq_*` in `memorystore/get_by_seq_test.go`, `TestServer_WaitForSequence`, `TestServer_WaitForSequence_Timeout`, `TestClient_WaitForSequence`, and `memorystore/health_test.go`.
- `gotoes_protocol::wait_timeout`, `DEFAULT_WAIT_TIMEOUT` and `RequestLimits::max_wait_timeout` exist as the row uses them. The claim that Tokio's `timeout` polls the inner future before it reads the clock is correct.
- `HealthState` is closed (`Ok`, `Degraded`, `Failed`), so the 200/503 mapping is total. `HealthResponse::from(&Health)` exists.
- `TIDY.md` B4 items 2, 3 and 6 describe Go accurately. Items 2 and 3 are correctly put to the founder. The wait route's answer for a sequence below 1 (400) differs from both Go stores and needs the founder's decision before it is built.
- The snapshot-append row (`MAPPING.md:435`) restates K2's row (`MAPPING.md:910`) without changing it.
