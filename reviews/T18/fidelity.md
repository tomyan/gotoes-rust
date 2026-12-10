Commit: f166d3de24e7e8d691307e9dcea16f209063526e
Verdict: pass

# Fidelity review, slice T18 (second round)

Base 47f3c5b, commit f166d3d. Go reference gotoesdev/gotoes at d9c89c7. The first review (at e4e9551, verdict fail) had four findings; each is checked here against `git diff e4e9551 HEAD`.

Tests run, filtered (all passed):
`cargo nextest run -p gotoes-postgres listener_deadline_tests listener_reconnect_tests listener_tests handler::tests watermark_tests given_the_listener_attempt_stalls` (53 passed);
`cargo nextest run -p gotoes-postgres` filtered to the 12 files that call `insert_gap_marker` (226 passed);
`cargo nextest run -p gotoes-testkit fault_tests streamed` (157 passed).

## postgresstore/listener_deadline_live_test.go

| Go test | Rust test | Status |
|---|---|---|
| `TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_ThenStartReturnsNilWithinTheDeadlineAndAWarningNamesIt` | `listener_deadline_tests::given_no_reply_to_listen_then_start_returns_at_the_attempts_deadline_and_a_warning_names_it` | ported, unchanged since the first review. |
| `TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_ThenCloseReturnsWithinTheDeadline` | `listener_deadline_tests::given_no_reply_to_the_relisten_after_a_reconnect_when_the_store_is_closed_then_close_returns_at_once` | ported. Close returning at once, not at the deadline, is now in `MAPPING.md`'s listener row ("Closing the store stops the listener's task at once, where Go's `Close` returns when a pending attempt's deadline fires"). |
| `TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_ThenItsGoroutineEndsAtTheNextAttempt` | `listener_deadline_tests::given_the_listener_in_its_reconnect_back_off_when_the_store_is_closed_then_it_makes_no_further_attempt` | ported. The difference (no further attempt at all) is in the same `MAPPING.md` row. |
| `TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain` | `listener_deadline_tests::given_a_failed_reconnect_attempt_then_the_stream_still_delivers_and_the_listener_tries_again_after_its_back_off` | ported, with more (no second attempt before the back-off ends). |
| `TestSharedReader_GivenAStalledHandshake_WhenStartsContextEnds_ThenStartReturnsAtOnceAndTheListenerGoroutineEndsAtTheDeadline` | `listener_deadline_tests::given_a_stalled_listen_when_the_start_is_dropped_then_the_attempts_connection_closes_at_once` (new), with `reconnect_tests::given_the_listener_attempt_stalls_when_the_start_is_dropped_then_the_store_is_not_started` (slice E8) for the start's half | ported. The new test confirms the start has not ended, that the attempt's backend is listening, then drops the start and waits within `DELIVERY` for no listening backend: the Rust form of Go's "the listener goroutine ends" (Go's `requireListenerGoroutinesSettled`). It stalls the attempt at its `LISTEN` rather than in the handshake, so that its server backend can be told apart; the comment says so and E8's test keeps the handshake stall for the start. Dropping the start is Rust's form of the context ending; closing at once rather than at the deadline is recorded in `MAPPING.md`'s listener row ("dropping a start stalled in the listener's attempt closes its connection at once, where Go's goroutine ends at the deadline"). First-review finding 1 is resolved. |
| `TestSharedReader_GivenAnIdleListenerPastTheDeadline_ThenItIsNotTornDownAndStillWakesOnAnAppend` | `listener_deadline_tests::given_an_idle_listener_past_the_attempts_deadline_then_it_is_not_torn_down_and_still_wakes_on_an_append` | ported. The test now takes `proxy.forwarded()` before the append and requires it to rise within `DELIVERY` afterwards ("no notification reached the LISTEN connection"), as Go's `repliesForwardedCount() > forwarded`. `FreezingProxy::forwarded` counts server reads written to a client while not frozen, as Go's `repliesForwarded` does (Go counts before the write, Rust after a successful one; no case here tells them apart). The proxy's frozen path is unchanged in behaviour (`continue` in place of `!frozen &&`). First-review finding 2 is resolved. |

## Rust tests with no Go test

Each says "No Go test" or "Not in Go" in its comment, and each is supported by Go source, lib/pq's or a founder decision:

| Rust test | Support |
|---|---|
| `listener_deadline_tests::given_a_connection_that_lasted_4_s_when_it_is_lost_then_the_reconnect_comes_6_s_later_on_the_stores_clock` | lib/pq's `listenerMain` timing, `MAPPING.md`'s listener row. Unchanged. |
| `listener_reconnect_tests::given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once` | lib/pq: reconnect at once when the connection lasted longer than `listenerMinReconnect`; listener row. |
| `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` | lib/pq: interval counted from the previous connect; listener row. |
| `listener_reconnect_tests::given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` | Go's `listenerMinReconnect` (10 s) and `listenerMaxReconnect` (1 min), lib/pq's doubling; listener row. |
| `listener_reconnect_tests::given_a_failed_reconnect_attempt_then_the_loss_and_the_attempt_are_reported_before_the_back_off_ends` | Go's `notificationListener` warnings for a lost connection and a failed attempt (`MAPPING.md` `ListenStage::Lost`, `Reconnecting`). |
| `listener_tests::given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken` | lib/pq's `nil` notification after a reconnect; listener row ("each reconnect wakes the reader once"). |
| `handler::tests::given_a_handler_that_panicked_then_it_is_called_again` | founder decision 72 (`PLAN.md`): a handler that panics is taken as a call that returned and the store goes on. |
| `fault_tests::streamed_reports_a_stream_error_between_events` | Go's `TestStreaming` loop ends on any error of `Next` (`eventstore_test.go:278`); tests the kit's report of it. |
| `fault_tests::streamed_keeps_a_store_that_delivers_after_the_writer_ends` | The kit's own behaviour: a slower store still keeps `TestStreaming`, as in Go, whose reading does not depend on the writer. |
| `fault_tests::streamed_reports_a_writer_whose_append_never_returns` | The kit's join deadline (`CLAUDE.md`: every wait has a deadline); Go joins with none. Kit behaviour, not store behaviour. |

The faulty store's changes (`refuses`, `hang_if_due`, `Fault::ErrorAfterFirst`, `SlowDelivery`, `AppendHangs`) add faults; the existing faults give what they gave before (`refuses` is the old `match` moved; `before_inner` checks waiting events and the end in the old order).

## Test helpers

| Helper | Status |
|---|---|
| `insert_gap_marker` (`database_tests.rs`) | ported. After the insert it reads `schema_type` at `seq` and asserts `gap_marker_v1`, as Go's `postgresSequenceControl.InsertGapMarker`. A row already at `seq` that is not a gap marker now fails every caller, including `watermark_tests.rs`. First-review finding 4 is resolved. |
| `next_identity_value`, `count_where`, `WINDOW`, `nothing_within`, `next_seq`, `SteppingClock`, `read_events`, `record.rs` | unchanged since the first review; as recorded there, each call site asserts as before. |
| `Listening`, `ATTEMPT_DEADLINE`, `MIN_RECONNECT`, `listening_again` | made `pub(super)` for `listener_reconnect_tests.rs`; bodies unchanged. `target()` in `listener_tests.rs` now calls `target_on(cluster_config(), SystemClock)`, the same target as before. |

## MAPPING.md

The listener row (line 913) now says the 20 s attempt bound and the reconnect waits are on the store's clock since slice T18, that `connect_timeout` and `TCP_USER_TIMEOUT` stay on real time, and records the close and stalled-start differences from Go. The tests row (line 941) now says `listener_deadline_live_test.go` is ported on a `ManualClock` in `listener_deadline_tests.rs`. First-review finding 3 is resolved.

## Earlier ported tests

No assertion was removed or loosened between e4e9551 and f166d3d: the changes to existing test files are visibility, a removed module comment (its content now in the new test and `MAPPING.md`), the added `forwarded` check and the added read-back in `insert_gap_marker`. The kit's `streamed`, `served_kit_tests` and `next_within` tests are unchanged since the first review.

## Findings

None. Nothing is missing or weakened.
