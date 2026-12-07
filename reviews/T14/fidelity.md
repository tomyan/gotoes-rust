Commit: c27783c165c673a45fbc383cb79daa0cd0299d45
Verdict: pass

# Fidelity review, slice T14

Base 1d3b20e, commit c27783c (`git diff 1d3b20e c27783c`). Go checkout
/home/user/gotoes at d9c89c7. Go tests in scope:
`internal/eventclient/{client,idempotency,unsupported}_test.go`.

## What the slice changes in tests

- Every `#[tokio::test]` in `crates/gotoes-client/tests/client/*.rs` becomes
  `#[tokio::test(start_paused = true)]` (142 attributes; the two plain
  `#[test]`s in `settings.rs` are untouched). `Cargo.toml` adds tokio's
  `test-util` as a development feature.
- `support.rs`: the server's connections set `TCP_NODELAY`; a new
  `Reserved` holds a bound, non-listening loopback port and later listens on
  the same socket. Doc comments updated.
- `batch.rs` and `retry.rs`: the three tests that bound, freed and re-bound a
  port now use `Reserved`. The behaviour under test (connection refused,
  then served at 250 ms on the same port) is the same.
- `retry.rs` `attempts_within` returns the attempts' start offsets instead
  of their count; the test still asserts the count and now also asserts the
  exact offsets.
- `live_timing.rs`: two tests keep their bounds and add exact equality on
  the paused clock.
- No test in `tests/contracts`, no library source, changed.

Test functions in `tests/client`: 144 at the base, 144 at the commit, the
same names (diffed). Every removed line of the test diff was checked: the
only removals are the old attributes, the freed-port code, comments, and the
`usize` return of `attempts_within`; no assertion and no table case was
removed. Table literals are unchanged (e.g. retry's
`[(0,1),(50,1),(200,2),(450,3),(850,4)]`, live's heartbeat values
`["0","-50","50ms",""]`).

## Go tests and their status

| Go test | Status | Rust test (unchanged except `start_paused`) |
|---|---|---|
| `TestClient_AddEvent` (client_test.go) | ported | `append.rs` `given_an_event_when_appended_then_the_request_is_section_4s_and_the_sequence_is_returned` |
| `TestClient_QueryEvents` (client_test.go) | ported | `query.rs` `given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields` |
| `TestClient_Streaming` (client_test.go) | ported | `live.rs` `given_a_stream_from_the_beginning_then_an_event_appended_later_is_delivered` (first `Next` with `Online` true: not applicable, MAPPING.md row "Go's tests of `internal/eventclient` at `d9c89c7` for streams") |
| `TestClient_WaitForSequence` (client_test.go) | ported | `read.rs` `given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error` |
| `TestClientAddEvent_GivenAnIdenticalRetry_WhenAppended_ThenReturnsTheOriginalSequenceAsSuccess` | ported (with the protocol's answer, per MAPPING.md row "Go's tests of `internal/eventclient` at `d9c89c7`") | `append.rs` `given_an_identical_retry_then_the_error_carries_the_original_sequence` |
| `TestClientAddEvent_GivenAConflictingRetry_WhenAppended_ThenReturnsATypedConflict` | ported | `append.rs` `given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence` |
| `TestClientAddEventBatch_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | not applicable | MAPPING.md row "Go's tests of `internal/eventclient` at `d9c89c7`": the protocol has the route (section 5) |
| `TestClientGetEventBySeq_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | not applicable | same row: the protocol has the route (section 9) |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` | not applicable | MAPPING.md row "... for streams": section 6 carries the option; replaced by `query_request.rs` `given_a_historical_read_from_the_primary_at_least_a_sequence_then_both_are_written` |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` | not applicable | same row and same replacement test |

Each ported test's body is identical at the base and the commit apart from
the attribute; none is weakened. Go's go tests named by Rust comments in
`tests/contracts` (all_stores.rs, suites.rs, lifecycle.rs) are outside the
diff and unchanged.

## Rust-own tests changed (retry, timing; no Go counterpart)

Go's client has no retry (`internal/eventclient/README.md`; TIDY.md
"2026-12-05, slice K1" item 2; MAPPING.md row "retries").

| Rust test | Change | Assessment |
|---|---|---|
| `retry.rs` `given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` | count kept; exact start offsets `[0,100,300,700][..n]` added | stronger; offsets follow MAPPING.md row "retries" (100 ms doubling) and the test's own earlier comment |
| `retry.rs` `given_no_server_until_later_then_the_request_is_sent_once_it_listens` | `Reserved` port instead of a freed one | same inputs and assertions (`seq 7`, elapsed >= 250 ms, one request received) |
| `retry.rs` `given_no_server_then_the_error_says_no_connection_was_made` | `Reserved` port | same assertions; a bound non-listening port refuses connections as a freed one does |
| `batch.rs` `given_no_server_until_later_then_the_batch_is_sent_once_it_listens` | `Reserved` port | same assertions |
| `live_timing.rs` `given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again` | bound kept; exact gaps `[100 ms; 3]` added | stronger; MAPPING.md row "§7 live stream" (wait starts at 100 ms again after a frame with an `id`) |
| `live_timing.rs` `given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` | bounds kept; exact gap `[400 ms]` added | stronger; same row (three heartbeat intervals of 100 ms, then the 100 ms wait) |

No changed Rust test asserts behaviour that neither a Go test, the Go
source, nor an approved MAPPING.md row supports.

## Paused clock and assertion strength

Paused time moves only when every task waits. The timing assertions that
could become vacuous were checked: each checks a bound in Tokio's clock,
which a sleep or timeout advances, so a wrong client (one that waits for the
whole body, reconnects spuriously, or retries past its deadline) still fails
them (e.g. `query.rs` `given_events_sent_one_at_a_time_...`: 1 s timeout vs a
3 s server pause; `live.rs` heartbeat-kept tests assert one request; retry
upper bounds `elapsed() < 2 s`). `Received::at` is `tokio::time::Instant`,
so the gaps are measured on the paused clock.

## Runs

`CARGO_BUILD_JOBS=4 timeout ... cargo nextest run -p gotoes-client --test client`
at c27783c: six runs, each 144 passed, 0 skipped (about 0.2 s each).
