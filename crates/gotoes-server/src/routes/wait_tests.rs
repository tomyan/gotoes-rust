//! `GET /v1/events/wait/{seq}` (`PROTOCOL.md` section 9), through the
//! router: over a memory store, and over a stand-in store whose wait never
//! ends, on Tokio's paused clock, so that a time limit of seconds passes at
//! once and is measured exactly.

use std::sync::Arc;
use std::time::Duration;

use http::{Method, StatusCode};
use tokio::time::Instant;

use super::read_support_tests::{Reading, Wait, reading_router};
use super::support_tests::{Answer, post, quote, send, send_within, serve};
use crate::{NonZeroDuration, RequestLimits};

async fn get(router: &axum::Router, path: &str) -> Answer {
    send(router, Method::GET, path, "").await
}

/// The answer to `path` over a store whose wait never ends, with `limits`,
/// and how long it took on the paused clock.
async fn timed_out(path: &str, limits: RequestLimits) -> (Answer, Duration) {
    let store = Arc::new(Reading::waiting(Wait::Never));
    let router = reading_router(&store, limits);
    let started = Instant::now();
    // Far above the longest limit a test sets; the clock is paused, so no
    // real time passes.
    let deadline = Duration::from_hours(1);
    let answer = send_within(&router, Method::GET, path, "", deadline).await;
    (answer, started.elapsed())
}

fn cap(seconds: u64) -> RequestLimits {
    let cap = NonZeroDuration::new(Duration::from_secs(seconds)).expect("not zero");
    RequestLimits::default().with_max_wait_timeout(cap)
}

// Go: internal/eventserver/server_test.go, TestServer_WaitForSequence.
#[tokio::test]
async fn given_an_appended_sequence_then_it_is_204_with_no_body() {
    let (_, router) = serve();
    assert_eq!(
        post(&router, "/v1/events", quote("q1", "12.50"))
            .await
            .status,
        StatusCode::OK
    );

    for path in ["/v1/events/wait/1", "/v1/events/wait/1?timeout_ms=0"] {
        let answer = get(&router, path).await;

        assert_eq!(
            answer.status,
            StatusCode::NO_CONTENT,
            "{path}: {}",
            answer.text()
        );
        assert!(answer.body.is_empty(), "{path}");
    }
}

// Go: internal/eventserver/server_test.go, TestServer_WaitForSequence_Timeout.
// The memory store refuses a sequence it has not assigned at once, and the
// answer is the store's error, not a timeout.
#[tokio::test]
async fn given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal() {
    let (_, router) = serve();

    let answer = get(&router, "/v1/events/wait/999999?timeout_ms=100").await;

    let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        error["message"].as_str().unwrap().contains("999999"),
        "{error}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_wait_that_does_not_end_then_it_is_wait_timeout_at_the_time_asked() {
    let (answer, took) = timed_out("/v1/events/wait/7?timeout_ms=250", cap(60)).await;

    let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_millis(250));
    assert_eq!(
        error["message"],
        "sequence 7 was not visible to queries within 250 ms"
    );
}

#[tokio::test(start_paused = true)]
async fn given_no_timeout_then_the_wait_is_the_protocols_default() {
    let (answer, took) = timed_out("/v1/events/wait/7", cap(60)).await;

    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, gotoes_protocol::DEFAULT_WAIT_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn given_a_timeout_above_the_cap_then_the_wait_is_the_cap() {
    let (answer, took) = timed_out(
        "/v1/events/wait/7?timeout_ms=600000",
        RequestLimits::default(),
    )
    .await;
    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_mins(1));

    let (answer, took) =
        timed_out("/v1/events/wait/7?timeout_ms=9223372036854775807", cap(2)).await;
    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_secs(2));
}

#[tokio::test(start_paused = true)]
async fn given_an_empty_timeout_then_the_wait_is_the_protocols_default() {
    for path in [
        "/v1/events/wait/7?timeout_ms=",
        "/v1/events/wait/7?timeout_ms",
    ] {
        let (answer, took) = timed_out(path, cap(60)).await;

        answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
        assert_eq!(took, gotoes_protocol::DEFAULT_WAIT_TIMEOUT, "{path}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_timeout_above_the_largest_integer_then_the_wait_is_the_cap() {
    for path in [
        "/v1/events/wait/7?timeout_ms=9223372036854775808",
        "/v1/events/wait/7?timeout_ms=99999999999999999999999999",
    ] {
        let (answer, took) = timed_out(path, cap(3)).await;

        answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
        assert_eq!(took, Duration::from_secs(3), "{path}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_cap_below_the_default_then_it_lowers_the_default() {
    let (answer, took) = timed_out("/v1/events/wait/7", cap(1)).await;

    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn given_a_timeout_of_zero_then_the_wait_is_checked_once() {
    let (answer, took) = timed_out("/v1/events/wait/7?timeout_ms=0", cap(60)).await;
    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::ZERO);

    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    let answer = get(&router, "/v1/events/wait/7?timeout_ms=0").await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.text());
    assert_eq!(store.asked(), vec![7]);
}

#[tokio::test(start_paused = true)]
async fn given_other_parameters_then_they_are_ignored() {
    let path = "/v1/events/wait/7?carrier=acme&timeout_ms=40&&timeout=1s";
    let (answer, took) = timed_out(path, cap(60)).await;

    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_millis(40));
}

#[tokio::test(start_paused = true)]
async fn given_a_timeout_written_as_go_reads_a_query_string_then_it_is_read() {
    for (path, millis) in [
        ("/v1/events/wait/7?timeout_ms=%2B30", 30),
        ("/v1/events/wait/7?timeout%5Fms=0030", 30),
        ("/v1/events/wait/7?timeout_ms=1500", 1500),
    ] {
        let (answer, took) = timed_out(path, cap(60)).await;

        answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
        assert_eq!(took, Duration::from_millis(millis), "{path}");
    }
}

#[tokio::test]
async fn given_a_timeout_that_is_not_an_integer_of_zero_or_above_then_it_is_invalid_request() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for path in [
        "/v1/events/wait/7?timeout_ms=-1",
        "/v1/events/wait/7?timeout_ms=1.5",
        "/v1/events/wait/7?timeout_ms=5s",
        "/v1/events/wait/7?timeout_ms=+5",
        "/v1/events/wait/7?timeout_ms=%FF",
        "/v1/events/wait/7?timeout_ms=-0",
        "/v1/events/wait/7?timeout_ms=-00",
        "/v1/events/wait/7?timeout_ms=-9223372036854775809",
        "/v1/events/wait/-0",
        "/v1/events/wait/7?timeout_ms=10&timeout_ms=10",
        "/v1/events/wait/7?timeout_ms=10;carrier=acme",
        "/v1/events/wait/7?carrier=%zz&timeout_ms=10",
    ] {
        let answer = get(&router, path).await;

        answer.error("invalid_request", StatusCode::BAD_REQUEST);
    }
    assert_eq!(store.asked(), Vec::<i64>::new());
}

#[tokio::test]
async fn given_a_negative_timeout_then_the_refusal_says_so() {
    let (_, router) = serve();

    let answer = get(&router, "/v1/events/wait/1?timeout_ms=-250").await;

    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert_eq!(
        error["message"],
        "timeout_ms must be 0 or above; it is -250"
    );
    let answer = get(&router, "/v1/events/wait/1?timeout_ms=-0").await;
    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert_eq!(error["message"], r#"timeout_ms "-0" is not an integer"#);
}

#[tokio::test]
async fn given_a_sequence_that_is_not_one_or_above_then_it_is_invalid_request() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for path in [
        "/v1/events/wait/0",
        "/v1/events/wait/-1",
        "/v1/events/wait/seven",
        "/v1/events/wait/7.0",
        "/v1/events/wait/9223372036854775808",
        "/v1/events/wait/%FF",
    ] {
        let answer = get(&router, path).await;

        answer.error("invalid_request", StatusCode::BAD_REQUEST);
    }
    assert_eq!(store.asked(), Vec::<i64>::new());
    let answer = get(&router, "/v1/events/wait/0").await;
    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert_eq!(
        error["message"],
        "the sequence to wait for must be 1 or above"
    );
}

#[tokio::test]
async fn given_a_sequence_written_as_go_reads_an_integer_then_the_store_waits_for_it() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for path in [
        "/v1/events/wait/+7",
        "/v1/events/wait/007",
        "/v1/events/wait/9223372036854775807",
    ] {
        let answer = get(&router, path).await;

        assert_eq!(
            answer.status,
            StatusCode::NO_CONTENT,
            "{path}: {}",
            answer.text()
        );
    }
    assert_eq!(store.asked(), vec![7, 7, i64::MAX]);
}

#[tokio::test]
async fn given_another_method_then_it_is_not_found() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for method in [Method::HEAD, Method::POST, Method::PUT] {
        let answer = send(&router, method.clone(), "/v1/events/wait/7", "").await;

        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{method}");
        if method != Method::HEAD {
            answer.error("not_found", StatusCode::NOT_FOUND);
        }
    }
    assert_eq!(store.asked(), Vec::<i64>::new());
}
