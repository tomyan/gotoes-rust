//! Making a client: its base URL, its settings and its `Debug` text.

use std::time::Duration;

use gotoes::{StoreError, StoreErrorKind};
use gotoes_client::{BaseUrlReason, Client, Error, Settings};
use http::{HeaderValue, StatusCode, Uri};

use crate::support::{Server, Step};

#[test]
fn given_the_defaults_then_they_are_the_documented_values() {
    let settings = Settings::default();
    assert_eq!(
        (
            settings.request_timeout,
            settings.retry_deadline,
            settings.wait_timeout,
            settings.max_response_bytes
        ),
        (
            Duration::from_secs(30),
            Duration::from_secs(10),
            Duration::from_secs(5),
            32 * 1024 * 1024
        )
    );
    assert_eq!(
        (
            Settings::DEFAULT_REQUEST_TIMEOUT,
            Settings::DEFAULT_RETRY_DEADLINE,
            Settings::DEFAULT_MAX_RESPONSE_BYTES
        ),
        (
            settings.request_timeout,
            settings.retry_deadline,
            settings.max_response_bytes
        )
    );
}

#[test]
fn given_each_with_method_then_it_sets_its_field() {
    let changed = Settings::default()
        .with_request_timeout(Duration::from_secs(1))
        .with_retry_deadline(Duration::from_secs(2))
        .with_wait_timeout(Duration::from_secs(3))
        .with_max_response_bytes(4);
    assert_eq!(
        (
            changed.request_timeout,
            changed.retry_deadline,
            changed.wait_timeout,
            changed.max_response_bytes
        ),
        (
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(3),
            4
        )
    );
}

/// URLs a client cannot use, the rule each breaks, and the URL as its
/// error writes it.
const REFUSED_URLS: &[(&str, BaseUrlReason, &str)] = &[
    (
        "https://quotes.internal",
        BaseUrlReason::SchemeNotHttp,
        "https://quotes.internal/",
    ),
    (
        "ws://quotes.internal",
        BaseUrlReason::SchemeNotHttp,
        "ws://quotes.internal/",
    ),
    (
        "ftp://quotes.internal",
        BaseUrlReason::SchemeNotHttp,
        "ftp://quotes.internal/",
    ),
    ("/v1", BaseUrlReason::SchemeNotHttp, "/v1"),
    ("http://:8080", BaseUrlReason::NoHost, "http://:8080/"),
    (
        "http://user:secret@quotes.internal",
        BaseUrlReason::UserInformation,
        "http://<user information>@quotes.internal/",
    ),
    // A password holding `@`: the user information runs to the last `@`
    // (TIDY.md, "2026-12-05, slice K1", item 10, survivor C1).
    (
        "http://user:p@ss@quotes.internal",
        BaseUrlReason::UserInformation,
        "http://<user information>@quotes.internal/",
    ),
    (
        "http://secret-token@quotes.internal:8080/quote-store",
        BaseUrlReason::UserInformation,
        "http://<user information>@quotes.internal:8080/quote-store",
    ),
    (
        "http://quotes.internal/?carrier=acme",
        BaseUrlReason::Query,
        "http://quotes.internal/?carrier=acme",
    ),
    (
        "http://quotes.internal/?",
        BaseUrlReason::Query,
        "http://quotes.internal/?",
    ),
];

fn rule(reason: BaseUrlReason) -> &'static str {
    match reason {
        BaseUrlReason::SchemeNotHttp => "the scheme must be http",
        BaseUrlReason::NoHost => "a host is required",
        BaseUrlReason::UserInformation => {
            "user information is not allowed; send it with Client::with_authorization"
        }
        BaseUrlReason::Query => "a query is not allowed",
        _ => "a rule this test does not know",
    }
}

#[test]
fn given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named() {
    for &(url, reason, shown) in REFUSED_URLS {
        let error = Client::new(Uri::from_static(url)).expect_err(url);
        assert_eq!(error.reason(), reason, "{url}");
        let text = format!("base URL {shown}: {}", rule(reason));
        assert_eq!(error.to_string(), text, "{url}");
        assert!(!format!("{error:?}").contains("secret"), "{error:?}");
        assert_eq!(error.kind(), StoreErrorKind::Other);
        let error = Error::from(error);
        assert!(
            matches!(&error, Error::BaseUrl(_)) && error.to_string() == text,
            "{url}: {error:?}"
        );
    }
}

#[test]
fn given_a_url_with_a_host_then_a_client_is_made_and_keeps_its_settings() {
    let url = Uri::from_static("http://quotes.internal:8080");
    let settings = Settings::default().with_retry_deadline(Duration::ZERO);
    let client = Client::new(url.clone())
        .expect("a client")
        .with_settings(settings);
    assert_eq!(client.base_url(), &url);
    assert_eq!(client.settings(), &settings);
    let cloned = client.clone();
    assert_eq!(cloned.settings(), &settings);
}

#[test]
fn given_an_authorization_value_then_debug_says_one_is_set_and_never_writes_it() {
    let client = Client::new(Uri::from_static("http://quotes.internal")).expect("a client");
    let without = format!("{client:?}");
    assert!(without.contains("authorization: false"), "{without}");
    assert!(without.contains("http://quotes.internal"), "{without}");
    let with = format!(
        "{:?}",
        client.with_authorization(HeaderValue::from_static("Bearer secret-token"))
    );
    assert!(with.contains("authorization: true"), "{with}");
    assert!(!with.contains("secret-token"), "{with}");
}

#[tokio::test(start_paused = true)]
async fn given_a_body_longer_than_the_client_reads_then_it_is_a_response_error_holding_no_body() {
    let body = r#"{"state":"ok","since":"2026-11-29T10:00:00Z","reasons":[]}"#;
    let server = Server::start(vec![Step::Reply(StatusCode::OK, body)]).await;
    let exact = server
        .client()
        .with_settings(Settings::default().with_max_response_bytes(body.len()));
    exact
        .health()
        .await
        .expect("a body of exactly the limit is read");

    let short = exact.with_settings(Settings::default().with_max_response_bytes(body.len() - 1));
    let error = short.health().await.expect_err("too long");
    let Error::Response(response) = &error else {
        panic!("not a response error: {error:?}")
    };
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.body().is_empty());
    assert_eq!(
        error.to_string(),
        "unexpected response to GET /v1/health with status 200 OK: the body is longer than the client reads (Settings::max_response_bytes)"
    );
}
