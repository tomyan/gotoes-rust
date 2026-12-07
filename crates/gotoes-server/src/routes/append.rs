//! `POST /v1/events` (`PROTOCOL.md` section 4) and `POST /v1/events/batch`
//! (section 5).

use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::response::Response;
use gotoes::{EncodedPayload, EventBatch, EventParams, EventStore, Seq, SeqRefMarker};
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchRequest, BatchResponse, CheckedBatch, ErrorBody, ErrorKind,
};
use http::StatusCode;
use http::request::Parts;
use time::UtcOffset;

use super::authorised::{batch_allowed, identify, stamped};
use super::body::read_json;
use super::error_body::{
    Request, error_response, json_response, may_issue, sequence_too_large, store_error_body,
};
use crate::routes::Shared;

/// Appends one event: a batch of one, since `EventStore::add_event` takes a
/// typed payload only (Go's memory store's `AddEvent` is that batch of
/// one, `memorystore/append.go:14-26`).
pub(crate) async fn append<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
    body: Body,
) -> Response {
    let answer = async {
        let caller = identify(&shared, &head).await?;
        let request: AppendRequest = read_json(body, shared.limits.max_body_bytes.get()).await?;
        let params = stamped(caller.as_ref(), params(request, Vec::new())?).await?;
        let mut batch = EventBatch::new();
        batch.push_encoded(params);
        let seqs = store_batch(&*shared.store, batch, Request::Single).await?;
        let seq = seqs.first().copied().ok_or_else(|| no_sequence(0))?;
        Ok(AppendResponse::from(seq))
    };
    respond(answer.await)
}

/// Appends a batch.
pub(crate) async fn append_batch<S: EventStore>(
    State(shared): State<Arc<Shared<S>>>,
    head: Parts,
    body: Body,
) -> Response {
    let answer = async {
        batch_allowed(identify(&shared, &head).await?.as_ref())?;
        let limits = shared.limits;
        let request: BatchRequest = read_json(body, limits.max_body_bytes.get()).await?;
        let count = request.events.len();
        if count > limits.max_batch_events.get() {
            return Err(ErrorBody::new(
                ErrorKind::InvalidRequest,
                format!(
                    "the batch has {count} events; at most {} are accepted",
                    limits.max_batch_events
                ),
            ));
        }
        let checked = CheckedBatch::try_from(request).map_err(|refusal| {
            let kind = ErrorKind::InvalidSeqRef {
                position: refusal.position,
            };
            ErrorBody::new(kind, refusal.to_string())
        })?;
        let mut batch = EventBatch::new();
        for event in checked.into_events() {
            let (request, seq_refs) = event.into_parts();
            batch.push_encoded(params(request, seq_refs)?);
        }
        let seqs = store_batch(&*shared.store, batch, Request::Batch).await?;
        if seqs.len() != count {
            return Err(no_sequence(seqs.len()));
        }
        Ok(BatchResponse::from(seqs))
    };
    respond(answer.await)
}

/// The store's sequences for `batch`, or the error body of its refusal, or
/// `internal` for a sequence the protocol does not let a server issue.
async fn store_batch<S: EventStore>(
    store: &S,
    batch: EventBatch,
    request: Request,
) -> Result<Vec<Seq>, ErrorBody> {
    let seqs = store
        .add_event_batch(batch)
        .await
        .map_err(|error| store_error_body(&error, request))?;
    match seqs.iter().find(|seq| !may_issue(**seq)) {
        Some(seq) => Err(sequence_too_large(*seq)),
        None => Ok(seqs),
    }
}

/// The parameters of an event as a request gives them, with no origin
/// (section 4: a server without authorisation stores none). An expiry
/// whose UTC form the `time` crate cannot hold is refused here, as the
/// client's mistake, because a store reports it only as kind `Other`.
fn params(
    request: AppendRequest,
    seq_refs: Vec<SeqRefMarker>,
) -> Result<EventParams<EncodedPayload>, ErrorBody> {
    let AppendRequest {
        id,
        owner,
        namespace,
        aggregate_type,
        aggregate_id,
        schema_type,
        data,
        erasure,
    } = request;
    if let Some(expires_at) = erasure.as_ref().and_then(|erasure| erasure.expires_at)
        && expires_at.checked_to_offset(UtcOffset::UTC).is_none()
    {
        return Err(ErrorBody::new(
            ErrorKind::InvalidRequest,
            format!("field `erasure.expires_at` has no UTC form: {expires_at}"),
        ));
    }
    let payload = EncodedPayload::new(schema_type, data, seq_refs);
    let mut params = EventParams::new(aggregate_type, aggregate_id, payload);
    params.id = id;
    params.owner = owner;
    params.namespace = namespace;
    params.erasure = erasure;
    Ok(params)
}

/// `internal`: the store returned another number of sequences than events.
fn no_sequence(returned: usize) -> ErrorBody {
    ErrorBody::new(
        ErrorKind::Internal,
        format!("the store returned {returned} sequences for the events appended"),
    )
}

/// 200 with the body, or the error body's response.
fn respond<T: serde::Serialize>(answer: Result<T, ErrorBody>) -> Response {
    match answer {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(body) => error_response(&body),
    }
}
