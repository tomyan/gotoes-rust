Commit: 468a9156aebdd89fb7ae7fa3a47dd8c7363be7e0
Verdict: pass

# Fidelity review, slice T14

Third review, at 468a915: a merge of origin/main at 4f6dce4 (slice T15)
into the slice, plus docs commits; see "Since 2840e74" at the end. The
second review passed at 2840e74 against base 1d3b20e
(`git diff 1d3b20e 2840e74`); the first passed at c27783c. Changes since then (`git diff c27783c 2840e74`)
are in "Since c27783c" below; the sections before it describe the slice up
to c27783c and still hold at 2840e74. Go checkout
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

## Since c27783c

Commits ccdbfa5 (`test:`) and 2840e74 (`docs:`, TIDY.md only), plus db8d274
(the first reviews). Library source and `tests/contracts` are unchanged
against the base (`git diff --quiet 1d3b20e 2840e74 -- crates/gotoes-client/src
crates/gotoes-client/tests/contracts`).

Test functions in `tests/client`: 144 at the base, 148 at 2840e74. Every
base name is still present (sorted name lists compared); the four new names
are all in `live_timing.rs`. The lines removed between c27783c and 2840e74
are one `use` list (extended with `send`), the module doc of `main.rs`
(reworded), the doc and tuple return of `attempts_within` (replaced by the
struct `Attempts`, which still carries `starts` and `error`), `received[0]`
(now `received.first().expect(..)`, same value) and the tuple destructuring
in the spacing test. No assertion, table case or test was removed; the
spacing test's table `[(0,1),(50,1),(200,2),(450,3),(850,4)]` and its count,
offset and transport-error assertions are unchanged. Against the base, no
removed diff line contains `assert`.

Note: the brief speaks of five new timing tests; the commit adds four
tests to `live_timing.rs` and one assertion to `retry.rs`. Nothing is
missing for that: the fifth item of TIDY.md's list (the call's return at
the start of its last attempt) is the `retry.rs` assertion.

### New or changed Rust tests and their support

None has a Go counterpart: Go's client has no retry and no section 7
reconnect (`internal/eventclient` at d9c89c7 is a long-poll client).
Each is checked against MAPPING.md rows "retries" (line 1045) and
"§7 live stream" (line 1058). `gaps` measures the time between requests
received by the test server; in each test the connections close at once
(no `Pause`), so the gaps are the client's waits.

| Rust test | Asserts | Support |
|---|---|---|
| `retry.rs` `given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` (added assertion) | the call returns at the start of its last attempt, for each deadline (`Step::Hang` closes the connection without answer, so each attempt fails at once) | "retries": the client waits *between* attempts and starts none once `retry_deadline` has passed, so no wait follows the last attempt; "§7 live stream" likewise: "then the last failure is the stream's first item". Supported |
| `live_timing.rs` `given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again` | gaps `[100 ms; 3]` when reconnects send only `start(0)` | "§7 live stream": `Last-Event-ID` holds "the last `id` received (start frame or event frame)" and the wait starts at 100 ms again "after a connection that sent a frame with an `id`"; `start(0)` matches the `Last-Event-ID` 0 sent. Supported |
| `live_timing.rs` `given_a_reconnect_that_sends_an_event_and_no_start_frame_then_the_next_wait_is_100_ms` | items `[1,2,3]`, gaps `[100 ms; 2]` | same row: an event frame is an item when its `id` is above the last received, and resets the wait (frame with an `id`); the row makes only a wrong start frame an error, not its absence. Supported |
| `live_timing.rs` `given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double` | gaps `[100, 200, 400] ms` when two reconnects answer 200 with only a `gotoes.progress` frame and close | same row: a control frame of another name is skipped; the reset is only after a frame with an `id`; waits double from 100 ms. Supported |
| `live_timing.rs` `given_reconnects_that_fail_one_after_another_then_the_waits_double` | gaps `[100, 200, 400] ms` across a 503 and a closed connection | same row: reconnecting "goes on without end while the server is not reached or answers 5xx", waits 100 ms doubling. Supported |

No new or changed Rust test asserts behaviour that neither a Go test, the
Go source, nor an approved MAPPING.md row supports. The `main.rs` change is
a module doc only (it now states that paused time over loopback relies on
behaviour Linux usually, not always, gives); it changes no test. The TIDY.md
change is documentation only.

## Runs

`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-client --test client`
at c27783c: six runs, each 144 passed, 0 skipped. At 2840e74 (HEAD, clean
tree): three runs, each 148 passed, 0 skipped (0.25 s to 0.28 s).

## Since 2840e74

Commits e2f070a (`docs:`, reviews of T14 and TIDY.md) and the merge
468a915 of main at 4f6dce4 (slice T15). New base 4f6dce4; the slice's diff is
`git diff 4f6dce4 468a915`.

- The slice's diff under `crates/` against the new base is identical, line
  for line apart from `index` lines, to its diff under `crates/` against
  the old base (`git diff 1d3b20e 2840e74 -- crates` compared with
  `git diff 4f6dce4 468a915 -- crates`). The merge drops or changes no
  slice test, case or assertion, so the sections above hold unchanged.
- Client tests changed by the merge (`git diff 2840e74 468a915 --
  crates/gotoes-client`): only `tests/contracts/remote.rs`, and that diff
  is identical to T15's own change to it (`git diff 1d3b20e 4f6dce4 --
  crates/gotoes-client`). It replaces the inline loopback serving with the
  shared `serve_router` helper (`gotoes-server/tests/support/serve.rs` and
  `loopback.rs`), which binds 127.0.0.1:0, spawns `axum::serve` and returns
  `Client::new` of the same `http://{address}` URI; the stored key becomes
  `client.base_url()`, which `Client::new` keeps as given. No test or
  assertion in the client's suites changed with it.
- The rest of the merge (server source and server tests, T15's renames and
  helper moves) is main's and outside this slice's diff.

## Runs at 468a915

`CARGO_BUILD_JOBS=4 timeout 900 cargo test -p gotoes-client` at 468a915
(HEAD, clean tree): all pass, 0 failed, 0 ignored (unit 19; `client` 148;
the other test binaries 16, 3 and 7).
