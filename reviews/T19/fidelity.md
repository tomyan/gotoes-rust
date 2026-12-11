Commit: a271b630fea805d70f830451e04fb9d715f40fd6
Verdict: pass

# Slice T19: test fidelity review, confirm round

Base 2cc97bc (origin/main), reviewed a271b63 (slice-T19). First round at
65afcb4 (pass). Go reference `/home/user/gotoes` at d9c89c7; lib/pq v1.10.9
from the module cache.

## What changed since 65afcb4

`git diff 65afcb4 a271b63`, leaving out `reviews/`:

- 47dfe5f: `crates/gotoes-postgres/src/database_tests/listener_tests.rs`
  (the refused-attempt listener test) and one doc comment in
  `crates/gotoes-testkit/src/contract/fault_tests.rs` (`HUNG_WRITER_BOUND`).
- a271b63: `TIDY.md` (T19 items 1 and 3) and
  `docs/measurements/2026-12-10-batch-append.md` only.

No library code and no public item changed anywhere in the slice
(`git diff --stat 2cc97bc a271b63 -- crates` touches only test files). No test
was removed or loosened.

## Go tests: status unchanged from the first round

| Go test | Status | Rust |
|---|---|---|
| `TestStreaming` | ported (unchanged by this slice) | `gotoes_testkit` `contract/all_stores/streamed.rs` `streamed` (MAPPING row at line 1222) |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen` | ported | `listener_tests.rs` `given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open` |
| `TestNotificationListener_WhileCloseWaitsForLibPQ_NotifyReturnsAtOnce` | not applicable | MAPPING.md row at line 941 (lib/pq's listener has no Rust form) |
| `TestNotificationListener_GivenTheConnectionIsLostWhileListenAwaitsItsReply_ThenListenEndsWithThatError` | not applicable | MAPPING.md row at line 941 |
| `TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain` | ported | `live_tests/listener_deadline_tests.rs` `given_a_failed_reconnect_attempt_then_the_stream_still_delivers_and_the_listener_tries_again_after_its_back_off` |
| `TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_ThenItsGoroutineEndsAtTheNextAttempt` | ported, difference recorded | `listener_deadline_tests.rs` (MAPPING listener row; TIDY "2026-12-10, slice T18" item 1) |
| `TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_ThenCloseReturnsWithinTheDeadline` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_...` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenAStalledHandshake_...` | ported, difference recorded | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenAnIdleListenerPastTheDeadline_...` | ported | `listener_deadline_tests.rs` |
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver` | ported | `live_tests/failure_tests.rs` |
| `TestStart_GivenTheListenerIsRefused_...` | ported | `live_tests/lifecycle_tests.rs` |
| `TestStart_GivenTheListenerAttemptStalls_...` | ported | `live_tests/reconnect_tests.rs` |

None of these Rust tests changed after 65afcb4. Nothing is missing or
weakened.

The kit's own tests (`fault_tests.rs` `streamed_reports_*`,
`next_within/tests.rs`) are unchanged in their assertions since the first
round. They are marked "Not in Go", and the MAPPING rows at lines 1222 and
1223 describe the behaviour they check.

## The changed listener test against lib/pq and Go

Test:
`given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again`.
It still asserts the same things as before: no wake at the loss, a second
10 s wait after the refused attempt, lapses `[Lost, Reconnecting]`, and no
wake after the refused attempt. Its final step is stricter. It waits until
`pg_listening_channels` shows the new `LISTEN`, then sleeps 200 ms, and only
then awaits `wake.notified()`. Before, it awaited the wake and then checked
the `LISTEN`. The old final assertion (`listening == 1` when woken) is now
the precondition of the wait. A wake is accepted only if it was kept for a
reader that was not yet waiting, so the test asserts more than before, not
less.

I checked each claim in the comment against lib/pq v1.10.9 `notify.go`:

- "lib/pq's buffered channel keeps its `nil`". This is true.
  `NewListenerConn`/`NewDialListener` makes `Notify: make(chan *Notification, 32)`
  (line 521). `listenerConnLoop` does `l.Notify <- nil` after a successful
  reconnect (line 830). The value stays in the buffer until Go's reader
  (`shared_reader.go:298`, `listener.Notify()`) receives it, even if the
  reader was not waiting when it was sent. A Tokio `Notify` matches this only
  with `notify_one`, which stores a permit. `notify_waiters` stores none
  (X1). The library uses `notify_one` (`listener.rs:237`,
  `listener/keep.rs:43`).
- "Once the new backend listens ... the listener's task take[s] the `LISTEN`
  reply and give[s] the wake". This is true to lib/pq's order. `l.connect()`
  (line 750) returns only after `resync` (line 699) has had each `LISTEN`'s
  reply, and only then is `nil` sent (line 830). A wake before the `LISTEN`
  is in place is therefore not Go's behaviour, and the earlier checks
  (M2, M3b) still refuse one.
- Back-off. A failed attempt emits `ConnectionAttemptFailed` and sleeps
  `reconnectInterval`, which is `listenerMinReconnect`, 10 s, on the first
  failure (line 819); doubling applies only after that. A loss emits
  `Disconnected` and sends nothing on `Notify` (line 849). These match the
  test's two 10 s waits and its "no wake" checks.
- The 200 ms is a test margin for the listener's task to take a reply that
  a local cluster has already sent. It is not a library knob. The comment
  says where the number comes from.

The reworded header comment ("waits on `notified()` for 100 ms and finds it
not ready") is true to `not_woken`, which is
`timeout(100 ms, wake.notified()).is_err()`. Its "No Go test" attribution is
still true.

## Other rewording

The first round's wording point is resolved. `HUNG_WRITER_BOUND`'s comment
now says "a join that waited half as long again (3 s) would take the case
past it", and 2 + 3 + 1 > 5 s holds. The TIDY and measurement changes are
documents. TIDY T19 item 3 still says Go and the port behave alike, so
there is no Rust/Go difference to record. Item 1's new sentence describes
the test change above accurately.

## Rust tests asserting behaviour no Go test or source supports

None. The listener test's kept wake is lib/pq's buffered `Notify`
behaviour.

## Runs

This is the command I ran:

    CARGO_BUILD_JOBS=4 timeout 580 cargo nextest run -p gotoes-testkit -p gotoes-postgres -E 'test(/streamed_|next_within|listener_tests|reconnect/)'

It ran 47 tests and all 47 passed, in 5.2 s. There was no failure to rerun.
