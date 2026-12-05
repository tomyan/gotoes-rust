Commit: f857f8f21ab929dbbf2bba607e5b795b7106b2a5
Verdict: fail

Cold review of slice B3, `git diff fab17f6 f857f8f`, against Go `d9c89c7` (`sse/handler.go`, `sse/query_options.go`, `sse/protocol.go`, the handler tests) and the approved rows of `MAPPING.md` Area S, "The live stream route (slice B3)", the changed `sse.NewHandler` row and the "§8 event object" row. `scripts/check full` (CARGO_BUILD_JOBS=4) exited 0.

Findings 1 to 3 were checked by running extra tests on a copy of the commit (`git archive f857f8f`) in a scratch directory. The repository was not changed apart from this file.

## Findings

1. **`HEAD /v1/events/stream` runs the stream route and answers 200.** `crates/gotoes-server/src/server.rs`, `into_router`: `.route("/v1/events/stream", get(stream::<S>))`. `axum`'s `get` also serves `HEAD`. A `HEAD` request with `?query={}` gets 200, and the store gets a live query: one recorded query in a probe test that uses the slice's `Spy`. The historical reads of `start.rs` also run for a start that is not a sequence. Go answers every method but `GET` with 405 and `Allow: GET`, before it reads anything (`sse/handler.go:27-30`). The slice answers the other methods with 404 `not_found` (`request_tests.rs:264`, `method_not_allowed_fallback(not_found)`), but not `HEAD`. No row or `TIDY.md` B3 item says how `HEAD` is answered. So this differs from Go and from the slice's own rule for other methods, and the route decides it without a row. Each `HEAD` also opens a store subscription and makes the reads before the 200, for a response with no body.

2. **A long `max_connection_duration` or `heartbeat` makes every stream request panic.** `crates/gotoes-server/src/routes/stream.rs:56`: `Instant::now() + shared.stream.max_connection_duration.get()`. `crates/gotoes-server/src/routes/stream/frames.rs:61`: `tokio::time::interval_at(Instant::now() + interval, interval)`. `tokio::time::Instant`'s `Add` panics on overflow ("overflow when adding duration to instant", `tokio-1.54.1/src/time/instant.rs:161`). `NonZeroDuration` accepts any duration that is not zero, `Duration::MAX` among them, and `StreamSettings::with_max_connection_duration` and `with_heartbeat` take one. A probe test with either setting at `Duration::MAX` panicked inside the handler, once for each. With the heartbeat, the panic comes after the store's live query has been made (`Frames::new` runs after `open`'s reads). Go takes any `time.Duration` here: `context.WithTimeout` (`sse/handler.go:60`) and `time.NewTicker` (`sse/handler.go:90`) do not overflow. The settings' rows give no upper bound, so a value the public API accepts becomes a panic per request. `heartbeat_ms` (`stream.rs:186`) has the same gap: `u64::try_from(millis).unwrap_or(u64::MAX)` writes a header value that is not the interval. That code is reached only after `Frames::new`, which panics first.

3. **The `query` parameter is not read as Go's `url.ParseQuery` reads it, though the row, `TIDY.md` B3 item 3 and the code's documentation say it is.** `crates/gotoes-server/src/routes/stream/parameter.rs:33-40` unescapes the name of each parameter, but the value only of `query`. So `?query=%7B%7D&x=%zz` is accepted: a probe test got 200. Go's `parseQuery` (`net/url/url.go:970-999`) unescapes every key and every value and returns an error for any malformed escape. The function's doc at `parameter.rs:19-21` says "`invalid_request` when a parameter holds `;` or an escape that is not `%` and two hexadecimal digits, as Go's `ParseQuery` refuses them". The route row says "read from the URL's query string as Go's `url.ParseQuery` reads it (... a malformed escape is refused)". `TIDY.md` B3 item 3 says the same. Either the route refuses a malformed escape in any parameter, or the row, the TIDY item and the doc say that only `query` and the names are checked.

4. **The dependencies row does not match `Cargo.toml`.** The row (`MAPPING.md`, Area S, B3, "dependencies") lists, for development, "`tokio`'s `net` and `rt-multi-thread`". `crates/gotoes-server/Cargo.toml` `[dev-dependencies]` has `tokio` with `macros`, `net`, `rt` and `time`, and no `rt-multi-thread`. No test of the crate uses a multi-threaded runtime: a search for `multi_thread` and `rt-multi` finds nothing. The row states something the code does not do.

## Notes (not findings)

5. `frames.rs:181` (`error_frame`): `serde_json::to_vec(body).unwrap_or_default()` would write `data: ` with nothing after it if `ErrorBody` failed to serialise. `ErrorBody`'s hand-written `Serialize` writes only strings and integers, so this cannot happen in practice. B1's `json_response` (`error_body.rs:90`) does the same. Recorded here only.

## Checked and found as the rows say

- `Last-Event-ID` is read before the query parameter (`sse/handler.go:45` comes before the query). An empty value counts as no header. When the header is given twice, the first value is used, as Go's `Header.Get` does. A negative value or one that is not a number gets 400 `invalid Last-Event-ID`.
- `without_start` clears the same fields as Go's `resumeAfter` (`sse/query_options.go:40-48`). `to_sequence` and the filters are kept.
- The headers `Content-Type`, `Cache-Control` and `X-Accel-Buffering` match `prepareResponse` (`sse/handler.go:131-136`). `Connection` is left out, as `TIDY.md` B3 item 12 records.
- The heartbeat uses `MissedTickBehavior::Skip`. This matches Go's `time.Ticker`, which drops missed ticks.
- Before the 200, a store error is answered by B1's mapping, and a timeout is answered 500. After the 200, every store error, the first item included, is sent as a `gotoes.error` frame. These match `TIDY.md` B3 items 4 and 13.
- `gotoes.stream_end` is sent at `to_sequence`, and right after the start frame for a start at or after it, as `TIDY.md` B3 item 9 says. A schema type that holds a line break, or a sequence above `MAX_SEQUENCE`, is sent as an `internal` error frame.
- The public items `Server::with_stream_settings` and `Server::stream_settings`, and `Server`'s `Debug`, match the approved row and `public-surface.txt`. No new `#[expect]` or `#[allow]`.
- Each test that names a Go test exists in Go at `d9c89c7` under that name.
