//! `POST /v1/events/query` (`PROTOCOL.md` section 6): a historical query,
//! answered with newline-delimited JSON streamed as the store gives it.

use std::convert::Infallible;
use std::future::poll_fn;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use axum::body::Body;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use bytes::Bytes;
use futures_core::Stream;
use gotoes::{Event, EventStore, Filter, QueryOptions, Seq, StreamEvent};
use gotoes_protocol::{ErrorBody, ErrorKind, QueryRequest};
use http::StatusCode;
use http::header::CONTENT_TYPE;
use http::request::Parts;
use serde::Serialize;

use super::authorised::{identify, read_access};
use super::body::read_json;
use super::error_body::{Request, error_response, may_issue, sequence_too_large, store_error_body};
use super::filter_limits::check_filter_limits;
use super::visible::limit_after_filter_map;
use super::window::{WindowJson, open_read, starts_at_sequence};
use crate::one_line::one_line;
use crate::routes::Shared;

/// Answers a historical query. A refusal of the request, an error asking
/// the stream where it starts or for its window, and an error that is the
/// stream's first item, are error responses; otherwise the first line is
/// the start line (`PROTOCOL.md` section 6), and once it is sent, an error
/// is the last line. On an authorised server the caller is
/// resolved first (401), and the query runs with the caller's read scope
/// narrowed by the request's filters (403 when refused), its events passed
/// through the scope's filter/map.
pub(crate) async fn query<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
    body: Body,
) -> Response {
    let opened = async {
        let caller = identify(&shared, &head).await?;
        let (filters, options) = read_query(body, shared.limits.max_body_bytes.get()).await?;
        let access = read_access(caller.as_ref(), filters).await?;
        let at_sequence = starts_at_sequence(&access.filters, &options.start);
        let (options, limit) = limit_after_filter_map(options, access.filter_map.as_ref());
        let events = shared.store.query_events(access.filters, options).await;
        let opened = open_read(events, access.filter_map, limit).await?;
        Ok((opened, at_sequence))
    };
    let (opened, at_sequence) = match opened.await {
        Ok(opened) => opened,
        Err(body) => return error_response(&body),
    };
    let mut events = Box::pin(opened.events);
    let first = poll_fn(|context| events.as_mut().poll_next(context)).await;
    if let Some(Err(error)) = &first {
        return error_response(&store_error_body(error, Request::Single));
    }
    let start = StartLine {
        start: Start {
            after: at_sequence.then(|| opened.after.map_or(0, Seq::get)),
            window: opened.window,
            from_time: opened.from_time,
        },
    };
    let lines = Lines {
        next: Next::Start(start, first),
        events,
        ended: false,
    };
    let headers = [(CONTENT_TYPE, "application/x-ndjson")];
    (StatusCode::OK, headers, Body::from_stream(lines)).into_response()
}

/// The request's filters, checked against the filter limits, and its
/// options, converted as a historical query.
async fn read_query(
    body: Body,
    max_bytes: usize,
) -> Result<(Vec<Filter>, QueryOptions), ErrorBody> {
    let request: QueryRequest = read_json(body, max_bytes).await?;
    check_filter_limits(&request.filters)?;
    let options = QueryOptions::try_from(request.options)
        .map_err(|refusal| ErrorBody::new(ErrorKind::InvalidQueryOptions, refusal.to_string()))?;
    let filters = request.filters.into_iter().map(Filter::from).collect();
    Ok((filters, options))
}

/// Where the next line's item comes from.
enum Next<T> {
    /// The start line, then the stream's first item.
    Start(StartLine, Option<T>),
    /// The stream's first item, already read: an item, or the end.
    First(Option<T>),
    /// The store's stream.
    Stream,
}

/// The lines of the response: the start line, an event line for each
/// event, then the `done` line at the end of the store's stream, or an `error` line as the
/// last.
struct Lines<St, E> {
    /// The stream's first item, read before the response began, until it
    /// is sent.
    next: Next<Result<StreamEvent, E>>,
    events: Pin<Box<St>>,
    ended: bool,
}

impl<St, E> Unpin for Lines<St, E> {}

impl<St, E> Stream for Lines<St, E>
where
    St: Stream<Item = Result<StreamEvent, E>>,
    E: gotoes::StoreError,
{
    type Item = Result<Bytes, Infallible>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // `Lines` is `Unpin` whatever `E` is: `first` is read by value and
        // the store's stream is boxed.
        let this = Pin::into_inner(self);
        if this.ended {
            return Poll::Ready(None);
        }
        let item = match std::mem::replace(&mut this.next, Next::Stream) {
            Next::Start(start, first) => {
                this.next = Next::First(first);
                let (line, last) = match line(&start) {
                    Ok(line) => (line, false),
                    Err(internal) => (internal, true),
                };
                this.ended = last;
                return Poll::Ready(Some(Ok(line)));
            }
            Next::First(first) => first,
            Next::Stream => match this.events.as_mut().poll_next(context) {
                Poll::Ready(item) => item,
                Poll::Pending => return Poll::Pending,
            },
        };
        let (line, last) = line_for(item);
        this.ended = last;
        Poll::Ready(Some(Ok(line)))
    }
}

/// The line for one item of the store's stream, and whether it is the last:
/// an error line always is, the `internal` line of an event that cannot be
/// written among them.
fn line_for<E: gotoes::StoreError>(item: Option<Result<StreamEvent, E>>) -> (Bytes, bool) {
    let written = match item {
        Some(Ok(StreamEvent { event, .. })) if may_issue(event.metadata.seq) => {
            return match line(&EventLine { event: &event }) {
                Ok(line) => (line, false),
                Err(internal) => (internal, true),
            };
        }
        Some(Ok(StreamEvent { event, .. })) => line(&sequence_too_large(event.metadata.seq)),
        Some(Err(error)) => line(&store_error_body(&error, Request::Single)),
        None => line(&DoneLine { done: true }),
    };
    (written.unwrap_or_else(|internal| internal), true)
}

/// `{"start":{"after":A,"window":W}}`: `after` null for a read that does
/// not start at a sequence, `window` present when the query has
/// `latest_n`, and `from_time` in its place when the query starts at a
/// time.
#[derive(Serialize)]
struct StartLine {
    start: Start,
}

#[derive(Serialize)]
struct Start {
    after: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    window: Option<WindowJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_time: Option<String>,
}

#[derive(Serialize)]
struct EventLine<'a> {
    event: &'a Event,
}

#[derive(Serialize)]
struct DoneLine {
    done: bool,
}

/// `value` as one line: its JSON, with every line feed and carriage return
/// written as a space, and a line feed at the end. In JSON text those two
/// bytes can stand only as white space between tokens (inside a string
/// they are escaped), so the value is unchanged (E5). A value that cannot
/// be written is refused with the `internal` error line in its place.
fn line<T: Serialize>(value: &T) -> Result<Bytes, Bytes> {
    match serde_json::to_vec(value) {
        Ok(json) => Ok(as_line(json)),
        Err(error) => {
            let body = ErrorBody::new(
                ErrorKind::Internal,
                format!("the line could not be written: {error}"),
            );
            Err(as_line(serde_json::to_vec(&body).unwrap_or_default()))
        }
    }
}

/// `json` with its line feeds and carriage returns written as spaces, and a
/// line feed after it.
fn as_line(json: Vec<u8>) -> Bytes {
    let mut line = one_line(json);
    line.push(b'\n');
    Bytes::from(line)
}
