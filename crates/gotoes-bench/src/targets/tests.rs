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
