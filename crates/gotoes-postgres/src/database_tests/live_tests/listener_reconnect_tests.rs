//! The listener's reconnect on the store's clock: when it comes after a
//! loss, how its back-off grows, and what it reports. lib/pq v1.10.9's
//! `listenerMain` (`notify.go`), which Go's `notificationListener` runs:
//! a lost connection is reopened `listenerMinReconnect` after the previous
//! connect, or at once when it lasted longer, and a failed attempt is
//! reported and followed by a wait that doubles to `listenerMaxReconnect`.
//! Go has no test of these timings; its `listener_deadline_live_test.go`
//! cases are in `listener_deadline_tests.rs`.

use std::time::Duration;

use super::super::proxy_tests::Mode;
use super::listener_deadline_tests::{
    ATTEMPT_DEADLINE, Listening, MIN_RECONNECT, connect_time_read, listening_again,
};
use super::polled;

// No Go test: a connection that lasted longer than listenerMinReconnect is
// reopened at once.
#[tokio::test]
async fn given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once() {
    let listening = Listening::started().await;
    let accepted = listening.proxy.accepted();
    listening.clock.advance(Duration::from_secs(11));

    listening.proxy.drop_connections();

    listening.accepted(accepted + 1).await;
    listening_again(&listening).await;
}

// No Go test: the interval is counted from the latest connect, here one
// made after a failed attempt, not from the first connect or from before
// the back-off. The clock moves on only once the reconnect has read its
// connect time, which can come after the server shows the LISTEN
// (factoring finding 174).
#[tokio::test]
async fn given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later()
 {
    let listening = Listening::started().await;
    let idle = listening.idle_sleeps().await;
    let accepted = listening.proxy.accepted();
    listening.proxy.set_mode(Mode::Refuse);
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.pass(mark, MIN_RECONNECT, 1).await;
    listening.accepted(accepted + 1).await;
    listening.proxy.forward_again();
    listening.pass(mark, MIN_RECONNECT, 2).await;
    listening.accepted(accepted + 2).await;
    listening_again(&listening).await;
    connect_time_read(&listening, idle).await;
    listening.clock.advance(Duration::from_secs(4));

    let mark = listening.mark();
    listening.proxy.drop_connections();

    let rest = Duration::from_secs(6);
    listening.pass(mark, rest, 1).await;
    listening.accepted(accepted + 3).await;
    listening_again(&listening).await;
}

// No Go test: the connect time is read when the attempt has connected,
// not when it started: here the clock moves on 5 s while the handshake's
// replies are held, so a connect time read at the start of the attempt
// would make the next reconnect come 1 s after a loss 4 s later, not 6 s
// (`reviews/T25/adversary.md`, round 1, L6).
#[tokio::test]
async fn given_a_reconnect_whose_handshake_took_5_s_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later()
 {
    let listening = Listening::started().await;
    let idle = listening.idle_sleeps().await;
    let accepted = listening.proxy.accepted();
    listening.clock.advance(Duration::from_secs(11));
    listening.proxy.hold_replies();
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.accepted(accepted + 1).await;
    listening.asked(mark, ATTEMPT_DEADLINE, 1).await;
    listening.clock.advance(Duration::from_secs(5));
    listening.proxy.release_replies();
    listening_again(&listening).await;
    connect_time_read(&listening, idle).await;
    listening.clock.advance(Duration::from_secs(4));

    let mark = listening.mark();
    listening.proxy.drop_connections();

    let rest = Duration::from_secs(6);
    listening.pass(mark, rest, 1).await;
    listening.accepted(accepted + 2).await;
    listening_again(&listening).await;
}

// No Go test: after each failed attempt the wait doubles, 10 s, 20 s, 40 s,
// then a minute.
#[tokio::test]
async fn given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute() {
    let listening = Listening::started().await;
    let accepted = listening.proxy.accepted();
    listening.proxy.set_mode(Mode::Refuse);
    let mark = listening.mark();
    listening.proxy.drop_connections();

    listening.pass(mark, MIN_RECONNECT, 1).await;
    listening.accepted(accepted + 1).await;
    listening.pass(mark, MIN_RECONNECT, 2).await;
    listening.accepted(accepted + 2).await;
    // Each attempt also asks for its 20 s deadline: two so far, and the
    // third 20 s sleep is the back-off.
    assert_eq!(ATTEMPT_DEADLINE, Duration::from_secs(20));
    listening.pass(mark, Duration::from_secs(20), 3).await;
    listening.accepted(accepted + 3).await;
    listening.pass(mark, Duration::from_secs(40), 1).await;
    listening.accepted(accepted + 4).await;

    listening.asked(mark, Duration::from_mins(1), 1).await;
}

// No Go test: lib/pq reports the loss, and each failed attempt as it
// happens (Go's notificationListener logs both at Warn).
#[tokio::test]
async fn given_a_failed_reconnect_attempt_then_the_loss_and_the_attempt_are_reported_before_the_back_off_ends()
 {
    let listening = Listening::started().await;
    let accepted = listening.proxy.accepted();
    listening.proxy.set_mode(Mode::Refuse);
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.pass(mark, MIN_RECONNECT, 1).await;
    listening.accepted(accepted + 1).await;

    let warned = polled(|| Some(listening.warned()).filter(|warned| warned.len() >= 2)).await;

    let warned = warned.unwrap_or_else(|| panic!("two warnings; got {:?}", listening.warned()));
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(
        warned[0].starts_with("listener connection lost"),
        "{warned:?}"
    );
    assert!(
        warned[1].starts_with("listener connection attempt failed"),
        "{warned:?}"
    );
}
