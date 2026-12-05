Commit: 9d4c2c29827f489803ccbee2dbcfda4696181a9e
Verdict: pass

Confirm pass of the cold review of slice B3. The first pass was at `f857f8f` (fail, four findings). The fixes are in `268f532`. `9d4c2c2` also merges `origin/main` (`c4c2ae5`, a factory change outside the slice). Read: `git diff f857f8f 9d4c2c2 -- crates MAPPING.md TIDY.md`, and the slice again where needed (`git diff fab17f6 9d4c2c2`), against Go `d9c89c7`. `scripts/check full` (CARGO_BUILD_JOBS=4) at `9d4c2c2` exited 0.

## Earlier findings

1. `HEAD /v1/events/stream`: fixed. `crates/gotoes-server/src/server.rs:114` now routes `get(stream::<S>).head(not_found)`. The decision to answer every method other than `GET`, `HEAD` included, with 404 `not_found` instead of Go's 405 (`sse/handler.go:27-30`) is recorded for the lead as `TIDY.md` B3 item 14. The slice has no test for `HEAD`. A probe test on a copy of the commit (`HEAD /v1/events/stream?query=%7B%7D` through the router) got 404, and the store saw no query.
2. A `Duration::MAX` heartbeat or maximum duration panicked: fixed. `routes/stream.rs:184-189` (`LONGEST_WAIT`, `after`) and `frames.rs:66-67` limit both timers to 30 years, and `heartbeat_ms` (`stream.rs:193`) uses the same limit. So the `GoToES-Heartbeat-Ms` header gives the interval the route actually uses. The decision is recorded for the lead as `TIDY.md` B3 item 15. The doc's claim that `tokio` caps a sleep at 30 years is true: see `safe_delay`, `tokio-1.54.1/src/time/mod.rs:87-91`. The new test `timing_tests.rs` `given_the_longest_durations_then_a_stream_is_served` covers both settings.
3. The `query` parameter was not read as `url.ParseQuery` reads it: fixed. `parameter.rs:35` now unescapes every name and every value, so a malformed escape in any parameter is refused. This matches Go's `parseQuery` (`net/url/url.go:970-999`), which checks `;` in the whole parameter before splitting it at `=`, as `parameter.rs:26` does. The doc (`parameter.rs:11-22`), the route row and `TIDY.md` B3 item 3 now say the same. New cases in `request_tests.rs:164-168` cover it.
4. The dependencies row did not match `Cargo.toml`: fixed. The row now lists, for development, `tokio`'s `net` and `test-util`. These are the features B3 adds to `[dev-dependencies]`. `macros`, `rt` and `time` were already there at `fab17f6`.

## New in the fixes

No findings.

- `frames.rs:101`: the body now ends when `Instant::now() >= closes_at` as well as when the timer fires. The field's doc (`frames.rs:38-44`) gives the reason, a store stream that is always ready, and `timing_tests.rs` tests that case with the `Paced` store. This is not test-only behaviour: it holds on the real clock as well.
- The tests that use `tokio`'s `test-util` paused clock are in `timing_tests.rs`. `test-util` is a development dependency only, and no library code uses it.
- The other row change, `sse.Config[C]`'s `Store` and `MarshalData` and the `config_test.go` cases, is a note on a row that stays "not yet mapped". It adds no public item.
- No new public item. No new `#[expect]` or `#[allow]`.

## Notes (not findings)

5. Unchanged from the first pass: `frames.rs` `error_frame` uses `serde_json::to_vec(body).unwrap_or_default()`, which cannot fail for `ErrorBody`.
