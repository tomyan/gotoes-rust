Commit: 2464e44477e8e7c9010bf66f68ca78581e350738
Verdict: pass

# Fidelity review, slice T20

Base 545e15b, Go reference gotoesdev/gotoes at d9c89c7 (`/home/user/gotoes`, HEAD checked: d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9).

## Go tests covering the slice's behaviour

I searched every `*_test.go` at d9c89c7 for shutdown, signals (`os/signal`, `SIGTERM`, `SIGINT`, `signal.Notify`), `http.Server`/`Shutdown`, `Last-Event-ID`, start frames and SSE clients. What I found:

- **Shutdown of the server and the dev-server binary (M2, M3, M12, D7, D8).** Go has no server binary, no `os/signal` use, no `http.Server` shutdown, and no test of any of these. `MAPPING.md` "Shutdown (slice H4)" says so: "Go has no server binary and no shutdown code at `d9c89c7`", and the row's Go column is "none". The only Go test file with "shutdown" in its name is `periodic/periodic_postgres_shutdown_test.go`. It tests the periodic scheduler, which is not this behaviour.
- **The client's second start frame / Last-Event-ID on reconnect (N2).** Go has no client of `PROTOCOL.md` section 7's stream. `internal/eventclient/client.go` long-polls (`longPollStream`), and Go's `sse` handler writes no start frame (`MAPPING.md` lines 202 and 428). The rule comes from founder decision 80 (`PLAN.md`) and the `MAPPING.md` client row (line 1143: "a second start frame on one connection (section 7: one start frame; slice B7)"). `live_empty_start.rs`'s module comment already records "No Go test: Go has no client of section 7's stream."
- **Authorisation still being resolved at a shutdown.** Go's `sse` handler tests do cover authorisation order: `TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying`, `TestHandler_GivenInvalidReadGrant_..._ThenRejectsBeforeQuery` and `TestHandler_GivenInvalidLastEventID_...`. Slices B3 and C3 ported them (`MAPPING.md` line 436), and this slice does not touch them. Go has no shutdown, so no Go test runs authorisation alongside one.

So no Go test at d9c89c7 checks any behaviour this slice tests. No Go test function or table case is in scope, and none can be missing or weakened.

| Go test | Status |
|---|---|
| (none at d9c89c7 covers shutdown, signals, the binary's deadlines, a section 7 client's start frames, or authorisation resolved during a shutdown) | not applicable: `MAPPING.md` "Shutdown (slice H4)" row, Go column "none"; `MAPPING.md` client row for section 7 (line 1143) and line 202 ("Go's `sse` handler writes no start frame") |
| `sse` authorisation-order tests (`handler_authorisation_test.go`) | ported by slices B3 and C3 (`MAPPING.md` line 436); this slice does not change them |

## New Rust tests and their origin comments

| Rust test | Comment | Supported by |
|---|---|---|
| `gotoes-server` `routes/shutdown_tests.rs`: `given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401`, `given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401`, `given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403` (20 ms sleep added between `end_streams_and_waits()` and the release) | Existing "New (...)" comments kept. The added line comment names slice T20 and M2, M3 and M12 | `MAPPING.md` H4 row ("its caller is still resolved, its request read and its read scope resolved first, so a 401, 400 or 403 still answers it"; a wait's "caller is resolved and its request read first"). The change makes each test check more: no assertion was removed |
| `gotoes-client` `tests/client/live_empty_start.rs`: `given_a_second_start_frame_on_a_reconnected_connection_then_it_is_a_response_error` (two cases: a reconnect with no Last-Event-ID, and one with Last-Event-ID 3) | "New (slice T20; `reviews/B7/adversary.md` N2)" | `PLAN.md` decision 80; `MAPPING.md` line 1143. It checks the error kind `Error::Response`, its text, and that there is no third connection |
| `gotoes-dev-server` `src/tests.rs`: `given_the_binary_then_requests_get_15_s_and_the_runtime_5_s` | "New (slice T20; ... D8)" | `main.rs` `REQUESTS_DEADLINE` (`StreamSettings::DEFAULT_WRITE_TIMEOUT`, 15 s) and `RUNTIME_DEADLINE` (5 s), recorded in slice H4 |
| `gotoes-dev-server` `src/tests.rs`: `given_an_append_in_progress_at_a_signal_then_serve_then_close_waits_the_requests_deadline` | "New (slice T20; ... D8)" | `MAPPING.md` H4 / `TIDY.md` H4 item 5 (the requests deadline bounds `serve`, the runtime deadline bounds `close_after`) |
| `gotoes-dev-server` `src/shutdown/tests.rs`: `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` | "New (slice T20; ... D7)" | `TIDY.md` H4 item 4 (exits with status 1 at the second signal, whatever step the shutdown has reached; message `a second signal: exiting at once`) |
| `gotoes-dev-server` `src/shutdown/tests.rs`: `signals_listened_for_alone` | "Not a case of its own: the child process ..." | The helper that the D7 test runs as a child process. It asserts nothing of its own when the environment variable is not set. `TIDY.md` T20 item 2 (c) records it |

Every Rust test that the slice adds or changes says where it came from, as CLAUDE.md requires. All of them say "New", and none claims a Go origin. Each behaviour they assert is recorded in `MAPPING.md`, `PLAN.md` or `TIDY.md`. I found no Rust test that asserts behaviour that neither a Go test, Go source nor a recorded decision supports.

## Library change

`refactor:` in `crates/gotoes-dev-server/src/main.rs`: `serve_then_close(runtime, store, address, Deadlines)` and a crate-private `Deadlines` / `DEADLINES`. It keeps the same order and passes the same deadlines to `serve` and `close_after` as before (`requests` goes to `serve`, `runtime` goes to `close_after`). Nothing public changed, and nothing was added only for tests.

## Runs

The affected tests at 2464e44, with `CARGO_BUILD_JOBS=2`:
- `cargo nextest run -p gotoes-dev-server`: 27 passed.
- `cargo nextest run -p gotoes-client -E 'test(second_start_frame)'`: 2 passed.
- `cargo nextest run -p gotoes-server -E 'test(being_resolved)'`: 3 passed.
