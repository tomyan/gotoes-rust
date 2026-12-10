//! Keeping an open `LISTEN` connection, and connecting again when it is
//! lost: lib/pq v1.10.9's `listenerMain` and its back-off (`notify.go`) at
//! commit d9c89c7.

use std::convert::Infallible;
use std::time::Duration;

use tokio::time::Instant;
use tokio_postgres::Client;

use super::{Lapse, MAX_RECONNECT, MIN_RECONNECT, Target, attempt, next_message, wake_or_fail};
use crate::connector::Messages;

/// Keeps the connection: wakes the reader for each notification, and when
/// the connection is lost reports it and connects again, waking the
/// reader once each time it does, as lib/pq's `nil` notification wakes
/// Go's. `client` is held so that the connection stays open.
pub(super) async fn keep(
    target: Target,
    mut client: Client,
    mut messages: Messages,
    mut connected_at: Instant,
) -> Infallible {
    loop {
        let lost = loop {
            if let Err(failure) = wake_or_fail(next_message(&mut messages).await, &target.wake) {
                break failure;
            }
        };
        drop(client);
        (target.report)(Lapse::Lost, lost);
        tokio::time::sleep_until(connected_at + MIN_RECONNECT).await;
        (client, messages) = reconnect(&target).await;
        connected_at = Instant::now();
        target.wake.notify_one();
    }
}

/// Connects again, waiting [`MIN_RECONNECT`] after a failed attempt and
/// doubling the wait up to [`MAX_RECONNECT`], and reporting each failure.
async fn reconnect(target: &Target) -> (Client, Messages) {
    let mut wait = MIN_RECONNECT;
    loop {
        match attempt(target).await {
            Ok(connected) => return connected,
            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
        }
        tokio::time::sleep(wait).await;
        wait = next_wait(wait);
    }
}

/// The wait after a failed attempt that followed a wait of `wait`: twice
/// as long, at most [`MAX_RECONNECT`]. lib/pq's doubling.
pub(super) fn next_wait(wait: Duration) -> Duration {
    (wait * 2).min(MAX_RECONNECT)
}
