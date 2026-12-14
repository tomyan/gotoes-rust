Commit: de2088a188c5719da3d437135be0cffc48c54ee6
Verdict: pass

Second confirm fidelity review of slice H4, "Shutdown that closes streams and
the store in order" (`PLAN.md` phase H).

- `git rev-parse HEAD` is `de2088a188c5719da3d437135be0cffc48c54ee6`.
- This round reviews the diff `269a6e3..de2088a`: commits `b5ab345` and
  `2476a47`, which change only `reviews/`, and `de2088a`.
- Base of the slice: `c0d7a1d03666970e8b5a8fe83b2518972a658ef7`.
- Go checkout: `d9c89c7`.
- I did not run the suite or `scripts/check`, as instructed: this review is
  by reading and search only.

## Go tests and their status

Unchanged since rounds 1 and 2. At `d9c89c7`, Go has no server binary, no
signal handling and no shutdown code: no `os/signal`, `SIGINT`/`SIGTERM`,
`ListenAndServe`, `http.Server{}` or `.Shutdown(`. Its examples only `defer
store.Close()`.

| Go test | Status |
|---|---|
| (none at `d9c89c7` covers shutdown, signal handling or ending streams and waits at shutdown) | not applicable: `MAPPING.md` "### Shutdown (slice H4)", both rows "none (`PLAN.md` phase H)"; `TIDY.md` "2026-12-14, slice H4" |
| `sse/handler_stream_test.go` `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` (related: the basis for `CloseReason::RequestCancelled`, `sse/handler.go:154-162`) | ported in an earlier slice and unchanged: `crates/gotoes-server/src/routes/stream/frames_tests.rs:253` |
| `sse/handler_hardening_test.go` `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` (related) | ported in an earlier slice and unchanged: `crates/gotoes-server/src/routes/stream/hardening_tests.rs:255` |

Nothing is missing or weakened.

## Rust tests changed since 269a6e3

`git diff --numstat 269a6e3 de2088a -- '*tests*' '*/tests/*'` lists two
files.

`crates/gotoes-dev-server/src/tests.rs` (+50 −0) only adds code.

`crates/gotoes-server/src/routes/shutdown_tests.rs` (+117 −3). The three
removed lines are these:

- The `use` line of `authorised_support_tests` now also imports `Bearer`
  and `Denied`.
- `open_stream` now calls the new helper `open_as(router, STREAM, None)`.
  It builds the same `GET` of `STREAM` with no header, so it checks the
  same thing.
- In `given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails`,
  the server is now built `.with_observer(...)`. The test keeps its earlier
  assertions and adds one on the observations, so it checks more.

No test was removed, skipped or loosened. The tests in
`crates/gotoes-dev-server/tests/` and `crates/gotoes-server/tests/`, and
the PostgreSQL test, are unchanged since 269a6e3.

## New assertions, checked against the records

| Rust test | What it checks | Supported by |
|---|---|---|
| `given_a_stream_not_yet_open_..._its_body_fails` (added assertion) | the observer is told `ConnectionOpened`, then `ConnectionClosed` with `RequestCancelled`, for a stream whose store had not opened its live query | `MAPPING.md` row 1: "told `ConnectionOpened` (for one not yet open ...) and then `ConnectionClosed` with `CloseReason::RequestCancelled`"; Go `sse/handler.go:154-162` |
| `given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401` | 401 for a wait whose caller is still being resolved at the shutdown | `MAPPING.md` row 1: "its caller is resolved and its request read first, as before" |
| `given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403` | 403 for a stream whose read scope is still being resolved at the shutdown | `MAPPING.md` row 1: "its read scope resolved first, so a 401, 400 or 403 still answers it"; `TIDY.md` item 3 (b) |
| `given_streams_ended_when_a_stream_with_a_refused_request_arrives_then_it_is_400` | 400 for a stream that arrives after the shutdown with a query that is not JSON, and with no query | `MAPPING.md` row 1 (as above: "400"); both refusals were already the route's behaviour before H4 |
| `given_streams_and_waits_ended_twice_then_a_stream_and_a_wait_are_still_ended` | after a second call, a stream still gets 200 and then its body fails, and a wait still gets 408 `wait_timeout` | `MAPPING.md` row 1: "A second call does nothing more" |
| `given_each_way_serving_ends_then_the_serving_result_is_as_the_row_says` (`crates/gotoes-dev-server/src/tests.rs`) | `InTime` and `AtDeadline` give `Ok`; `Failed` gives its message as the error | `MAPPING.md` row 2 (status 1 for a serve future that returns before a signal); `TIDY.md` item 3 (i): "0 after a signal, whether or not the deadline passed" |
| `given_the_binary_then_its_deadlines_are_15_s_and_5_s` | `REQUESTS_DEADLINE` is `StreamSettings::DEFAULT_WRITE_TIMEOUT` and 15 s; `RUNTIME_DEADLINE` is 5 s | `MAPPING.md` row 2, steps 2 and 3, and its paragraph on where the 15 s comes from; `TIDY.md` item 3 (f) |
| `given_a_route_still_holding_the_store_then_close_after_drops_it_and_closes_the_store` | see below | see below |

The last test checks three things:

- the runtime's shutdown drops a task that still holds the store, so the
  strong count is 1;
- the result is `Ok`;
- the store is closed.

It is supported by `MAPPING.md` row 2, steps 3 and 4, and `TIDY.md` items
3 (g) and (h). To show that the store is closed, the test checks that
`MemoryStore::start` then returns `StartError::Closed`. That is existing
memory-store behaviour, already tested in
`crates/gotoes-memorystore/src/lifecycle/tests.rs:249` and `:357`.

The changes to `main.rs` only move code: `close_after` and `serving_result`
are factored out of `main` and `serve`, and `serve` now takes its deadline
as an argument. The steps, deadlines and exit statuses are unchanged.

## Round-2 notes, now in the records

- **The second signal's line on standard error.** `MAPPING.md` row 2 now
  says the binary exits "with status 1, writing `gotoes-dev-server: a
  second signal: exiting at once`". This is the line asserted by
  `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once`.
  Resolved.
- **The section 9 proposal.** `TIDY.md` H4 item 2 now ends its section 9
  text with "unless the store's wait has already returned", and records
  that the exception is the Rust server's. Resolved.

## Coverage note (not a fidelity failure)

Round 2 noted two behaviours with no test. Both are now covered:

- the observer for a stream not yet open, by the added assertion;
- `Ended::Failed`, by `serving_result`'s test, at the level of the decision.

No test serves until the serve future fails on its own, but no Go test
covers this either.
