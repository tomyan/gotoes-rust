Commit: 79113bfaef2920f29140e14ba36aef7285c44d5b
Verdict: pass

## Re-confirm at 79113bf

Since `9d4c2c2`: `ea66485` (docs, `TIDY.md` B3 item 16), `3931742` (merge of `origin/main` at `810a76f`, slice D1 and decision 50) and `79113bf` (`test:`). Read: `git diff 9d4c2c2 79113bf -- crates/gotoes-server MAPPING.md TIDY.md`. `scripts/check full` (CARGO_BUILD_JOBS=4) at `79113bf` exited 0.

- `crates/gotoes-server`: the only change is 56 added lines in `src/routes/stream/request_tests.rs`. No library code, public item, `#[expect]` or `#[allow]` changed.
- `MAPPING.md`: additions only, at the end (D1's rows). No B3 row changed.
- `TIDY.md`: the B3 section's items 1 to 15 are unchanged. Item 16 (from `ea66485`) is added after them, and D1's section follows. Outside B3, entry 14 of an earlier section is marked decided (decision 50).
- The new tests say true things:
  - `given_head_or_put_on_the_stream_path_then_it_is_not_found_before_any_query`: 404 and no query for `HEAD` and `PUT`. This matches `server.rs`'s `.head(not_found)` and the recorded difference from Go's 405 (`TIDY.md` B3 item 14). It catches adversary survivor 1.
  - `given_every_start_selector_and_a_last_event_id_then_each_is_replaced`: all six start fields, with `latest_n` above `u32::MAX`, plus `Last-Event-ID: 1` give 200, `id: 1` and one query at `Start::AfterSeq(1)`. Go's `resumeAfter` (`sse/query_options.go:40-48`) clears the same five selectors and `LatestN`. It covers survivors 4 and 5.
  - `given_an_escaped_semicolon_in_the_query_then_it_is_part_of_the_value`: `%3B` gives 200 and namespace `a;b`. Go's `parseQuery` checks for `;` before it unescapes. It covers survivor 2.
- Note (not a finding): `TIDY.md` B3 item 16 still lists survivors 1, 2, 4 and 5 as open, though `79113bf` adds tests for them. Survivors 3 and 6 have no tests yet. Item 16 names `9d4c2c2`, and what it says was true there. Whoever tidies next can mark the four as covered.

## Confirm pass at 9d4c2c2 (kept)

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
