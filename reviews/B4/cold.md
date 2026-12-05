Commit: 1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646
Verdict: fail

Cold review of slice B4 (`GET /v1/events/{seq}`, `GET /v1/events/wait/{seq}`, `GET /v1/health`), diff `9eca694..1cc2a8d`, against Go `d9c89c7` (`/home/user/gotoes`), `MAPPING.md` area S "Reads by sequence, the wait and health (slice B4)", B1's Server row, and `TIDY.md` "2026-12-05, slice B4".

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at this commit exited 0 ("full gate passed").

## Findings

### 1. A store error that is ready once the time limit has passed is answered 500, where Go answers 408 (behaviour differs from Go; not recorded)

`crates/gotoes-server/src/routes/read.rs:81-82`:

    match tokio::time::timeout(limit, shared.store.wait_for_sequence(seq)).await {
        Ok(waited) => waited.map_err(|error| store_error_body(&error, Request::Single)),

Go's prototype, which the `MAPPING.md` row names as the reference for the 408 and the 500 (`internal/eventserver/server.go:340-347`), decides by the deadline and not by which future finished first:

    err = s.store.WaitForSequence(ctx, seq)
    if err != nil {
        if ctx.Err() == context.DeadlineExceeded {
            w.WriteHeader(http.StatusRequestTimeout)

So in Go, a store error that comes back after the deadline has passed is 408. Tokio's `timeout` polls the inner future before it checks the timer, so in Rust that same error is answered by its kind, 500 `internal` for the memory store. The plainest case is `timeout_ms=0` for a sequence the memory store has not assigned:
- Go: `GET /events/wait/999999?timeout=0s` gives a context that has already expired. `memorystore/store.go:151-161` ignores the context and returns `sequence 999999 not yet available`. `ctx.Err()` is `DeadlineExceeded`, so the answer is 408.
- Rust: `GET /v1/events/wait/999999?timeout_ms=0` gets 500 `internal`. This is the path `wait_tests.rs` `given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal` covers with 100 ms; with 0 the inner future is still polled first and returns `Err` at once.

The same happens for any store whose error is ready on the poll after the deadline. Section 9 says 408 "when `timeout_ms` passes first". With 0 the time has passed before the store answers, so the protocol wording points to Go's answer too.

The `MAPPING.md` row (line 433) says `timeout_ms=0` "checks once and answers", and `TIDY.md` B4 item 3 covers only a store's own deadline. Neither records this difference from the prototype, and no test pins either answer for a store error at limit 0. Either match Go (after a store error, answer 408 when the limit has elapsed, for example when `limit` is zero), or record the difference as a `TIDY.md` item for the founder with both choices.

### 2. `TIDY.md` B4 item 5 misstates what Go's prototype does with a negative timeout (minor; truth of a statement)

`TIDY.md:751` says a value below 0 is "refused with 400 `invalid_request`, as slice B3 refuses a second `query`". It names Go only for the repeated parameter. Go's prototype accepts a negative timeout: `time.ParseDuration("-1s")` succeeds (`server.go:333-338`), and the expired context then gives 204 or 408 (finding 1). The refusal is therefore a choice that differs from Go, not one Go is silent on. The item should say so, so that the lead decides with the Go behaviour in view.

### 3. The doc comment of `event` overstates the Go stores' answer for a sequence below 1 (minor; truth of a statement)

`crates/gotoes-server/src/routes/read.rs:25-27` says a sequence below 1 is not found "as both Go stores answer it". `postgresstore/store.go:157-160` answers first with an error wrapping `ErrPrimaryUnavailable` when no primary is reachable. `TIDY.md` B4 item 4 and the `MAPPING.md` row both state this exception; the doc comment does not. It should say "as both Go stores answer it when they can be read" or point to the TIDY item.

### 4. The health tests name a Go test whose three states they do not cover (minor)

`crates/gotoes-server/src/routes/health_tests.rs:49-51` and `crates/gotoes-server/tests/reads/health.rs:11-13` name `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose`. Both read the health of one store in one state, with no `start` and no `close`. The full port is `crates/gotoes-memorystore/src/lifecycle/tests.rs:315`. The comments should say they port only the reading of `ok` with no reasons through the route. The `MAPPING.md` row makes only that claim.

## Checked and found as stated

- Public surface: the only change is the split `impl<S: EventStore + HealthReporter + 'static>` block for `into_router` (`server.rs:99`, `public-surface.txt`). It matches the approved B4 row and B1's amended row. `new`, `with_limits`, `limits`, `with_stream_settings` and `stream_settings` keep `S: EventStore + 'static`; `tests/public_api_routes.rs` builds a `Server` over a `Client`. No other new public item. Idiom: the bound sits where it is used, and `TIDY.md` B4 item 1 puts the alternatives to the founder.
- `GET /v1/events/{seq}`: integer reading (`i64::from_str`, `-0` refused); below 1 gives 404 `event_not_found` with the sequence and Go's text (`errors.go:128`); a store error goes through B2's `store_error_body`; above `MAX_SEQUENCE` gives 500; `Content-Type: application/json`. Static paths take priority over `{seq}`, and `HEAD` and other methods give 404 `not_found`; tests cover each.
- Wait: `wait_timeout(requested, max_wait_timeout)`, with the default `DEFAULT_WAIT_TIMEOUT`, empty treated as the default, positive overflow read as the cap, and a repeated parameter, `;` or a bad escape refused. `ErrorKind::WaitTimeout` is 408 (`gotoes-protocol/src/error_body/kind.rs:180`). The paused-clock tests measure the limit exactly. The client side (`gotoes-client/src/read.rs:50-59`) sends `timeout_ms` as an `i64` and expects 204, which the route answers.
- Health: `HealthResponse::from(&health)` gives `reasons` `[]` when empty; 200 for `ok` and `degraded`, 503 for `failed`; the request is not read. `HealthState` is exhaustive in `gotoes`, so the `match` is total.
- Snapshot append end to end through `Client` over the routes (`tests/reads/snapshot.rs`): the summary is appended at 4 from the queried quotes, and the builder's error appends nothing.
- No `#[allow]` or `#[expect]` added. The `parameter` module moved from `stream/` to `routes/`, and B3's refusal text for a missing `query` is unchanged.
