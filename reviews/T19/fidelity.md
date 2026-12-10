Commit: 65afcb45c8d09ca9bad2f83b76eda48da8060218
Verdict: pass

# Slice T19: test fidelity review

Base 2cc97bc (origin/main), reviewed 65afcb4 (slice-T19). Go reference
`/home/user/gotoes` at d9c89c7; lib/pq v1.10.9 from the module cache.

The slice changes tests and documents only (`git diff --stat 2cc97bc 65afcb4`):
no library code and no public item. No existing test was removed, and none
had its assertions loosened. The one changed assertion
(`streamed_reports_a_stream_error_between_events`) is stronger: it was a
prefix match and is now an exact match on the whole failure text.

## Go tests for the behaviour the slice's tests touch

### `TestStreaming` (`internal/testutil/eventstore_test.go`)

| Go test | Status | Rust |
|---|---|---|
| `TestStreaming` | ported (unchanged by this slice) | `gotoes_testkit` `contract/all_stores/streamed.rs` `streamed`, run by `assert_all_stores` on every store (MAPPING.md row at line 1222) |

The Rust port's differences from Go are recorded in the MAPPING.md row and the
comment on `streamed`. The port fails on a stream error that Go's loop drops,
wants all three events in order where Go wants at least one, and bounds the
writer's join at 2 s where Go sets no bound. The new and changed tests in
`fault_tests.rs` are the kit's own tests of the case. Go has no such tests
(the module says "Not in Go"), and each one checks behaviour that the row or
`streamed.rs` states:

| Rust test (new or changed) | Comment's attribution | Supported by |
|---|---|---|
| `streamed_reports_a_stream_error_between_events` (now exact text `...the stream failed after [Seq(1)]: store closed`) | "Not in Go"; true | `streamed.rs` `panic!("the stream failed after {read:?}: {error}")`, which uses the error's `Display`; MAPPING row "a stream error ... fails the case with its text" |
| `streamed_reports_a_writer_whose_append_never_returns` (adds the 5 s bound) | "Not in Go: Go joins its writer with no deadline"; true | MAPPING row "the writer is then joined, within 2 s"; `Writer::join` |
| `streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` (new; `Fault::AppendPanics` in `faulty_tests.rs` and `faulty_store_tests.rs`) | "Not in Go: Go's writer goroutine cannot panic into its reader"; true (a panic in a Go goroutine ends the process) | `Writer::poll_failed` (ready on a panicked writer), `join().expect("the writer does not panic")` |

### The listener's reconnect and wake (`postgresstore`, lib/pq)

All the Go tests of the listener's loss and reconnect are accounted for. None
was changed by this slice:

| Go test | Status | Rust |
|---|---|---|
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen` | ported | `listener_tests.rs` `given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open` |
| `TestNotificationListener_WhileCloseWaitsForLibPQ_NotifyReturnsAtOnce` | not applicable | MAPPING.md row at line 941 ("the other two": lib/pq's listener has no Rust form) |
| `TestNotificationListener_GivenTheConnectionIsLostWhileListenAwaitsItsReply_ThenListenEndsWithThatError` | not applicable | MAPPING.md row at line 941 |
| `TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain` | ported | `live_tests/listener_deadline_tests.rs` `given_a_failed_reconnect_attempt_then_the_stream_still_delivers_and_the_listener_tries_again_after_its_back_off` (same steps; it also asserts that no second attempt comes before the back-off) |
| `TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_ThenItsGoroutineEndsAtTheNextAttempt` | ported, with the difference recorded | `listener_deadline_tests.rs` (MAPPING listener row; TIDY "2026-12-10, slice T18" item 1) |
| `TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_ThenCloseReturnsWithinTheDeadline` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_...` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenAStalledHandshake_...` | ported, with the difference recorded | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenAnIdleListenerPastTheDeadline_...` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver` | ported | `live_tests/failure_tests.rs` |
| `TestStart_GivenTheListenerIsRefused_...` | ported | `live_tests/lifecycle_tests.rs` |
| `TestStart_GivenTheListenerAttemptStalls_...` | ported | `live_tests/reconnect_tests.rs` |

The new test is
`given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again`.
Its comment says "No Go test", which is true: the closest Go test,
`GivenAFailedReconnectAttempt`, checks delivery and a second attempt, not the
wake. I checked what it asserts against lib/pq v1.10.9 `notify.go`
`listenerConnLoop`. `l.Notify <- nil` is sent only after `l.connect()`
succeeds, and `connect` returns only after `resync` has had the `LISTEN`
reply. A loss reports `Disconnected` and sends nothing on `Notify`. A failed
attempt reports `ConnectionAttemptFailed` and then sleeps
`reconnectInterval`, which is 10 s (`listenerMinReconnect`), with nothing
sent. These match the test's checks: no wake at the loss, a second 10 s wait
after the refused attempt, no wake after it, and the wake only once the new
`LISTEN` is in place. The lapses `[Lost, Reconnecting]` correspond to
Go's two `slog.Warn` calls (MAPPING row at line 912). The test also agrees
with MAPPING's listener row: "Each reconnect wakes the reader once, as
lib/pq's `nil` notification does."

### `next_within`

Go has no counterpart (MAPPING.md row at line 1223: "none in Go"; the test
module says "Not in Go"). The new test
`given_an_item_ready_exactly_at_the_deadline_then_it_is_read` checks
behaviour the row states (the item is read "as `futures_util::StreamExt::next`
gives it", before the deadline panics) and that `NextWithin::poll` implements
(it polls the stream before the deadline's timer). It contradicts nothing in
Go.

## Rust tests asserting behaviour no Go test or source supports

None that contradicts Go. The tests in `fault_tests.rs` and
`next_within/tests.rs` assert the kit's own behaviour. They are marked
"Not in Go", and MAPPING.md rows 1222 and 1223 describe that behaviour.

## Runs

This is the command I ran:

    CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-testkit -p gotoes-postgres -E 'test(/streamed_|next_within|listener_tests|reconnect/)'

It ran 47 tests and all 47 passed, the new and changed ones included. The
hung-writer test took 4.0 s, which is under its 5 s bound.

## Notes (not fidelity failures)

- The doc comment of `HUNG_WRITER_BOUND` says "a join that waited half as
  long again (3 s) would pass it". This is meant as "would go past the
  bound", but it can be read as "would pass the test". The wording is
  ambiguous; the bound itself is right.
- `docs/measurements/2026-12-10-batch-append.md` and the TIDY items are
  documents, not tests. TIDY "2026-12-10, slice T19" item 3 is a Go finding
  for the founder and says that Go and the port behave alike, so there is
  no Rust/Go difference to record.
