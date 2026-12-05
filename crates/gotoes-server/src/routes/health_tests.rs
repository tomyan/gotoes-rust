//! `GET /v1/health` (`PROTOCOL.md` section 9), through the router: over a
//! memory store, and over a stand-in store for each state.

use std::sync::{Arc, Mutex};

use gotoes::{Health, HealthCondition, HealthReason, HealthState};
use http::{Method, StatusCode};
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::read_support_tests::{Reading, Wait, reading_router};
use super::support_tests::{Answer, send, serve};
use crate::RequestLimits;

async fn get(router: &axum::Router, path: &str) -> Answer {
    send(router, Method::GET, path, "").await
}

/// The answer to `GET /v1/health` over a store whose health is `health`.
async fn reported(health: Health) -> Answer {
    let store = Arc::new(Reading {
        health: Mutex::new(health),
        ..Reading::waiting(Wait::Done)
    });
    get(
        &reading_router(&store, RequestLimits::default()),
        "/v1/health",
    )
    .await
}

/// The time RFC 3339 `text` writes.
fn time(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("an RFC 3339 time")
}

/// A health in `state` with one reason, a hole open since a time in an
/// offset that is not UTC.
fn with_hole(state: HealthState) -> Health {
    let reason = HealthReason::new(
        HealthCondition::HoleOpen,
        time("2026-11-29T10:59:30+01:00"),
        "sequence 12 of table quotes is not yet committed".to_owned(),
    );
    Health::new(state, vec![reason], time("2026-11-29T10:00:00Z"))
}

// Go: memorystore/health_test.go,
// TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose,
// as the route reports it.
#[tokio::test]
async fn given_a_memory_store_then_it_is_ok_with_reasons_written_as_an_empty_array() {
    let (store, router) = serve();
    for moment in ["before start", "while started", "after close"] {
        match moment {
            "while started" => store.start().expect("the store starts"),
            "after close" => store.close(),
            _ => {}
        }

        let answer = get(&router, "/v1/health").await;

        assert_eq!(answer.status, StatusCode::OK, "{moment}: {}", answer.text());
        assert_eq!(answer.content_type.as_deref(), Some("application/json"));
        assert_eq!(
            answer.text(),
            r#"{"state":"ok","since":"0001-01-01T00:00:00Z","reasons":[]}"#,
            "{moment}"
        );
    }
}

#[tokio::test]
async fn given_each_state_then_the_status_is_200_or_503() {
    for (state, status, text) in [
        (HealthState::Ok, StatusCode::OK, "ok"),
        (HealthState::Degraded, StatusCode::OK, "degraded"),
        (
            HealthState::Failed,
            StatusCode::SERVICE_UNAVAILABLE,
            "failed",
        ),
    ] {
        let answer = reported(with_hole(state)).await;

        assert_eq!(answer.status, status, "{text}");
        assert_eq!(answer.content_type.as_deref(), Some("application/json"));
        assert_eq!(
            answer.json(),
            json!({
                "state": text,
                "since": "2026-11-29T10:00:00Z",
                "reasons": [{
                    "condition": "hole_open",
                    "since": "2026-11-29T09:59:30Z",
                    "detail": "sequence 12 of table quotes is not yet committed",
                }],
            })
        );
    }
}

#[tokio::test]
async fn given_a_failed_store_with_no_reasons_then_reasons_is_an_empty_array() {
    let health = Health::new(
        HealthState::Failed,
        Vec::new(),
        time("2026-11-29T10:00:00Z"),
    );

    let answer = reported(health).await;

    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        answer.text(),
        r#"{"state":"failed","since":"2026-11-29T10:00:00Z","reasons":[]}"#
    );
}

#[tokio::test]
async fn given_a_query_string_and_a_body_then_they_are_ignored() {
    let (_, router) = serve();

    let answer = send(&router, Method::GET, "/v1/health?verbose=%zz;x", "not JSON").await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.json()["state"], "ok");
}

#[tokio::test]
async fn given_the_stores_health_changes_then_the_next_request_reports_it() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    let ok = get(&router, "/v1/health").await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.json()["state"], "ok");

    *store.health.lock().unwrap() = with_hole(HealthState::Failed);

    let failed = get(&router, "/v1/health").await;
    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(failed.json()["state"], "failed");
    assert_eq!(failed.json()["reasons"][0]["condition"], "hole_open");
}

#[tokio::test]
async fn given_another_method_then_it_is_not_found() {
    let (_, router) = serve();
    for method in [Method::HEAD, Method::POST, Method::DELETE] {
        let answer = send(&router, method.clone(), "/v1/health", "").await;

        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{method}");
        if method != Method::HEAD {
            answer.error("not_found", StatusCode::NOT_FOUND);
        }
    }
}
