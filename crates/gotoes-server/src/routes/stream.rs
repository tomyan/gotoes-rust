//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): a live query,
//! answered with Server-Sent Events. Go: `sse.NewHandler`'s handler; its
//! write timeout is the connection's (`crate::WriteTimeoutListener`).

mod frames;
mod start;

#[cfg(test)]
mod authorised_tests;
#[cfg(test)]
mod close_reason_tests;
#[cfg(test)]
mod frames_tests;
#[cfg(test)]
mod hardening_tests;
#[cfg(test)]
mod request_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
pub(super) mod support_tests;
#[cfg(test)]
mod timing_tests;

use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use gotoes::{EventStore, Filter, QueryOptions, Seq, Start};
use gotoes_protocol::{ErrorBody, ErrorKind, MAX_SEQUENCE, QueryRequest, QueryRequestOptions};
use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::request::Parts;
use http::{HeaderName, HeaderValue};
use std::time::Duration;

use tokio::time::Instant;

use super::authorised::{identify, read_access};
use super::error_body::{Request, error_response, may_issue, sequence_too_large, store_error_body};
use super::filter_limits::check_filter_limits;
use super::parameter::{parameter, refused};
use super::visible::Visible;
use crate::NonZeroDuration;
use crate::resume::resume_start;
use crate::routes::Shared;
use frames::{Frames, Observing, Timing};
use start::start_after;

/// The request header that names the last sequence a client received.
const LAST_EVENT_ID: &str = "last-event-id";

/// The response header that states the heartbeat interval.
const HEARTBEAT_MS: &str = "gotoes-heartbeat-ms";

/// Answers a stream request: a refusal of the request, or an error of the
/// reads that find where the stream starts, is an error response;
/// otherwise 200, the start frame, and the frames of the live query.
///
/// The connection's maximum duration is counted from the request's
/// arrival, and bounds the reads made before the 200 as well as the
/// stream, as Go's context does.
///
/// On an authorised server the caller is resolved first (401), as Go's
/// handler resolves its subscriber before it reads `Last-Event-ID`; then
/// the request is read (400); then the caller's read scope is resolved
/// and narrowed by the request's filters (403 when refused), and the
/// reads that find the start and the live query run with it, their
/// events passed through its filter/map.
pub(crate) async fn stream<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
) -> Response {
    let timing = Timing {
        heartbeat: shared.stream.heartbeat,
        closes_at: after(shared.stream.max_connection_duration.get()),
    };
    let opened = open(&shared, &head, &timing).await;
    let observing = shared.observer.as_ref().map(|observer| Observing {
        observer: Arc::clone(observer),
        head,
    });
    match opened {
        Ok((start, to_seq, events)) => {
            let frames = Frames::new(start, to_seq, events, &timing, observing);
            event_stream(frames, shared.stream.heartbeat)
        }
        Err(body) => error_response(&body),
    }
}

/// Where the stream the request asks for starts, its `to_sequence`, and
/// the events it reads; or the error body that answers the request.
async fn open<S: EventStore>(
    shared: &Shared<S>,
    head: &Parts,
    timing: &Timing,
) -> Result<(Option<Seq>, Option<Seq>, Visible<S::EventStream>), ErrorBody> {
    let caller = identify(shared, head).await?;
    let (filters, options) = read_request(head.uri.query(), head.headers.get(LAST_EVENT_ID))?;
    let to_seq = options.to_seq;
    let reads = async {
        let access = read_access(caller.as_ref(), filters).await?;
        let start = start_after(&*shared.store, &access, &options)
            .await
            .map_err(|error| store_error_body(&error, Request::Single))?;
        if let Some(seq) = start.filter(|seq| !may_issue(*seq)) {
            return Err(sequence_too_large(seq));
        }
        let events = shared.store.query_events(access.filters, options).await;
        Ok((start, Visible::new(events, access.filter_map)))
    };
    let (start, events) = tokio::time::timeout_at(timing.closes_at, reads)
        .await
        .map_err(|_| {
            ErrorBody::new(
                ErrorKind::Internal,
                "the store did not open the stream within the connection's maximum duration",
            )
        })??;
    Ok((start, to_seq, events))
}

/// The 200 response that carries `frames`, with section 7's headers.
fn event_stream<St, E>(frames: Frames<St>, heartbeat: NonZeroDuration) -> Response
where
    St: futures_core::Stream<Item = Result<gotoes::StreamEvent, E>> + Send + 'static,
    E: gotoes::StoreError,
{
    let mut response = Body::from_stream(frames).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
    headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    headers.insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    headers.insert(
        HeaderName::from_static(HEARTBEAT_MS),
        heartbeat_ms(heartbeat),
    );
    response
}

/// The request's filters, checked against the filter limits, and its
/// options as a live query, resumed after the sequence `last_event_id`
/// names. `Last-Event-ID` is read first, as Go reads it before the
/// narrowing and the query; a start above the protocol's highest sequence is
/// refused.
fn read_request(
    query_string: Option<&str>,
    last_event_id: Option<&HeaderValue>,
) -> Result<(Vec<Filter>, QueryOptions), ErrorBody> {
    let resume = resume_start(last_event_id)
        .map_err(|refusal| ErrorBody::new(ErrorKind::InvalidRequest, refusal.to_string()))?;
    let json = parameter(query_string, "query")?
        .ok_or_else(|| refused("the request has no `query` parameter"))?;
    let request: QueryRequest = serde_json::from_slice(&json)
        .map_err(|error| ErrorBody::new(ErrorKind::InvalidRequest, error.to_string()))?;
    check_filter_limits(&request.filters)?;
    let wire = match resume {
        Some(_) => without_start(request.options),
        None => request.options,
    };
    let options = wire
        .into_live()
        .map_err(|refusal| ErrorBody::new(ErrorKind::InvalidQueryOptions, refusal.to_string()))?;
    let options = match resume {
        Some(start) => options.with_start(start),
        None => options,
    };
    if let Start::AfterSeq(seq) = options.start
        && !may_issue(seq)
    {
        return Err(ErrorBody::new(
            ErrorKind::InvalidRequest,
            format!(
                "the stream would start after sequence {seq}, above the protocol's highest, {MAX_SEQUENCE}"
            ),
        ));
    }
    let filters = request.filters.into_iter().map(Filter::from).collect();
    Ok((filters, options))
}

/// `options` with no start selector and no `latest_n`, as Go's
/// `resumeAfter` clears them before it sets `SinceSequence`.
fn without_start(mut options: QueryRequestOptions) -> QueryRequestOptions {
    options.since_sequence = None;
    options.from_time = None;
    options.from_interval = None;
    options.from_now = false;
    options.from_latest_schema_type = None;
    options.latest_n = None;
    options
}

/// The longest time a timer of the route waits: 30 years, as `tokio` caps
/// a sleep it cannot otherwise reach. A longer setting is read as this, so
/// that no instant overflows; no connection lasts as long.
pub(crate) const LONGEST_WAIT: Duration = Duration::from_hours(24 * 365 * 30);

/// The instant `duration` from now, at most [`LONGEST_WAIT`] from now.
pub(super) fn after(duration: Duration) -> Instant {
    Instant::now() + duration.min(LONGEST_WAIT)
}

/// The heartbeat interval in whole milliseconds, rounded up.
fn heartbeat_ms(heartbeat: NonZeroDuration) -> HeaderValue {
    let duration = heartbeat.get().min(LONGEST_WAIT);
    let whole = duration.as_millis();
    let millis = if duration.subsec_nanos().is_multiple_of(1_000_000) {
        whole
    } else {
        whole + 1
    };
    HeaderValue::from(u64::try_from(millis).unwrap_or(u64::MAX))
}
