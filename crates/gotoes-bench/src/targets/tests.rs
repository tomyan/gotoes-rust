//! Stopping the task that serves a case.

use std::io;

use super::stop;

#[tokio::test]
async fn given_a_server_still_serving_then_stopping_it_succeeds_and_ends_it() {
    let serving = tokio::spawn(std::future::pending::<io::Result<()>>());
    let aborted = serving.abort_handle();
    assert_eq!(stop(serving).await, Ok(()));
    tokio::task::yield_now().await;
    assert!(aborted.is_finished());
}

#[tokio::test]
async fn given_a_server_that_stopped_by_itself_then_stopping_it_fails() {
    let serving = tokio::spawn(async { Ok(()) });
    while !serving.is_finished() {
        tokio::task::yield_now().await;
    }
    let stopped = stop(serving).await;
    assert!(
        stopped
            .as_ref()
            .is_err_and(|error| error.to_string() == "the server stopped during the case"),
        "{stopped:?}"
    );
}

#[tokio::test]
async fn given_a_server_that_failed_then_stopping_it_fails_with_its_error() {
    let serving = tokio::spawn(async { Err(io::Error::other("the port went away")) });
    while !serving.is_finished() {
        tokio::task::yield_now().await;
    }
    let stopped = stop(serving).await;
    assert!(
        stopped
            .as_ref()
            .is_err_and(|error| error.to_string() == "the server failed: the port went away"),
        "{stopped:?}"
    );
}

#[tokio::test]
async fn given_a_memory_store_shut_then_its_live_queries_are_refused() {
    use std::future::poll_fn;
    use std::pin::pin;
    use std::time::Duration;

    use futures_core::Stream;
    use gotoes::{Delivery, EventStore, QueryOptions, Start};

    use super::{Shut, memory_store};

    let store = memory_store().expect("a started store");
    store.shut().await.expect("shut");
    let live = QueryOptions::default()
        .with_start(Start::Now)
        .with_delivery(Delivery::Live);
    let mut events = pin!(store.query_events(Vec::new(), live).await);
    // A closed store answers at once; 2 s is far above that and below the
    // 10 s at which nextest stops a test.
    let first = tokio::time::timeout(
        Duration::from_secs(2),
        poll_fn(|context| events.as_mut().poll_next(context)),
    )
    .await
    .expect("an answer within 2 s");
    assert!(matches!(first, Some(Err(_))), "{first:?}");
}
