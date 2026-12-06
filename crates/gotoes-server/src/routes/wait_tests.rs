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
    assert_eq!(error["message"], "sequence 999999 not yet available");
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

    let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, gotoes_protocol::DEFAULT_WAIT_TIMEOUT);
    assert_eq!(
        error["message"],
        "sequence 7 was not visible to queries within 5000 ms"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_timeout_above_the_cap_then_the_wait_is_the_cap() {
    let (answer, took) = timed_out(
        "/v1/events/wait/7?timeout_ms=600000",
        RequestLimits::default(),
    )
    .await;
    let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_mins(1));
    assert_eq!(
        error["message"],
        "sequence 7 was not visible to queries within 60000 ms"
    );

    let (answer, took) =
        timed_out("/v1/events/wait/7?timeout_ms=9223372036854775807", cap(2)).await;
    let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::from_secs(2));
    assert_eq!(
        error["message"],
        "sequence 7 was not visible to queries within 2000 ms"
    );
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
        for (limits, wait) in [
            (cap(3), Duration::from_secs(3)),
            (RequestLimits::default(), Duration::from_mins(1)),
        ] {
            let (answer, took) = timed_out(path, limits).await;

            answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
            assert_eq!(took, wait, "{path}");
        }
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
        "/v1/events/wait/7?timeout_ms=1.5",
        "/v1/events/wait/7?timeout_ms=5s",
        "/v1/events/wait/7?timeout_ms=+5",
        "/v1/events/wait/7?timeout_ms=%FF",
        "/v1/events/wait/7?timeout_ms=-0",
        "/v1/events/wait/7?timeout_ms=-00",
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

#[tokio::test(start_paused = true)]
async fn given_a_negative_timeout_then_the_wait_is_checked_once() {
    for path in [
        "/v1/events/wait/7?timeout_ms=-250",
        "/v1/events/wait/7?timeout_ms=-9223372036854775809",
    ] {
        let (answer, took) = timed_out(path, cap(60)).await;
        answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
        assert_eq!(took, Duration::ZERO, "{path}");

        let store = Arc::new(Reading::waiting(Wait::Done));
        let router = reading_router(&store, RequestLimits::default());
        let answer = get(&router, path).await;
        assert_eq!(
            answer.status,
            StatusCode::NO_CONTENT,
            "{path}: {}",
            answer.text()
        );
    }
}

#[tokio::test]
async fn given_minus_zero_then_the_refusal_says_so() {
    let (_, router) = serve();

    let answer = get(&router, "/v1/events/wait/1?timeout_ms=-0").await;

    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert_eq!(error["message"], r#"timeout_ms "-0" is not an integer"#);
}

// Go: internal/eventserver/server.go:340-347 answers 408 for any error the
// store returns once the context's deadline has passed.
#[tokio::test]
async fn given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout()
 {
    let (_, router) = serve();

    let answer = get(&router, "/v1/events/wait/999999?timeout_ms=0").await;

    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it() {
    for (fails_after, limit, kind, status) in [
        (249, 250, "internal", StatusCode::INTERNAL_SERVER_ERROR),
        (250, 250, "wait_timeout", StatusCode::REQUEST_TIMEOUT),
        (0, 0, "wait_timeout", StatusCode::REQUEST_TIMEOUT),
        (0, 1, "internal", StatusCode::INTERNAL_SERVER_ERROR),
    ] {
        let store = Arc::new(Reading::waiting(Wait::FailsAfter(Duration::from_millis(
            fails_after,
        ))));
        let router = reading_router(&store, cap(60));
        let path = format!("/v1/events/wait/7?timeout_ms={limit}");

        let answer = send_within(&router, Method::GET, &path, "", Duration::from_hours(1)).await;

        let error = answer.error(kind, status);
        let message = if kind == "wait_timeout" {
            format!("sequence 7 was not visible to queries within {limit} ms")
        } else {
            "the quote store refused: None".to_owned()
        };
        assert_eq!(error["message"], message.as_str(), "{path}");
        assert_eq!(store.asked(), vec![7], "{path}");
    }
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

#[tokio::test]
async fn given_the_longest_cap_and_timeout_then_the_wait_answers() {
    let longest = NonZeroDuration::new(Duration::MAX).expect("not zero");
    let limits = RequestLimits::default().with_max_wait_timeout(longest);
    let path = "/v1/events/wait/7?timeout_ms=99999999999999999999";
    for (wait, kind) in [
        (Wait::Done, None),
        (Wait::FailsAfter(Duration::ZERO), Some("internal")),
    ] {
        let store = Arc::new(Reading::waiting(wait));
        let router = reading_router(&store, limits);

        let answer = get(&router, path).await;

        match kind {
            None => assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.text()),
            Some(kind) => {
                answer.error(kind, StatusCode::INTERNAL_SERVER_ERROR);
            }
        }
        assert_eq!(store.asked(), vec![7]);
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits() {
    for (path, limits, fails_after, answer_kind) in [
        // The default: a store whose own deadline is the same 5 s.
        ("/v1/events/wait/7", cap(60), 5_000, Some(5_000)),
        // Above the cap: the cap is the limit.
        (
            "/v1/events/wait/7?timeout_ms=5000",
            cap(1),
            1_000,
            Some(1_000),
        ),
        // Before a limit above the default: the store's error.
        ("/v1/events/wait/7?timeout_ms=10000", cap(60), 6_000, None),
    ] {
        let delay = Duration::from_millis(fails_after);
        let store = Arc::new(Reading::waiting(Wait::FailsAfter(delay)));
        let router = reading_router(&store, limits);

        let answer = send_within(&router, Method::GET, path, "", Duration::from_hours(1)).await;

        match answer_kind {
            Some(limit) => {
                let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
                let text = format!("sequence 7 was not visible to queries within {limit} ms");
                assert_eq!(error["message"], text.as_str(), "{path}");
            }
            None => {
                answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
            }
        }
    }
}

// Founder decision 55 (slice T12): a store whose own deadline ends the wait
// before the route's limit gives `StoreErrorKind::WaitTimeout`, which is
// 408 `wait_timeout` with the store's text, as the route's own limit is.
// Go's PostgreSQL store returns an untyped error at its 5 s deadline, which
// Go's prototype answers 500.
#[tokio::test(start_paused = true)]
async fn given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text() {
    for (deadline, limit, message) in [
        (5_000, 10_000, "the quote store refused: Some(WaitTimeout)"),
        (0, 1, "the quote store refused: Some(WaitTimeout)"),
        (
            5_000,
            5_000,
            "sequence 7 was not visible to queries within 5000 ms",
        ),
        (
            6_000,
            5_000,
            "sequence 7 was not visible to queries within 5000 ms",
        ),
    ] {
        let delay = Duration::from_millis(deadline);
        let store = Arc::new(Reading::waiting(Wait::DeadlineAfter(delay)));
        let router = reading_router(&store, cap(60));
        let path = format!("/v1/events/wait/7?timeout_ms={limit}");
        let started = Instant::now();

        let answer = send_within(&router, Method::GET, &path, "", Duration::from_hours(1)).await;

        let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
        assert_eq!(error["message"], message, "{path}");
        let waited = Duration::from_millis(deadline.min(limit));
        assert_eq!(started.elapsed(), waited, "{path}");
        assert_eq!(store.asked(), vec![7], "{path}");
    }
}
