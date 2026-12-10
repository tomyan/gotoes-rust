Commit: e4e955110522318bebe57fd283fa3bd3b31c4d92
Verdict: fail

# Fidelity review, slice T18

Base 47f3c5b, commit e4e9551. Go reference gotoesdev/gotoes at d9c89c7.

Tests run, filtered (all passed):
`cargo nextest run -p gotoes-postgres listener_deadline_tests served_kit_tests given_the_listener_attempt_stalls` (16 passed);
`cargo nextest run -p gotoes-testkit streamed next_within` (18 passed).

## postgresstore/listener_deadline_live_test.go

| Go test | Rust test | Status |
|---|---|---|
| `TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_ThenStartReturnsNilWithinTheDeadlineAndAWarningNamesIt` | `listener_deadline_tests::given_no_reply_to_listen_then_start_returns_at_the_attempts_deadline_and_a_warning_names_it` | ported. Start returns `Ok` once the clock passes the 20 s attempt deadline; one warning with Go's text, `no reply within 20s` (the 20 s attempt deadline is MAPPING's listener row) and the table; the stream delivers through the poll; after `close` no backend listens (Go's goroutine count settling). |
| `TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_ThenCloseReturnsWithinTheDeadline` | `listener_deadline_tests::given_no_reply_to_the_relisten_after_a_reconnect_when_the_store_is_closed_then_close_returns_at_once` | ported. Go's bound (close within deadline + 5 s) is kept by a close within 1 s with the clock not moved; the read ends with `StreamClosed`. The difference (Go returns at the deadline) is recorded in `TIDY.md` "2026-12-10, slice T18" item 1, not in `MAPPING.md` (finding 3). |
| `TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_ThenItsGoroutineEndsAtTheNextAttempt` | `listener_deadline_tests::given_the_listener_in_its_reconnect_back_off_when_the_store_is_closed_then_it_makes_no_further_attempt` | ported. The listener is shown to be in its back-off (second 10 s sleep asked); after `close` and the clock passing the back-off the proxy count stays at `accepted + 1`, Go's final assertion. |
| `TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain` | `listener_deadline_tests::given_a_failed_reconnect_attempt_then_the_stream_still_delivers_and_the_listener_tries_again_after_its_back_off` | ported, with more: also asserts no second attempt before the back-off ends. |
| `TestSharedReader_GivenAStalledHandshake_WhenStartsContextEnds_ThenStartReturnsAtOnceAndTheListenerGoroutineEndsAtTheDeadline` | `reconnect_tests::given_the_listener_attempt_stalls_when_the_start_is_dropped_then_the_store_is_not_started` (slice E8) | weakened (finding 1). That test is the port of a different Go test, `stream_listener_test.go`'s `TestStart_GivenTheListenerAttemptStalls_...`. What this Go test adds, that the stalled attempt's listener ends and holds nothing afterwards, is not asserted. The claim that dropping the start closes the connection at once is in a module comment and `TIDY.md` only; no `MAPPING.md` row records it. |
| `TestSharedReader_GivenAnIdleListenerPastTheDeadline_ThenItIsNotTornDownAndStillWakesOnAnAppend` | `listener_deadline_tests::given_an_idle_listener_past_the_attempts_deadline_then_it_is_not_torn_down_and_still_wakes_on_an_append` | weakened (finding 2). "Not torn down" is ported (same accepted count, one listening backend, no warning). "Still wakes on an append" is not: Go asserts the notification crossed the proxy to the listener (`repliesForwardedCount() > forwarded`); the Rust test only reads the event within `DELIVERY` (1 s), which the shared reader's 100 ms poll on real time (`store/run.rs:211`) gives even with a dead or unwoken listener. |

Rust test with no Go test: `given_a_connection_that_lasted_4_s_when_it_is_lost_then_the_reconnect_comes_6_s_later_on_the_stores_clock`. Supported by lib/pq's timing as `MAPPING.md`'s listener row states it ("reconnected 10 s after the previous connect"); the comment says "No Go test". Acceptable.

## internal/testutil/behind_consumer_contract.go, stream_ordering_contract.go, through the server

| Go | Rust | Status |
|---|---|---|
| `RunBehindConsumerContract` (all cases) | `served_kit_tests::given_the_behind_consumer_contract_then_the_served_store_keeps_it` (`gotoes_testkit::assert_behind_consumer`) | ported. Go runs it on its two stores only; running it through the server is extra coverage, as the file's header states. The kit functions are unchanged by this slice. |
| `RunStreamOrderingContract`, the cases that need no `SequenceControl` | `served_kit_tests::given_the_stream_ordering_contract_then_the_served_store_keeps_it` (`gotoes_testkit::assert_stream_ordering`) | ported. Cases that need an append held in flight skip in Go on a store without `SequenceControl` (`requireSequenceControl`), as a client has none. |

Both have `// Go:` comments naming the Go function and file.

## internal/testutil/eventstore_test.go `TestStreaming`, as the kit runs it

| Go | Rust | Status |
|---|---|---|
| `TestStreaming` | `gotoes-testkit` `contract/all_stores/streamed.rs::streamed` | ported, unchanged in what it asserts: all three sequences in order (Go wants at least one), a refused append fails with its cause before the stream's error. The reading now also ends when the writer fails; the outcome is the same panic, sooner. |

New tests `fault_tests::streamed_on_a_store_that_keeps_it_ends_at_the_third_event` and `streamed_reports_a_refused_append_without_waiting_out_its_deadline` are marked "Not in Go" and test the kit's own timing. `next_within/tests.rs` (kit helper, "Not in Go") moved to Tokio's paused clock; each test keeps its assertion; two tests added (1 ms either side of the deadline).

## Test helpers merged (postgresSequenceControl and others)

| Helper | Status |
|---|---|
| `next_identity_value` (four copies into `database_tests.rs`) | same result in every copy: `is_called ? last_value + 1 : last_value`, Go's `NextIdentityValue`. |
| `insert_gap_marker` (five copies into `database_tests.rs`) | weakened for `watermark_tests.rs` (finding 4). |
| `count_where`, `WINDOW`, `nothing_within`, `next_seq`, `SteppingClock` (replacing `SteppingClock`, `LeapingClock`, `StepClock`), `read_events` | each call site asserts as before: the windows are the same lengths (300 ms, 350 ms, 50 ms), `nothing_within` is the old `timeout(..).is_err()` and `next_if_within(..).is_none()`, the stepping clocks give the same readings (`LeapingClock` added real elapsed time to its 5 s steps; no test depends on it) and `instant_readings` counts as `readings` did. |
| `default_log_record`, `LogRecord`, `LogValue` moved into `reader_error_log/tests/record.rs` | moved verbatim but for `overdue_age` renamed `go_age` (same body); the tests that use them are unchanged. |

## Findings

1. Weakened: Go's `TestSharedReader_GivenAStalledHandshake_WhenStartsContextEnds_ThenStartReturnsAtOnceAndTheListenerGoroutineEndsAtTheDeadline`. The Rust test it is mapped to asserts only that the start does not finish and the store is not started. Nothing checks that the stalled attempt's connection is closed once the start is dropped, which is the Rust form of Go's "the listener goroutine ends" (test 1 of the same file uses `no_listening_backend` for that). The mapping is in a module comment and `TIDY.md`, not in a `MAPPING.md` row. A test that would do: after the drop, wait within `DELIVERY` for the server backend the proxy forwarded (the handshake reaches the server) to be gone, or have `FreezingProxy` count open relays and wait for zero.
2. Weakened: Go's `TestSharedReader_GivenAnIdleListenerPastTheDeadline_ThenItIsNotTornDownAndStillWakesOnAnAppend`. The wake is not asserted: delivery within 1 s comes from the 100 ms real-time poll whether or not the notification reaches the listener. Go checks that a reply crossed the proxy after the append. A test that would do: count server-to-client bytes or messages in `FreezingProxy` and require the count to rise after the append, as Go's `repliesForwardedCount`.
3. `MAPPING.md` is stale for this slice. The row for `listener_deadline_live_test.go` (line 941) still says the file "is not ported" because it waits on wall time. The listener row (line 913) still says the whole attempt is bounded "with `tokio::time::timeout`"; it is now on the store's clock. The differences from Go in tests 2, 3 and 5 are recorded only in `TIDY.md` "2026-12-10, slice T18" item 1. Where a Go assertion is replaced or not applicable, the reason belongs in a `MAPPING.md` row.
4. Weakened, minor: `watermark_tests.rs`'s `insert_gap_marker`. Before the slice it had no `ON CONFLICT`, so a row already at `seq` failed the test. The shared helper does nothing on a conflict and, unlike Go's `postgresSequenceControl.InsertGapMarker`, does not then check that the row at `seq` is a `gap_marker_v1`. The watermark tests therefore no longer confirm their precondition. No current test inserts at a taken sequence (`TIDY.md` T18 item 4), so no assertion changed in practice. Adding Go's read-back of `schema_type` to the shared helper restores it for every caller and also matches Go for the append and read tests, which never had it.
5. No other ported test was lost or loosened in the moved or rewritten test files. Every ported test in the new and changed files names its Go test in a comment, or says it has none.
