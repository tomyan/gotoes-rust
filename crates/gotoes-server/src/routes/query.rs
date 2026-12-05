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
use gotoes::{Event, EventStore, Filter, QueryOptions, StreamEvent};
use gotoes_authorise::ReadGrant;
use gotoes_protocol::{ErrorBody, ErrorKind, QueryFilter, QueryRequest};
use http::StatusCode;
use http::header::CONTENT_TYPE;
use serde::Serialize;

use super::body::read_json;
use super::error_body::{Request, error_response, may_issue, sequence_too_large, store_error_body};
use crate::server::Shared;

/// Answers a historical query. A refusal of the request, and an error that
/// is the stream's first item, are error responses; once the first line is
/// sent, an error is the last line.
pub(crate) async fn query<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    body: Body,
) -> Response {
    let (filters, options) = match read_query(body, shared.limits.max_body_bytes.get()).await {
        Ok(query) => query,
        Err(body) => return error_response(&body),
    };
    let mut events = Box::pin(shared.store.query_events(filters, options).await);
    let first = poll_fn(|context| events.as_mut().poll_next(context)).await;
    if let Some(Err(error)) = &first {
        return error_response(&store_error_body(error, Request::Single));
    }
    let lines = Lines {
        next: Next::First(first),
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

/// The filter limits of section 11, which hold with or without
/// authorisation (W9): at most [`ReadGrant::MAX_BRANCHES`] filters, and at
/// most [`ReadGrant::MAX_SELECTOR_VALUES`] values in each list of one.
fn check_filter_limits(filters: &[QueryFilter]) -> Result<(), ErrorBody> {
    let refused = |message: String| Err(ErrorBody::new(ErrorKind::InvalidRequest, message));
    if filters.len() > ReadGrant::MAX_BRANCHES {
        return refused(format!(
            "the query has {} filters; at most {} are accepted",
            filters.len(),
            ReadGrant::MAX_BRANCHES
        ));
    }
    for (position, filter) in filters.iter().enumerate() {
        let lists = [
            ("owners", filter.owners.len()),
            ("schema_types", filter.schema_types.len()),
            ("aggregate_ids", filter.aggregate_ids.len()),
        ];
        for (name, values) in lists {
            if values > ReadGrant::MAX_SELECTOR_VALUES {
                return refused(format!(
                    "field `filters[{position}].{name}` has {values} values; at most {} are accepted",
                    ReadGrant::MAX_SELECTOR_VALUES
                ));
            }
        }
    }
    Ok(())
}

/// Where the next line's item comes from.
enum Next<T> {
    /// The stream's first item, already read: an item, or the end.
    First(Option<T>),
    /// The store's stream.
    Stream,
}

/// The lines of the response: an event line for each event, then the
/// `done` line at the end of the store's stream, or an `error` line as the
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
fn as_line(mut json: Vec<u8>) -> Bytes {
    for byte in &mut json {
        if matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
    json.push(b'\n');
    Bytes::from(json)
}
