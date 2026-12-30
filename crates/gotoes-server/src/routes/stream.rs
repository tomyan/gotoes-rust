//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): a live query,
//! answered with Server-Sent Events. Go: `sse.NewHandler`'s handler; its
//! write timeout is the connection's (`crate::WriteTimeoutListener`).

mod frames;

#[cfg(test)]
mod authorised_tests;
#[cfg(test)]
mod close_reason_tests;
#[cfg(test)]
mod frames_tests;
#[cfg(test)]
mod hardening_tests;
#[cfg(test)]
mod reported_start_tests;
#[cfg(test)]
mod request_tests;
#[cfg(test)]
mod resume_latest_schema_tests;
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
use gotoes::{EventStore, Filter, QueryOptions, QueryStart, Seq, Start};
use gotoes_protocol::{ErrorBody, ErrorKind, MAX_SEQUENCE, QueryRequest, QueryRequestOptions};
use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::request::Parts;
use http::{HeaderName, HeaderValue};

use super::authorised::{identify, read_access};
use super::error_body::{error_response, may_issue};
use super::filter_limits::check_filter_limits;
use super::parameter::{parameter, refused};
use super::visible::{Visible, limit_after_filter_map};
use super::window::{WindowJson, open_read, starts_at_sequence};
use crate::NonZeroDuration;
use crate::frame::{StartAt, StartFrame};
use crate::longest_wait::{LONGEST_WAIT, after};
use crate::resume::resume_start;
use crate::routes::Shared;
use crate::shutdown::{ShutdownSignal, unless_ended};
use frames::{Frames, Observing, Opening, Timing};

/// The request header that names the last sequence a client received.
const LAST_EVENT_ID: &str = "last-event-id";

/// The response header that states the heartbeat interval.
const HEARTBEAT_MS: &str = "gotoes-heartbeat-ms";

/// Answers a stream request: a refusal of the request is an error
/// response; otherwise 200, then the start frame once the store's stream
/// has reported where it starts (`QueryStart::start_after`, founder
/// decision 77), with an empty `id` for a start at no sequence (decision
/// 78), with a heartbeat each interval until then, and the frames of the
/// live query. A start the store cannot report is `gotoes.error` in place
/// of the start frame, and ends the response.
///
/// Once [`Server::end_streams_and_waits`](crate::Server::end_streams_and_waits)
/// is called, the response body fails, so that the connection closes with
/// no final frame; a stream whose store has not opened its live query by
/// then is sent its 200 first. The caller is still resolved and the
/// request read first, so a refusal is still its error response.
///
/// The connection's maximum duration is counted from the request's
/// arrival, and bounds the live query's future, made before the 200, as
/// well as the stream, as Go's context does.
///
/// On an authorised server the caller is resolved first (401), as Go's
/// handler resolves its subscriber before it reads `Last-Event-ID`; then
/// the request is read (400); then the caller's read scope is resolved
/// and narrowed by the request's filters (403 when refused), and the live
/// query runs with it, its events passed through its filter/map. The
/// start frame is the store's, as it is, for every caller.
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
    // A stream the shutdown ended before its store opened its live query
    // is sent its 200 and closed before any frame, as one ended after it
    // opened is closed: its frames are given a shutdown that has already
    // come.
    let (opening, to_seq, ended): (_, _, ShutdownSignal) = match opened {
        Ok(Some((opening, to_seq))) => (opening, to_seq, shared.shutdown.ended()),
        Err(body) => return error_response(&body),
        Ok(None) => (
            Box::pin(std::future::pending()) as Opening<_>,
            None,
            Box::pin(std::future::ready(())),
        ),
    };
    let frames = Frames::new(opening, to_seq, &timing, observing, ended);
    event_stream(frames, shared.stream.heartbeat)
}

/// The opening of the stream the request asks for, which reports where it
/// starts, and its `to_sequence`; `None` when the shutdown ended the
/// streams before the store opened its live query; or the error body that
/// answers the request.
async fn open<S: EventStore>(
    shared: &Shared<S>,
    head: &Parts,
    timing: &Timing,
) -> Result<Option<(Opening<Visible<S::EventStream>>, Option<Seq>)>, ErrorBody> {
    let caller = identify(shared, head).await?;
    let (filters, options) = read_request(head.uri.query(), head.headers.get(LAST_EVENT_ID))?;
    let to_seq = options.to_seq;
    let reads = async {
        let access = read_access(caller.as_ref(), filters).await?;
        let at_sequence = starts_at_sequence(&options.start);
        let (options, limit) = limit_after_filter_map(options, access.filter_map.as_ref());
        let query = shared.store.query_events(access.filters, options);
        let events = unless_ended(query, shared.shutdown.ended()).await;
        Ok::<_, ErrorBody>((events, access.filter_map, limit, at_sequence))
    };
    let (events, filter_map, limit, at_sequence) = tokio::time::timeout_at(timing.closes_at, reads)
        .await
        .map_err(|_| {
            ErrorBody::new(
                ErrorKind::Internal,
                "the store did not open the stream within the connection's maximum duration",
            )
        })??;
    let Some(events) = events else {
        return Ok(None);
    };
    Ok(Some((
        Box::pin(started(events, filter_map, limit, at_sequence)),
        to_seq,
    )))
}

/// The start frame of `events`, which starts where the store reports, or
/// at no sequence unless `at_sequence`, with the window of its `latest_n`
/// query, or the time a time start starts from, on its `data:` line
/// (`open_read`), and `events` passed through `filter_map` and ended after
/// `limit` events, when the route counts the limit after the filter/map;
/// or the error body sent in place of the start frame: the store's error,
/// or `internal` for a start or window above the protocol's highest
/// sequence.
async fn started<St, E>(
    events: St,
    filter_map: Option<Arc<dyn crate::authorisation::FilterMap>>,
    limit: Option<std::num::NonZeroU32>,
    at_sequence: bool,
) -> Result<(StartFrame, Visible<St>), ErrorBody>
where
    St: QueryStart<Error = E> + futures_core::Stream<Item = Result<gotoes::StreamEvent, E>>,
    E: gotoes::StoreError + 'static,
{
    let opened = open_read(events, filter_map, limit).await?;
    let at = at_sequence.then_some(StartAt::After(opened.after));
    let at = at.unwrap_or(StartAt::NoSequence);
    let data = StartData {
        window: opened.window.as_ref(),
        from_time: opened.from_time.as_deref(),
    };
    let window = (data.window.is_some() || data.from_time.is_some())
        .then(|| serde_json::to_string(&data))
        .transpose()
        .map_err(|error| ErrorBody::new(ErrorKind::Internal, error.to_string()))?;
    Ok((StartFrame { at, window }, opened.events))
}

/// The start frame's `data:` line, `{"window":W}` or `{"from_time":T}`;
/// a start frame has neither when its query has no `latest_n` and does
/// not start at a time.
#[derive(serde::Serialize)]
struct StartData<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    window: Option<&'a WindowJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_time: Option<&'a str>,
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
