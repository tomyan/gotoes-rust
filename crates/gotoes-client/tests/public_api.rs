//! Uses the crate as an application does: only through its public items,
//! naming every field and every variant, so that an item here cannot stop
//! being public or change its shape without this file failing to build.

use std::time::Duration;

use futures_core::{FusedStream, Stream};
use gotoes::{EventStore, QueryOptions};
use gotoes::{StoreError, StoreErrorKind};
use gotoes_client::{
    BaseUrlError, BaseUrlReason, Client, EncodeError, Error, QueryStream, Refusal, ResponseError,
    Settings, TransportError, UnsupportedQuery, UnsupportedReason,
};
use http::{HeaderValue, Uri};

/// What each variant of the crate's error holds, by name.
fn describe(error: &Error) -> String {
    match error {
        Error::Refused(refusal) => refused(refusal),
        Error::Response(response) => responded(response),
        Error::Transport(transport) => unanswered(transport),
        Error::Prepare(prepare) => format!("prepare: {prepare}"),
        Error::Encode(encode) => encoded(encode),
        Error::BaseUrl(base_url) => addressed(base_url),
        Error::NotSupported(unsupported) => unsupported_query(unsupported),
        _ => "an error added later".to_owned(),
    }
}

fn refused(refusal: &Refusal) -> String {
    let body = refusal.clone().into_body();
    format!(
        "{} {} {}",
        refusal.status(),
        refusal.body().kind,
        body.message
    )
}

fn responded(response: &ResponseError) -> String {
    format!("{} {}", response.status(), response.body().len())
}

fn unanswered(transport: &TransportError) -> String {
    format!("{} {}", transport.is_timeout(), transport.kind())
}

fn encoded(encode: &EncodeError) -> String {
    format!("{encode} {}", encode.kind())
}

fn addressed(base_url: &BaseUrlError) -> String {
    let reason = match base_url.reason() {
        BaseUrlReason::SchemeNotHttp => "scheme",
        BaseUrlReason::NoHost => "host",
        BaseUrlReason::UserInformation => "user information",
        BaseUrlReason::Query => "query",
        _ => "a rule added later",
    };
    format!("{reason}: {base_url}")
}

fn unsupported_query(unsupported: &UnsupportedQuery) -> String {
    let reason = match unsupported.reason() {
        UnsupportedReason::NoOwners { filter } => format!("no owners in {filter}"),
        UnsupportedReason::EmptyNamespace { filter } => format!("empty namespace in {filter}"),
        UnsupportedReason::UnknownStart => "start".to_owned(),
        UnsupportedReason::UnknownDelivery => "delivery".to_owned(),
        UnsupportedReason::SnapshotStart => "snapshot start".to_owned(),
        _ => "a reason added later".to_owned(),
    };
    format!("{reason}: {unsupported} {}", unsupported.kind())
}

/// A stream type that is a fused, sendable stream of the client's items,
/// which reports where a live query starts.
fn assert_stream<S>(_: &S)
where
    S: Stream<Item = Result<gotoes::StreamEvent, Error>>
        + gotoes::QueryStart<Error = Error>
        + FusedStream
        + Unpin
        + Send
        + 'static,
{
}

#[tokio::test]
async fn given_only_public_items_then_a_query_the_wire_cannot_carry_is_not_supported() {
    let client = Client::new(Uri::from_static("http://127.0.0.1:1")).expect("a client");
    let filter = gotoes::Filter::default().with_owners(gotoes::Owners::Only(Vec::new()));
    let mut stream: QueryStream = client
        .query_events(vec![filter], QueryOptions::default())
        .await;
    assert_stream(&stream);
    assert!(format!("{stream:?}").starts_with("QueryStream"));
    let item =
        std::future::poll_fn(|context| std::pin::Pin::new(&mut stream).poll_next(context)).await;
    let error = item.expect("an item").expect_err("not supported");
    assert_eq!(
        describe(&error),
        "no owners in 0: a filter listing no owners (filter 0) is not supported not_supported"
    );
    assert!(!stream.is_terminated());
}

#[test]
fn given_only_public_items_then_a_client_is_made_with_its_settings() {
    let settings = Settings::default()
        .with_request_timeout(Duration::from_secs(1))
        .with_retry_deadline(Duration::from_secs(2))
        .with_wait_timeout(Duration::from_secs(3))
        .with_max_response_bytes(4);
    let Settings {
        request_timeout,
        retry_deadline,
        wait_timeout,
        max_response_bytes,
        ..
    } = settings;
    assert_eq!(
        (
            request_timeout,
            retry_deadline,
            wait_timeout,
            max_response_bytes
        ),
        (
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(3),
            4
        )
    );
    assert_eq!(Settings::DEFAULT_REQUEST_TIMEOUT, Duration::from_secs(30));
    assert_eq!(Settings::DEFAULT_RETRY_DEADLINE, Duration::from_secs(10));
    assert_eq!(Settings::DEFAULT_MAX_RESPONSE_BYTES, 32 * 1024 * 1024);

    let url = Uri::from_static("http://quotes.internal/quote-store");
    let client = Client::new(url.clone())
        .expect("a client")
        .with_authorization(HeaderValue::from_static("Bearer quote-service"))
        .with_settings(settings);
    assert_eq!(client.base_url(), &url);
    assert_eq!(client.settings(), &settings);
    assert!(format!("{client:?}").starts_with("Client"));
}

#[test]
fn given_only_public_items_then_a_refused_url_is_the_crate_error() {
    let refused = Client::new(Uri::from_static("https://quotes.internal")).expect_err("https");
    assert_eq!(refused.reason(), BaseUrlReason::SchemeNotHttp);
    assert_eq!(refused.clone(), refused);
    let error = Error::from(refused);
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(
        describe(&error.clone()),
        "scheme: base URL https://quotes.internal/: the scheme must be http"
    );
}
