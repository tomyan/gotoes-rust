//! The kinds a memory store does not return through these routes, given
//! to a stand-in store: an event not found, an operation not supported (as
//! the memory store holds them), a replica behind and an evicted event.

use std::sync::Arc;

use gotoes::{
    Delivery, EventEvicted, EventNotFound, NotSupported, QueryOptions, ReplicaBehind,
    SequenceNotCommitted, StoreError, StoreErrorKind,
};
use gotoes_memorystore::Error;

use crate::support::{Given, StandIn, assert_came_back, query_error, seq, serve};

/// The error a historical query comes back with when the store answers
/// it with `given`.
async fn historical(given: Given) -> gotoes_client::Error {
    let client = serve(StandIn::refusing(given)).await;
    query_error(&client, QueryOptions::default()).await
}

#[tokio::test]
async fn given_an_event_not_found_then_the_client_has_its_sequence() {
    let sent = EventNotFound::new(seq(42));
    let error = historical(Given::Memory(Error::EventNotFound(sent.clone()))).await;
    assert_came_back(&error, &sent);
}

#[tokio::test]
async fn given_an_operation_not_supported_then_the_client_has_the_operation() {
    let sent = NotSupported::new("this start");
    let error = historical(Given::Memory(Error::NotSupported(sent.clone()))).await;
    assert_came_back(&error, &sent);
}

#[tokio::test]
async fn given_a_replica_behind_then_the_client_has_its_endpoint_and_sequences() {
    for sent in [
        ReplicaBehind::new("quotes replica 1", seq(12), Some(seq(9))),
        ReplicaBehind::new("quotes replica 2", seq(3), None),
    ] {
        let error = historical(Given::Other(Arc::new(sent.clone()))).await;
        assert_came_back(&error, &sent);
    }
}

#[tokio::test]
async fn given_an_error_on_a_live_stream_then_the_client_has_its_fields() {
    let sent = SequenceNotCommitted::new(seq(7), Some(seq(3)));
    let client = serve(StandIn::refusing(Given::Other(Arc::new(sent.clone())))).await;
    let live = QueryOptions::default().with_delivery(Delivery::Live);

    let error = query_error(&client, live).await;

    assert_came_back(&error, &sent);
}

#[tokio::test]
async fn given_an_evicted_event_then_the_client_has_internal_with_no_detail() {
    let sent = EventEvicted::new(seq(1), seq(5));
    let error = historical(Given::Other(Arc::new(sent.clone()))).await;
    let gotoes_client::Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.body().kind, gotoes_protocol::ErrorKind::Internal);
    assert_eq!(refusal.body().message, sent.to_string());
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(error.detail(), None);
}
