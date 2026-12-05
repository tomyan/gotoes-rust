//! Helpers the tests of this crate share.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use gotoes::Event;

/// The output of `future`, which must be ready when first polled: every
/// future these tests make completes without waiting, so a future that
/// waits is a failure, not a hang.
pub(crate) fn ready<F: Future>(future: F) -> F::Output {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(future).poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future waited; every future here completes at once"),
    }
}

/// A carrier's quote for a delivery, as a store holds it: sequence `seq`,
/// owned by `owner`, with `data` as its stored JSON. When `expires_at` is
/// given the event has an erasure time.
pub(crate) fn quote(seq: i64, owner: &str, data: &str, expires_at: Option<&str>) -> Event {
    let erasure = expires_at.map_or_else(String::new, |at| {
        format!(r#","erasure":{{"expires_at":"{at}"}}"#)
    });
    let stored = format!(
        r#"{{"metadata":{{"seq":{seq},"id":"quote-{seq}","owner":"{owner}",
        "created":"2026-07-19T12:00:00Z","schema_type":"quote_received_v1",
        "aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes",
        "origin":{{"actor":"carrier:north","agent":"quote-feed"}}{erasure}}},"data":{data}}}"#
    );
    serde_json::from_str(&stored).expect("the test's stored event is valid")
}
