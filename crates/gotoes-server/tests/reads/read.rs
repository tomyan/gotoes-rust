//! `GET /v1/events/{seq}` and `GET /v1/events/wait/{seq}` through the
//! client: `EventStore::event_by_seq` and `EventStore::wait_for_sequence`.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{EventStore, StoreError, StoreErrorDetail, StoreErrorKind};
use gotoes_client::{Error, Settings};
use gotoes_protocol::ErrorKind;
use gotoes_testkit::Method;

use crate::support::{Wrapped, quote, seq, serve, within};

/// The wire kind of `error`, which must be a refusal.
fn refused_kind(error: &Error) -> ErrorKind {
    match error {
        Error::Refused(refusal) => refusal.body().kind.clone(),
        other => panic!("not a refusal: {other}"),
    }
}

// Go: memorystore/get_by_seq_test.go,
// TestGetEventBySeq_GivenAStoredEvent_WhenReadBySequence_ThenReturnsIt,
// through the client.
#[tokio::test]
async fn given_a_stored_event_then_the_client_reads_the_event_the_store_holds() {
    let store = Arc::new(Wrapped::default());
    let client = serve(&store).await;
    for (id, carrier, price) in [("q1", "acme", "12.50"), ("q2", "north", "11.00")] {
        within(client.add_event(quote(id, carrier, price)))
            .await
            .unwrap();
    }

    let read = within(client.event_by_seq(seq(2))).await.unwrap();

    let stored = store.store().event_by_seq(seq(2)).await.unwrap();
    assert_eq!(read.metadata, stored.metadata);
    assert_eq!(read.data.get(), stored.data.get());
    assert_eq!(read.metadata.id, "q2");
}

// Go: memorystore/get_by_seq_test.go,
// TestGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound,
// through the client.
#[tokio::test]
async fn given_a_sequence_no_event_has_then_the_client_has_event_not_found() {
    let client = serve(&Arc::new(Wrapped::default())).await;

    let error = within(client.event_by_seq(seq(5))).await.unwrap_err();

    assert_eq!(error.kind(), StoreErrorKind::EventNotFound);
    match error.detail() {
        Some(StoreErrorDetail::EventNotFound(found)) => assert_eq!(found.seq, seq(5)),
        other => panic!("{other:?}"),
    }
    assert!(
        error
            .to_string()
            .contains("event with sequence 5 not found"),
        "{error}"
    );
}

// Go: internal/eventserver/server_test.go, TestServer_WaitForSequence;
// internal/eventclient/client_test.go, TestClient_WaitForSequence; and
// internal/testutil/eventstore_test.go, TestWaitForSequence, its
// memory-client-server store (eventclient over eventserver).
#[tokio::test]
async fn given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails() {
    let settings = Settings::default().with_wait_timeout(Duration::from_millis(100));
    let client = serve(&Arc::new(Wrapped::default()))
        .await
        .with_settings(settings);
    let appended = within(client.add_event(quote("q1", "acme", "12.50")))
        .await
        .unwrap();

    within(client.wait_for_sequence(appended)).await.unwrap();

    let later = seq(appended.get() + 1000);
    let error = within(client.wait_for_sequence(later)).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("sequence 1001 not yet available"),
        "{error}"
    );
}

// Go: internal/eventserver/server_test.go, TestServer_WaitForSequence_Timeout.
#[tokio::test]
async fn given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal() {
    let client = serve(&Arc::new(Wrapped::default())).await;

    let error = within(client.wait_for_sequence(seq(999_999)))
        .await
        .unwrap_err();

    assert_eq!(refused_kind(&error), ErrorKind::Internal);
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(
        error
            .to_string()
            .contains("sequence 999999 not yet available"),
        "{error}"
    );
}

#[tokio::test]
async fn given_a_wait_that_does_not_end_then_the_client_has_wait_timeout() {
    let store =
        Arc::new(Wrapped::default().with_hold(Method::WaitForSequence, std::future::pending));
    let settings = Settings::default().with_wait_timeout(Duration::from_millis(50));
    let client = serve(&store).await.with_settings(settings);

    let error = within(client.wait_for_sequence(seq(1))).await.unwrap_err();

    assert_eq!(refused_kind(&error), ErrorKind::WaitTimeout);
    assert_eq!(error.kind(), StoreErrorKind::WaitTimeout);
    assert!(
        error
            .to_string()
            .contains("sequence 1 was not visible to queries within 50 ms"),
        "{error}"
    );
}
