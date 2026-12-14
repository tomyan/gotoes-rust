Commit: 6de70d97051796a58db96eca2d067791e500ee05
Verdict: pass

Fidelity review of slice H4, "Shutdown that closes streams and the store in
order" (`PLAN.md` phase H). Base `c0d7a1d03666970e8b5a8fe83b2518972a658ef7`.
Go checkout `/home/user/gotoes` at `d9c89c7`. The suite and `scripts/check`
were not run, as instructed: this review is by reading and search only.

## The slice's claim: no Go test covers this behaviour

The claim holds.

- Searching all non-test Go files for `os/signal`, `signal.Notify`, `SIGINT`,
  `SIGTERM`, `graceful`, `Shutdown(` and `shutdown` finds no shutdown code.
  The only matches are two comments: `workflows/process_report.go:18`, about
  a workflow process, and `postgresstore/endpoint_reachability.go:190`, about
  the PostgreSQL error code `57P01 admin_shutdown`.
- No Go file calls `ListenAndServe`, builds an `http.Server{}` or calls
  `.Shutdown(`. The `package main` files are in workflow testdata, in
  `examples/workflows/*`, in `examples/coordination/01-task-queue`, in
  `docs/scripts/checkgosnippets` and in `internal/testutil/pgclean`. None of
  them serves HTTP or handles a signal. The examples only `defer
  store.Close()` and `defer stream.Close()`.
- These Go test files match "shutdown|signal|graceful", and none of them
  tests a server shutdown:
  - `sse/handler_hardening_test.go`: the matches are a local variable named
    `signal` and a helper named `waitForSignal`.
  - `sse/test_helpers_test.go`: the match is a comment.
  - `periodic/periodic_postgres_shutdown_test.go`: tests whether
    `periodic.RunWithConfig` stops with the context error when it is
    cancelled. That is periodic jobs, not this slice.
  - The workflow tests: workflow quiescence and lifecycle, not this slice.
- `internal/eventserver` (Go's prototype server) has no shutdown. Its tests
  only `defer ts.Close()` on an `httptest` server.
- `CloseReasonRequestCancelled` (relied on for the observer's reason):
  - In Go source, `sse/handler.go:154-162` (`contextCloseReason`) returns it
    when the stream context ends for any reason other than its deadline.
    That covers a context the server cancels, so the Rust choice has a basis
    in Go source.
  - No Go test asserts `request_cancelled` (searched `CloseReason` in
    `sse/*_test.go`: only `WriteTimeout`, `MaxDuration` and `StreamError` are
    asserted).
  - The two Go tests of request cancellation are
    `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed`
    and
    `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses`.
    Both were ported in earlier slices
    (`crates/gotoes-server/src/routes/stream/frames_tests.rs:253` and
    `hardening_tests.rs:255`). H4 does not touch either file.

## Go tests and their status

| Go test | Status |
|---|---|
| (none at `d9c89c7` covers shutdown, signal handling or ending streams and waits at shutdown) | not applicable: `MAPPING.md` "### Shutdown (slice H4)", both rows "none (`PLAN.md` phase H)"; `TIDY.md` "2026-12-14, slice H4" |
| `sse/handler_stream_test.go` `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` (related, the basis for the reason) | ported earlier, unchanged: `routes/stream/frames_tests.rs:253` |
| `sse/handler_hardening_test.go` `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` (related) | ported earlier, unchanged: `routes/stream/hardening_tests.rs:255` |

Nothing is missing or weakened.

## Existing Rust tests: not weakened

`git diff c0d7a1d0 6de70d97 --numstat -- '*tests*' '*/tests/*'` shows only
added lines, except in one file:

- `crates/gotoes-server/src/routes/stream/close_reason_tests.rs` (+8 −1).
  The one line removed is a call to `Frames::new`. It now passes a fifth
  argument, `never_ended`, a future that never completes. The assertions are
  unchanged.
- `crates/gotoes-postgres/src/database_tests.rs` (+1) only adds
  `mod served_shutdown_tests;`.
- `crates/gotoes-dev-server/src/tests.rs` and
  `crates/gotoes-dev-server/tests/refusal.rs` only add tests.

No test was removed, skipped or loosened.

## New Rust tests, checked against the records

Each test below is marked "New" and checks a statement in the
`MAPPING.md` H4 rows, the `TIDY.md` H4 items or `PROTOCOL.md` (gotoes-meta
branch `ccr-db1906cb-kak5qg`, sections 7 and 9; I confirmed the quotations).

`crates/gotoes-server/src/routes/shutdown_tests.rs`:

| Test | What it checks | Supported by |
|---|---|---|
| `given_an_open_stream_when_streams_are_ended_then_its_body_fails_after_the_start_frame` | an open stream is closed with no final frame | row 1 |
| `given_streams_ended_when_a_stream_arrives_then_it_is_200_and_its_body_fails_at_once` | a stream arriving after the shutdown gets 200, then is closed before any frame | row 1 |
| `given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails` | a stream whose 200 has not been sent gets 200, then is closed the same way | row 1 |
| `given_a_wait_in_progress_when_waits_are_ended_then_it_is_408_wait_timeout_at_once` | a wait in progress is answered 408 `wait_timeout` at once | row 1 |
| `given_waits_ended_when_a_wait_arrives_then_it_is_408_wait_timeout_at_once` | a wait arriving after the shutdown is answered 408 at once | row 1 |
| `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` | a wait arriving after the shutdown whose store wait has already returned gets 204 | **not supported**: see finding 1 |
| `given_streams_and_waits_ended_when_a_quote_is_appended_then_it_is_200` | appends are not changed | row 1 |
| `given_a_clone_and_a_with_server_when_one_clone_ends_then_only_the_clones_streams_end` | clones share one shutdown; a `with_` server has its own | row 1; `TIDY.md` item 3 (e) |

`crates/gotoes-server/tests/shutdown/cases.rs`, both supported by row 1, the
application paragraph above the rows and `PROTOCOL.md` section 7's
reconnect:

- `given_a_live_stream_when_its_server_shuts_down_then_the_client_resumes_on_a_second_server`
- `given_an_append_and_a_wait_in_progress_..._before_the_store_is_closed`

`crates/gotoes-postgres/src/database_tests/served_shutdown_tests.rs`:

- `given_a_live_stream_and_an_append_in_progress_when_one_instance_shuts_down_in_order_...`
  is supported by row 1 and `TIDY.md` item 5.

`crates/gotoes-dev-server/src/shutdown/tests.rs`, all supported by row 2,
steps 1 to 3 and the second-signal sentence:

- in time: `given_no_request_...`
- live stream closed with no error: `given_a_live_stream_...`
- second signal interrupts: `given_an_append_in_progress_when_a_second_signal_...`
- at the deadline, the runtime's shutdown lets go of the store:
  `..._at_the_deadline_then_the_runtime_shutdown_lets_go_of_the_store`

`crates/gotoes-dev-server/src/tests.rs`:

- `given_a_store_held_once_or_twice_...` and
  `given_each_ending_and_hold_then_the_shutdown_result_is_as_the_row_says`
  are supported by row 2, steps 4 and 5 and the exit statuses.

`crates/gotoes-dev-server/tests/signals/cases.rs`:

- The SIGTERM and SIGINT tests check: the stream closes with no
  `gotoes.error`, the binary exits 0, and it writes
  `gotoes-dev-server: shut down`. Supported by row 2, step 5.

`crates/gotoes-dev-server/tests/refusal.rs`:

- `given_an_address_already_in_use_then_the_binary_exits_with_status_1` is
  **not stated in any row**: see finding 2.

## Findings

Neither finding is a lost or weakened Go test, so the verdict is pass. Both
need the records amended or the behaviour confirmed.

1. **A Rust test asserts behaviour that contradicts the literal text of the
   records.** The test is `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204`
   (`crates/gotoes-server/src/routes/shutdown_tests.rs`). It asserts that a
   wait arriving after `end_streams_and_waits` gets 204 when the store's wait
   is ready at once.
   - The `MAPPING.md` row says the method ends "every wait ... and each that
     arrives later", and that "A wait is answered 408 `wait_timeout` at
     once".
   - The `TIDY.md` H4 item 2 proposal for `PROTOCOL.md` section 9 says "A
     server that shuts down answers each wait in progress, and each that
     arrives later, with 408".
   - The exception "unless the store's wait has already returned" appears
     only in code: the doc comment on `wait` in
     `crates/gotoes-server/src/routes/read.rs`, and `unless_ended` in
     `crates/gotoes-server/src/shutdown.rs`, which polls the wait first.
   - No Go source or record supports it. The row and the proposed
     `PROTOCOL.md` text should state the exception, or the test and code
     should be changed. That decision belongs to the founder or the lead.
2. **A new test fixes a pre-existing exit status that no row states.** The
   test is `given_an_address_already_in_use_then_the_binary_exits_with_status_1`
   (`crates/gotoes-dev-server/tests/refusal.rs`).
   - Exit status 1 for a bind failure is the binary's behaviour at base
     (`ExitCode::FAILURE`), so it is not new.
   - Slice B1's binary row gives status 1 only for a store that cannot
     start.
   - The H4 row gives status 1 for a second signal, for a serve future that
     returns before a signal, and for a store still held. A bind failure
     happens before serving, so it is none of these.
   - The H4 row should list it.

## Coverage notes (not fidelity failures)

The row states these behaviours but no test exercises them. No Go test
covers them either.

- `Ended::Failed`, a serve future that returns before any signal.
- The built binary exiting with status 1 on a second signal (the unit test
  checks only `Ended::Interrupted`).
- The observer's `ConnectionOpened`/`ConnectionClosed(RequestCancelled)` for
  a stream not yet open at the shutdown.
