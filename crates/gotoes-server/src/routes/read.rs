//! `GET /v1/events/{seq}` and `GET /v1/events/wait/{seq}` (`PROTOCOL.md`
//! section 9): one event by its sequence, and the wait until a sequence
//! is visible to queries.

use std::num::{IntErrorKind, ParseIntError};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use gotoes::{EventStore, Seq};
use gotoes_protocol::{ErrorBody, ErrorKind, wait_timeout};
use http::StatusCode;
use http::request::Parts;
use tokio::time::Instant;

use super::authorised::{identify, visible_event};
use super::error_body::{
    Request, error_response, json_response, may_issue, sequence_too_large, store_error_body,
};
use super::parameter::{parameter, refused};
use crate::routes::Shared;
use crate::shutdown::unless_ended;

/// The wait's parameter that holds its time limit in milliseconds.
const TIMEOUT_MS: &str = "timeout_ms";

/// Answers `GET /v1/events/{seq}`: 200 with the event object, or the error
/// body of the store's refusal. A sequence below 1 is not found without
/// asking the store, which cannot be asked for one, as Go's memory store
/// answers it (`memorystore/store.go:131-148`) and Go's PostgreSQL store
/// does when its primary is reachable (`postgresstore/store.go:156-180`;
/// without one it answers with an error wrapping `ErrPrimaryUnavailable`).
///
/// On an authorised server the caller is resolved first (401), and the
/// event is read through its read scope, not with `event_by_seq`: an
/// event the scope does not deliver is not found, as one that does not
/// exist (section 9).
pub(crate) async fn event<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
    path: Result<Path<String>, PathRejection>,
) -> Response {
    let answer = async {
        let caller = identify(&shared, &head).await?;
        let number = path_number(path)?;
        let not_found = || {
            let kind = ErrorKind::EventNotFound { sequence: number };
            ErrorBody::new(kind, not_found_text(number))
        };
        let seq = Seq::try_from(number).map_err(|_| not_found())?;
        let event = match caller {
            Some(caller) => {
                let access = caller.read(Vec::new()).await?;
                visible_event(&*shared.store, access, seq)
                    .await?
                    .ok_or_else(not_found)?
            }
            None => shared
                .store
                .event_by_seq(seq)
                .await
                .map_err(|error| store_error_body(&error, Request::Single))?,
        };
        if !may_issue(event.metadata.seq) {
            return Err(sequence_too_large(event.metadata.seq));
        }
        Ok(event)
    };
    match answer.await {
        Ok(event) => json_response(StatusCode::OK, &event),
        Err(body) => error_response(&body),
    }
}

/// Go's text for an event not found (`ErrEventNotFound`, as
/// `gotoes::EventNotFound` writes it), for a sequence below 1, which that
/// type cannot hold.
fn not_found_text(number: i64) -> String {
    format!("event with sequence {number} not found")
}

/// Answers `GET /v1/events/wait/{seq}`: 204 when the store's wait returns
/// `Ok` first; 408 `wait_timeout` when the request's time limit passes
/// first (the store's wait is then dropped), and when the store's wait
/// returns an error once the limit has passed, as Go's prototype answers
/// 408 for any error once its context's deadline has passed
/// (`internal/eventserver/server.go:340-347`); otherwise the error body of
/// the store's refusal, which for a store's own deadline
/// ([`gotoes::StoreErrorKind::WaitTimeout`], founder decision 55) is also
/// 408 `wait_timeout`, with the store's text.
///
/// On an authorised server the caller is resolved first (401); no scope
/// is resolved, as Go's `authorise.Client.WaitForSequence` delegates to
/// the store (`authorise/client.go:162-168`).
///
/// The time limit is the request's `timeout_ms`, section 9's default when
/// it gives none, at most the server's `max_wait_timeout` (section 11).
/// Tokio's `timeout` polls the wait before it reads the clock, so a
/// limit of 0 checks once.
///
/// Once [`Server::end_streams_and_waits`](crate::Server::end_streams_and_waits)
/// is called, a wait in progress or later is answered 408 `wait_timeout`
/// at once, unless the store's wait has already returned.
pub(crate) async fn wait<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
    path: Result<Path<String>, PathRejection>,
) -> Response {
    let answer = async {
        identify(&shared, &head).await?;
        let seq = Seq::try_from(path_number(path)?)
            .map_err(|_| refused("the sequence to wait for must be 1 or above"))?;
        let requested = requested_timeout(head.uri.query())?;
        let limit = wait_timeout(requested, shared.limits.max_wait_timeout.get());
        // `elapsed` is compared with `limit`, never added to an instant:
        // a cap may be as long as `Duration::MAX`.
        let started = Instant::now();
        let waiting = tokio::time::timeout(limit, shared.store.wait_for_sequence(seq));
        let Some(waited) = unless_ended(waiting, shared.shutdown.ended()).await else {
            return Err(ErrorBody::new(
                ErrorKind::WaitTimeout,
                format!("sequence {seq} was not visible to queries before the server shut down"),
            ));
        };
        match waited {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) if started.elapsed() < limit => {
                Err(store_error_body(&error, Request::Single))
            }
            Ok(Err(_)) | Err(_) => Err(ErrorBody::new(
                ErrorKind::WaitTimeout,
                format!(
                    "sequence {seq} was not visible to queries within {} ms",
                    limit.as_millis()
                ),
            )),
        }
    };
    match answer.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(body) => error_response(&body),
    }
}

/// The `{seq}` of the path, read as [`integer`] reads one.
///
/// # Errors
///
/// `invalid_request` when the segment is not such an integer, is outside
/// `i64`, or cannot be read as text.
fn path_number(path: Result<Path<String>, PathRejection>) -> Result<i64, ErrorBody> {
    let Path(text) = path.map_err(|rejection| refused(rejection.body_text()))?;
    integer(&text).map_err(|_| refused(format!("{text:?} is not a sequence")))
}

/// `text` read as Go's `strconv.ParseInt(s, 10, 64)` reads it (an
/// optional sign, then decimal digits), except that `-0`, a `-` and only
/// zeros, is refused, as founder decision 33 refuses it wherever the
/// protocol carries an integer.
fn integer(text: &str) -> Result<i64, IntErrorKind> {
    let value: i64 = text.parse().map_err(|error: ParseIntError| *error.kind())?;
    if value == 0 && text.starts_with('-') {
        return Err(IntErrorKind::InvalidDigit);
    }
    Ok(value)
}

/// The time limit the request's `timeout_ms` asks for, or `None` when it
/// has none or gives it empty, as Go's prototype reads an empty `timeout`
/// (`internal/eventserver/server.go:333-340`). A positive integer above
/// `i64::MAX` asks for [`Duration::MAX`], which the server's cap lowers:
/// section 9 says a server caps the value. A negative one asks for no
/// time, as Go's prototype reads a negative `timeout` as a deadline that
/// has already passed.
///
/// # Errors
///
/// `invalid_request` when the query string cannot be read, or the value
/// is not an integer (`-0` among them, decision 33).
fn requested_timeout(query_string: Option<&str>) -> Result<Option<Duration>, ErrorBody> {
    let value = parameter(query_string, TIMEOUT_MS)?.unwrap_or_default();
    if value.is_empty() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&value);
    let millis = match integer(&text) {
        Ok(millis) => millis,
        Err(IntErrorKind::PosOverflow) => return Ok(Some(Duration::MAX)),
        Err(IntErrorKind::NegOverflow) => return Ok(Some(Duration::ZERO)),
        Err(_) => return Err(refused(format!("timeout_ms {text:?} is not an integer"))),
    };
    Ok(Some(Duration::from_millis(
        u64::try_from(millis).unwrap_or(0),
    )))
}
