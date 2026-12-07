//! `GET /v1/health` (`PROTOCOL.md` section 9, W12 and W13).

use gotoes::{HealthCondition, HealthState, StoreError, StoreErrorKind};
use gotoes_client::Error;
use gotoes_protocol::{HealthResponse, WireName};
use http::{HeaderValue, StatusCode};
use time::macros::datetime;

use crate::support::{Server, Step};

async fn health(status: StatusCode, body: &'static str) -> (Result<HealthResponse, Error>, Server) {
    let server = Server::start(vec![Step::Reply(status, body)]).await;
    let result = server.client().health().await;
    (result, server)
}

#[tokio::test(start_paused = true)]
async fn given_a_degraded_server_then_its_state_and_reasons_are_read() {
    let (result, server) = health(
        StatusCode::OK,
        r#"{"state":"degraded","since":"2026-11-29T10:00:00Z","reasons":[{"condition":"hole_open","since":"2026-11-29T09:59:30Z","detail":"sequence 12 is missing"}]}"#,
    )
    .await;
    let response = result.expect("health");

    let request = server.only();
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("GET", "/v1/health")
    );
    assert_eq!(response.state, WireName::from(HealthState::Degraded));
    assert_eq!(response.since, datetime!(2026-11-29 10:00 UTC));
    assert_eq!(response.reasons.len(), 1);
    let reason = &response.reasons[0];
    assert_eq!(reason.condition, WireName::from(HealthCondition::HoleOpen));
    assert_eq!(reason.since, datetime!(2026-11-29 09:59:30 UTC));
    assert_eq!(reason.detail, "sequence 12 is missing");
}

#[tokio::test(start_paused = true)]
async fn given_a_failed_server_answering_503_then_its_health_is_read() {
    let (result, _) = health(
        StatusCode::SERVICE_UNAVAILABLE,
        r#"{"state":"failed","since":"2026-11-29T10:00:00Z","reasons":[]}"#,
    )
    .await;
    assert_eq!(
        result.expect("health").state,
        WireName::from(HealthState::Failed)
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_state_and_condition_this_crate_does_not_know_then_their_text_is_kept() {
    let (result, _) = health(
        StatusCode::OK,
        r#"{"state":"draining","since":"2026-11-29T10:00:00Z","reasons":[{"condition":"carrier_feed_late","since":"2026-11-29T10:00:00Z","detail":""}]}"#,
    )
    .await;
    let response = result.expect("health");
    assert_eq!(
        (response.state.known(), response.state.to_string().as_str()),
        (None, "draining")
    );
    assert_eq!(
        response.reasons[0].condition.to_string(),
        "carrier_feed_late"
    );
}

#[tokio::test(start_paused = true)]
async fn given_reasons_absent_or_null_then_there_are_none() {
    for body in [
        r#"{"state":"ok","since":"2026-11-29T10:00:00Z"}"#,
        r#"{"state":"ok","since":"2026-11-29T10:00:00Z","reasons":null}"#,
    ] {
        let (result, _) = health(StatusCode::OK, body).await;
        assert!(result.expect(body).reasons.is_empty(), "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_503_with_an_error_body_then_it_is_a_refusal() {
    let (result, _) = health(
        StatusCode::SERVICE_UNAVAILABLE,
        r#"{"error":{"kind":"store_closed","message":"closed"}}"#,
    )
    .await;
    let error = result.expect_err("refused");
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    assert_eq!(error.kind(), StoreErrorKind::StoreClosed);
}

#[tokio::test(start_paused = true)]
async fn given_another_error_status_then_it_is_read_as_any_error_response_is() {
    let (result, _) = health(
        StatusCode::UNAUTHORIZED,
        r#"{"error":{"kind":"unauthenticated","message":"who are you"}}"#,
    )
    .await;
    assert!(matches!(result, Err(Error::Refused(_))), "{result:?}");
    let (result, _) = health(StatusCode::INTERNAL_SERVER_ERROR, "oops").await;
    let error = result.expect_err("not an error body");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_a_body_that_is_neither_health_nor_an_error_then_it_is_a_response_error() {
    for (status, body) in [
        (StatusCode::SERVICE_UNAVAILABLE, "<html>maintenance</html>"),
        (StatusCode::OK, r#"{"state":"ok"}"#),
        (
            StatusCode::OK,
            r#"{"state":"ok","since":"yesterday","reasons":[]}"#,
        ),
    ] {
        let (result, _) = health(status, body).await;
        let error = result.expect_err(body);
        let Error::Response(response) = &error else {
            panic!("{body}: not a response error: {error:?}")
        };
        assert_eq!(response.status(), status, "{body}");
        assert!(
            error.to_string().starts_with(&format!(
                "unexpected response to GET /v1/health with status {status}: "
            )),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_status_below_400_other_than_200_then_it_is_a_response_error() {
    let (result, _) = health(StatusCode::NO_CONTENT, "").await;
    assert_eq!(
        result.expect_err("204").to_string(),
        "unexpected response to GET /v1/health with status 204 No Content: the route answers with 200 OK or 503 Service Unavailable"
    );
}

#[tokio::test(start_paused = true)]
async fn given_an_authorization_value_then_health_sends_it_too() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::OK,
        r#"{"state":"ok","since":"2026-11-29T10:00:00Z","reasons":[]}"#,
    )])
    .await;
    server
        .client()
        .with_authorization(HeaderValue::from_static("Bearer quote-service"))
        .health()
        .await
        .expect("health");
    assert_eq!(
        server.only().headers["authorization"],
        "Bearer quote-service"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_state_that_disagrees_with_the_status_then_the_health_is_returned_as_sent() {
    for (status, body, state) in [
        (
            StatusCode::SERVICE_UNAVAILABLE,
            r#"{"state":"ok","since":"2026-11-29T10:00:00Z","reasons":[]}"#,
            HealthState::Ok,
        ),
        (
            StatusCode::OK,
            r#"{"state":"failed","since":"2026-11-29T10:00:00Z","reasons":[]}"#,
            HealthState::Failed,
        ),
    ] {
        let (result, _) = health(status, body).await;
        assert_eq!(result.expect(body).state, WireName::from(state), "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_400_with_an_error_body_then_it_is_a_refusal() {
    let (result, _) = health(
        StatusCode::BAD_REQUEST,
        r#"{"error":{"kind":"invalid_request","message":"no body expected"}}"#,
    )
    .await;
    let error = result.expect_err("refused");
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::BAD_REQUEST);
}
