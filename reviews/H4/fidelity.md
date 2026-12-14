Commit: 269a6e324fe582e99c0148a84a57b752069505df
Verdict: pass

Confirm fidelity review of slice H4, "Shutdown that closes streams and the
store in order" (`PLAN.md` phase H). This round reviews the changes since
round 1 at `6de70d97051796a58db96eca2d067791e500ee05`, that is, the diff
`6de70d9..269a6e3` (commits `f8757f8` and `269a6e3`). The base of the slice
is `c0d7a1d03666970e8b5a8fe83b2518972a658ef7`, and the Go checkout is at
`d9c89c7`. I did not run the suite or `scripts/check`, as instructed: this
review is by reading and search only.

## Go tests and their status

The round-1 finding still holds, because the Go checkout has not changed.
Go at `d9c89c7` has:

- no server binary;
- no signal handling (no `os/signal`, `SIGINT`/`SIGTERM`, `ListenAndServe`,
  `http.Server{}` or `.Shutdown(`);
- no shutdown code.

Its examples only `defer store.Close()`. The Go test files that mention
"shutdown" or "signal" test periodic jobs or workflows, or use a variable
named `signal`.

| Go test | Status |
|---|---|
| (none at `d9c89c7` covers shutdown, signal handling or ending streams and waits at shutdown) | not applicable: `MAPPING.md` "### Shutdown (slice H4)", both rows "none (`PLAN.md` phase H)"; `TIDY.md` "2026-12-14, slice H4" |
| `sse/handler_stream_test.go` `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed` (related: the basis for `CloseReason::RequestCancelled`, `sse/handler.go:154-162`) | ported in an earlier slice and unchanged: `crates/gotoes-server/src/routes/stream/frames_tests.rs:253` |
| `sse/handler_hardening_test.go` `TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses` (related) | ported in an earlier slice and unchanged: `crates/gotoes-server/src/routes/stream/hardening_tests.rs:255` |

Nothing is missing or weakened.

## Rust tests changed since round 1

`git diff --numstat 6de70d9 269a6e3 -- '*tests*' '*/tests/*'` lists three
files:

- `crates/gotoes-dev-server/src/shutdown/tests.rs` (+0 −14). The unit test
  `given_an_append_in_progress_when_a_second_signal_comes_then_serving_is_interrupted`
  is removed.
  - The code path it covered is gone: `Ended::Interrupted` is no longer a
    variant of `Ended` (`crates/gotoes-dev-server/src/shutdown.rs`). A
    second signal now exits the process from the signal thread
    (`shutdown.rs`, `std::process::exit(1)`).
  - The new binary test below replaces it, and checks more:
    - the scenario is the same: a second signal while a request is in
      progress;
    - the unit test checked only the enum value;
    - the binary test checks that the binary has not exited after the first
      signal, that it exits with status 1 within 2 s of the second, and what
      it writes to standard error.
  - Not weakened.
- `crates/gotoes-dev-server/tests/signals/cases.rs` (+54 −9).
  - `shuts_down_on` is split into the helpers `started` and `send`, with the
    same steps and assertions.
  - The standard-error lines are now read with `messages.iter()` (until the
    pipe closes) instead of `try_iter()`. The comparison
    `== ["gotoes-dev-server: shut down"]` now sees every line the binary
    wrote, so it checks more, not less.
  - Not weakened.
  - It adds the new test
    `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once`.
- `crates/gotoes-server/src/routes/shutdown_tests.rs` (+36 −0) only adds
  code: the resolver `HeldCaller` and one new test.

Every other test is unchanged since round 1. That includes
`given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails`:
its store never opens the live query, which still falls under the new rule
("a stream whose store has not opened its live query").

## New assertions, checked against the records

| Rust test | What it checks | Supported by |
|---|---|---|
| `given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401` (`crates/gotoes-server/src/routes/shutdown_tests.rs`) | a stream whose caller is still being resolved when the shutdown comes is answered 401, not 200 | `MAPPING.md` row 1: "its caller is still resolved, its request read and its read scope resolved first, so a 401, 400 or 403 still answers it (cold review of 6de70d9, F1)"; `TIDY.md` H4 item 3 (b) |
| `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once` (`crates/gotoes-dev-server/tests/signals/cases.rs`) | the binary does not exit while it waits for a request in progress; on a second SIGTERM it exits at once with status 1 | `MAPPING.md` row 2: "A second SIGINT or SIGTERM at any of these steps exits at once with status 1 ... (cold review of 6de70d9, F2)"; `TIDY.md` H4 item 4 ("Done by slice H4") and item 3 (i) |

## Round-1 notes, now in the records

1. **The wait whose store wait has already returned.** The test is
   `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204`.
   `MAPPING.md` row 1 now says: "unless the store's wait has already
   returned when the route first polls it, which is then answered as it
   returned (204, or the store's refusal)". `TIDY.md` H4 item 3 (b) says the
   same. Resolved.
2. **Exit status 1 for an address already in use.** The test is
   `given_an_address_already_in_use_then_the_binary_exits_with_status_1`.
   `MAPPING.md` row 2 now gives exit status 1 for "a binary that cannot
   start (its runtime, its store, its address, as an address already in
   use, or listening for the signals)". `TIDY.md` H4 item 3 (i) and item 5
   say the same. Resolved.

One gap remains in the `TIDY.md` H4 proposal for `PROTOCOL.md` section 9 (a
change to gotoes-meta, not made here). It still says "answers each wait in
progress, and each that arrives later, with 408", without the
already-returned exception. The founder should add the exception if the
proposal is adopted. This text is a proposal, not a record a test relies
on, so it does not affect the verdict.

## Minor note (not a fidelity failure)

The new binary test compares the binary's standard error with the exact
line `gotoes-dev-server: a second signal: exiting at once`. No row or
`TIDY.md` item states this text; only the code does
(`crates/gotoes-dev-server/src/shutdown.rs`). The row states only "exits at
once with status 1". This is diagnostic text rather than behaviour that
matters to a client, but the row could quote it, as it quotes
`gotoes-dev-server: shut down`.

## Coverage notes (not fidelity failures)

The row states these behaviours, but no test exercises them. No Go test
covers them either.

- `Ended::Failed`: a serve future that returns before any signal.
- The observer's `ConnectionOpened` and then `ConnectionClosed` with
  `RequestCancelled`, for a stream whose store had not opened its live query
  when the shutdown came.
