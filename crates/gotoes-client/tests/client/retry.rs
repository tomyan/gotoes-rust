//! Attempts made again after a failure with no answer, and the deadlines
//! of each attempt and of the retries (`Client`, "Retries").

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use gotoes::EventStore;
use gotoes::{EventParams, StoreError, StoreErrorKind};
use gotoes_client::{Client, Error, Settings};
use http::StatusCode;
use tokio::net::TcpListener;
use tokio::time::Instant;

use crate::support::{Reserved, Server, Step, Within};
use crate::{acme_quote, seq};

fn with_retry_deadline(client: Client, deadline: Duration) -> Client {
    let settings = *client.settings();
    client.with_settings(settings.with_retry_deadline(deadline))
}

const NO_CONTENT: Step = Step::Reply(StatusCode::NO_CONTENT, "");

#[tokio::test(start_paused = true)]
async fn given_a_read_whose_connection_closes_unanswered_then_it_is_sent_again() {
    let server = Server::start(vec![Step::Hang, Step::Hang, NO_CONTENT]).await;
    server
        .client()
        .wait_for_sequence(seq(7))
        .within()
        .await
        .expect("answered on the third attempt");
    assert_eq!(server.received().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn given_an_append_whose_connection_closes_unanswered_then_the_same_request_is_sent_again() {
    let server = Server::start(vec![
        Step::Hang,
        Step::Reply(StatusCode::OK, r#"{"seq":7}"#),
    ])
    .await;
    let appended = server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect("appended on the second attempt");
    assert_eq!(appended, seq(7));
    let received = server.received();
    assert_eq!(received.len(), 2);
    assert_eq!(
        received[0].body, received[1].body,
        "the same event ID both times"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_response_of_any_status_then_it_is_not_sent_again() {
    let server = Server::start(vec![
        Step::Reply(
            StatusCode::SERVICE_UNAVAILABLE,
            r#"{"error":{"kind":"store_not_started","message":"starting"}}"#,
        ),
        NO_CONTENT,
    ])
    .await;
    let error = server
        .client()
        .wait_for_sequence(seq(7))
        .within()
        .await
        .expect_err("refused");
    assert_eq!(error.kind(), StoreErrorKind::StoreNotStarted);
    assert_eq!(server.received().len(), 1);
}

/// What a call made against a server that never answers did, with
/// `deadline` as the retry deadline.
struct Attempts {
    /// When each attempt started, after the first started.
    starts: Vec<Duration>,
    /// When the call returned, after the first attempt started.
    returned: Duration,
    error: Error,
}

async fn attempts_within(deadline: Duration) -> Attempts {
    let server = Server::start(vec![Step::Hang]).await;
    let client = with_retry_deadline(server.client(), deadline);
    // The retry deadline and the 5 s that `Within` gives a call: a
    // deadline past 5 s would otherwise end the call before its retries.
    let error = tokio::time::timeout(
        deadline.saturating_add(Duration::from_secs(5)),
        client.wait_for_sequence(seq(7)),
    )
    .await
    .expect("the call ended")
    .expect_err("never answered");
    let returned = Instant::now();
    let received = server.received();
    let first = received.first().expect("at least one attempt").at;
    let starts = received.iter().map(|request| request.at - first);
    Attempts {
        starts: starts.collect(),
        returned: returned - first,
        error,
    }
}

#[tokio::test(start_paused = true)]
async fn given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline() {
    // Attempts start at 0, 100, 300 and 700 ms on the paused clock, the
    // waits doubling to 5 s (the adversary's round-2 survivor n03,
    // reviews/T14/adversary.md: without that bound the eighth would start
    // at 12.7 s); one starts only while its start is within the deadline.
    let all_starts = [0, 100, 300, 700, 1500, 3100, 6300, 11_300].map(Duration::from_millis);
    for (deadline, attempts) in [(0, 1), (50, 1), (200, 2), (450, 3), (850, 4), (12_000, 8)] {
        let Attempts {
            starts,
            returned,
            error,
        } = attempts_within(Duration::from_millis(deadline)).await;
        let made = starts.len();
        assert_eq!(made, attempts, "retry deadline {deadline} ms");
        assert_eq!(
            starts,
            all_starts[..attempts],
            "retry deadline {deadline} ms"
        );
        // The last attempt's failure is returned at once, with no wait
        // after it.
        assert_eq!(returned, starts[made - 1], "retry deadline {deadline} ms");
        let Error::Transport(transport) = &error else {
            panic!("not a transport error: {error:?}")
        };
        assert!(!transport.is_timeout());
        assert_eq!(error.kind(), StoreErrorKind::Other);
        assert!(
            error
                .to_string()
                .starts_with("no answer to GET /v1/events/wait/7: "),
            "{error}"
        );
        assert!(std::error::Error::source(&error).is_some(), "{error}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_attempt_past_its_deadline_then_it_is_a_timeout_and_is_made_again() {
    let late = Step::Late(Duration::from_millis(400), StatusCode::NO_CONTENT, "");
    let server = Server::start(vec![
        late.clone(),
        late,
        Step::Reply(StatusCode::OK, r#"{"seq":7}"#),
    ])
    .await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(100))
        .with_retry_deadline(Duration::ZERO);
    let client = server.client().with_settings(settings);

    let error = client
        .health()
        .within()
        .await
        .expect_err("no answer within 100 ms");
    let Error::Transport(transport) = &error else {
        panic!("not a transport error: {error:?}")
    };
    assert!(transport.is_timeout());
    assert_eq!(
        error.to_string(),
        "no answer to GET /v1/health within 100ms"
    );
    assert!(std::error::Error::source(&error).is_none());

    let retried = client.with_settings(settings.with_retry_deadline(Duration::from_secs(1)));
    let appended = retried
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect("answered on the second attempt of the append");
    assert_eq!(appended, seq(7));
    assert_eq!(server.received().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn given_no_server_until_later_then_the_request_is_sent_once_it_listens() {
    let port = Reserved::new();
    let address = port.address();
    let client = Client::new(format!("http://{address}").parse().expect("a URL"))
        .expect("a client")
        .with_settings(Settings::default().with_retry_deadline(Duration::from_secs(2)));
    let started = Instant::now();
    let later = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        port.serve(vec![Step::Reply(StatusCode::OK, r#"{"seq":7}"#)])
    });

    let appended = client
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect("appended once the server listens");

    assert_eq!(appended, seq(7));
    assert!(started.elapsed() >= Duration::from_millis(250));
    let server = later.within().await.expect("the server started");
    assert_eq!(server.received().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_no_server_then_the_error_says_no_connection_was_made() {
    let port = Reserved::new();
    let address = port.address();
    let client = Client::new(format!("http://{address}/").parse().expect("a URL"))
        .expect("a client")
        .with_settings(Settings::default().with_retry_deadline(Duration::ZERO));
    let error = client.health().within().await.expect_err("no server");
    assert!(
        error
            .to_string()
            .starts_with("no connection for GET /v1/health: "),
        "{error}"
    );
}

const ALREADY_EXISTS: Step = Step::Reply(
    StatusCode::CONFLICT,
    r#"{"error":{"kind":"event_already_exists","message":"event already exists at sequence 12345","sequence":12345}}"#,
);

#[tokio::test(start_paused = true)]
async fn given_an_append_whose_id_the_client_made_stored_by_an_earlier_attempt_then_its_sequence_is_success()
 {
    let server = Server::start(vec![Step::Hang, ALREADY_EXISTS]).await;
    let appended = server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect("stored by the first attempt");
    assert_eq!(appended, seq(12345));
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_an_append_whose_id_the_caller_gave_answered_already_exists_on_a_later_attempt_then_it_is_a_refusal()
 {
    let server = Server::start(vec![Step::Hang, ALREADY_EXISTS]).await;
    let error = server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()).with_id("quote-1"))
        .within()
        .await
        .expect_err("the caller's ID");
    assert!(error.is_event_already_exists(), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_an_append_whose_id_the_client_made_answered_already_exists_on_its_first_attempt_then_it_is_a_refusal()
 {
    let server = Server::start(vec![ALREADY_EXISTS]).await;
    let client = server.client();
    let error = client
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect_err("first attempt");
    assert!(error.is_event_already_exists(), "{error:?}");
    let error = client
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()).with_id(""))
        .within()
        .await
        .expect_err("an empty ID is no ID, and this is the first attempt");
    assert!(error.is_event_already_exists(), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_an_append_whose_id_the_client_made_answered_a_conflict_on_a_later_attempt_then_it_is_a_refusal()
 {
    let server = Server::start(vec![
        Step::Hang,
        Step::Reply(
            StatusCode::CONFLICT,
            r#"{"error":{"kind":"idempotency_conflict","message":"conflict","sequence":12345,"reason":"payload differs"}}"#,
        ),
    ])
    .await;
    let error = server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .within()
        .await
        .expect_err("a conflict");
    assert!(error.is_idempotency_conflict(), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_an_empty_id_stored_by_an_earlier_attempt_then_the_client_made_the_id_and_it_is_success()
 {
    let server = Server::start(vec![Step::Hang, ALREADY_EXISTS]).await;
    let appended = server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()).with_id(""))
        .within()
        .await
        .expect("stored by the first attempt");
    assert_eq!(appended, seq(12345));
}

/// A server on a loopback port that answers every request with the head
/// of a 200 and `partial` of its body, then closes the connection, or
/// holds it open when `hold` is set; and the number of requests it got.
async fn cut_off(partial: &'static str, hold: bool) -> (std::net::SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .within()
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    tokio::spawn(async move {
        let mut open_streams = Vec::new();
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = [0; 1024];
            let _read = stream.read(&mut request).await;
            counted.fetch_add(1, Ordering::SeqCst);
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n{partial}");
            let _written = stream.write_all(head.as_bytes()).await;
            if hold {
                open_streams.push(stream);
            }
        }
    });
    (address, requests)
}

fn client_of(address: std::net::SocketAddr, settings: Settings) -> Client {
    Client::new(format!("http://{address}").parse().expect("a URL"))
        .expect("a client")
        .with_settings(settings)
}

#[tokio::test(start_paused = true)]
async fn given_a_response_cut_off_inside_its_body_then_it_is_no_answer_and_is_made_again() {
    let (address, requests) = cut_off("{\"state\"", false).await;
    let client = client_of(
        address,
        Settings::default().with_retry_deadline(Duration::from_millis(150)),
    );

    let error = client.health().within().await.expect_err("cut off");

    let Error::Transport(transport) = &error else {
        panic!("not a transport error: {error:?}")
    };
    assert!(!transport.is_timeout());
    assert!(
        error
            .to_string()
            .starts_with("no answer to GET /v1/health: "),
        "{error}"
    );
    assert_eq!(
        requests.load(Ordering::SeqCst),
        2,
        "attempts at 0 and 100 ms"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_response_that_stops_inside_its_body_then_the_attempt_deadline_ends_it() {
    let (address, requests) = cut_off("{\"state\"", true).await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(200))
        .with_retry_deadline(Duration::ZERO);
    let started = Instant::now();

    let error = client_of(address, settings)
        .health()
        .within()
        .await
        .expect_err("stalled");

    let Error::Transport(transport) = &error else {
        panic!("not a transport error: {error:?}")
    };
    assert!(transport.is_timeout());
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(requests.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made() {
    let late = Step::Late(Duration::from_millis(600), StatusCode::NO_CONTENT, "");
    let server = Server::start(vec![late]).await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(300))
        .with_retry_deadline(Duration::from_millis(200));
    let error = server
        .client()
        .with_settings(settings)
        .health()
        .within()
        .await
        .expect_err("timed out");
    assert!(
        matches!(&error, Error::Transport(transport) if transport.is_timeout()),
        "{error:?}"
    );
    assert_eq!(server.received().len(), 1);
}
