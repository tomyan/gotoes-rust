//! `GET /v1/health` (`PROTOCOL.md` section 9): the store's health.

use std::sync::Arc;

use axum::extract::State;
use axum::response::Response;
use gotoes::{HealthReporter, HealthState};
use gotoes_protocol::HealthResponse;
use http::StatusCode;

use super::error_body::json_response;
use crate::routes::Shared;

/// Answers `GET /v1/health` with the store's health as it is now: 200 for
/// `ok` and `degraded` and 503 for `failed`, so that a load balancer can
/// use the route. Nothing of the request is read.
pub(crate) async fn health<S: HealthReporter>(State(shared): State<Arc<Shared<S>>>) -> Response {
    let health = shared.store.health();
    let status = match health.state {
        HealthState::Ok | HealthState::Degraded => StatusCode::OK,
        HealthState::Failed => StatusCode::SERVICE_UNAVAILABLE,
    };
    json_response(status, &HealthResponse::from(&health))
}
