//! The requests that append: one event (`PROTOCOL.md` section 4) and a
//! batch (section 5).

use std::future::Future;

use bytes::Bytes;
use gotoes::{
    ErasureConfig, EventParams, Payload, PreparedEvent, Seq, SeqRefMarkers, random_seq_ref_marker,
};
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchRequest, BatchResponse, ErrorBody, ErrorKind,
};
use http::StatusCode;
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::exchange::{Answer, Outgoing, Retry};
use crate::response::{decode, expect_status, malformed};
use crate::{Client, EncodeError, Error};

impl Client {
    /// Appends one event and returns its sequence: `POST /v1/events`. Go:
    /// `EventStore.AddEvent`.
    ///
    /// The event is prepared as every store prepares one
    /// ([`PreparedEvent::prepare`], at position 0), so what a store refuses
    /// is refused before anything is sent. An event without an ID is given
    /// a ULID made from the client's clock. `params.origin` is not sent:
    /// the server sets the origin (`PROTOCOL.md` sections 3 and 4).
    ///
    /// # Errors
    ///
    /// [`Error::Prepare`] for an event a store refuses; [`Error::Encode`]
    /// for an erasure time RFC 3339 cannot write; [`Error::Refused`] with
    /// kind `event_already_exists` and the stored sequence when the
    /// event's key holds the same event, except when the client made the
    /// event's ID and an earlier attempt of this call stored it, which is
    /// success; [`Error::Refused`] with kind `idempotency_conflict` when
    /// the key holds another event; and the errors every request can
    /// have.
    pub fn add_event<P>(
        &self,
        params: EventParams<P>,
    ) -> impl Future<Output = Result<Seq, Error>> + Send
    where
        P: Payload + Send + 'static,
    {
        let id_given = params.id.as_deref().is_some_and(|id| !id.is_empty());
        let body = prepare_one(params);
        async move {
            let request = Outgoing::post("/v1/events".to_owned(), body?, Retry::AfterAnyFailure);
            let route = request.route();
            let answer = self.exchange(&request).await?;
            if let Some(seq) = stored_by_an_earlier_attempt(&answer, id_given) {
                return Ok(seq);
            }
            expect_status(&route, &answer, StatusCode::OK)?;
            let response: AppendResponse = decode(&route, &answer)?;
            Ok(response.seq)
        }
    }

    /// Appends the events of `request` atomically, in order, and returns
    /// their sequences in the same order: `POST /v1/events/batch`. Go:
    /// `EventStore.AddEventBatch`, with the events already encoded.
    ///
    /// The request is sent as given, and the server checks it. It is sent
    /// again only when no connection was made ([`Client`], "Retries").
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] for a refusal of the batch (`invalid_seq_ref`,
    /// `event_already_exists`, `idempotency_conflict` with the event's
    /// position among them); [`Error::Response`] when the response holds
    /// another number of sequences than the request has events; and the
    /// errors every request can have.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the batch is taken as slice A8's EventStore::add_event_batch takes its batch, by value"
    )]
    pub fn append_batch(
        &self,
        request: BatchRequest,
    ) -> impl Future<Output = Result<Vec<Seq>, Error>> + Send {
        let events = request.events.len();
        let body = encode(&request);
        async move {
            let request =
                Outgoing::post("/v1/events/batch".to_owned(), body?, Retry::BeforeSending);
            let route = request.route();
            let answer = self.exchange(&request).await?;
            expect_status(&route, &answer, StatusCode::OK)?;
            let response: BatchResponse = decode(&route, &answer)?;
            if response.seqs.len() != events {
                let problem = format!(
                    "{} sequences for a batch of {events} events",
                    response.seqs.len()
                );
                return Err(malformed(&route, &answer, problem));
            }
            Ok(response.seqs)
        }
    }
}

/// The sequence of an event stored by an earlier attempt of the same call:
/// an `event_already_exists` answering an attempt after the first, for an
/// event whose ID the client made, which no other append can hold.
fn stored_by_an_earlier_attempt(answer: &Answer, id_given: bool) -> Option<Seq> {
    if id_given || answer.attempt < 2 || answer.status.as_u16() < 400 {
        return None;
    }
    match ErrorBody::decode(answer.status, &answer.body).ok()?.kind {
        ErrorKind::EventAlreadyExists { sequence, .. } => Seq::try_from(sequence).ok(),
        _ => None,
    }
}

/// The body of `POST /v1/events` for `params`.
fn prepare_one<P: Payload>(params: EventParams<P>) -> Result<Bytes, Error> {
    let mut markers = SeqRefMarkers::new(random_seq_ref_marker);
    let prepared = PreparedEvent::prepare(0, params, "", OffsetDateTime::now_utc(), &mut markers)?;
    Ok(encode(&wire_event(prepared)?)?)
}

/// The request of a prepared event. An empty owner, which preparing with
/// no default owner leaves, is sent absent, so that the server applies its
/// own. Preparing at position 0 locates no sequence reference.
///
/// # Errors
///
/// An [`EncodeError`] when the data is not JSON, which a payload's
/// encoder wrote and so does not happen.
fn wire_event(prepared: PreparedEvent) -> Result<AppendRequest, EncodeError> {
    let key = prepared.key;
    Ok(AppendRequest {
        id: Some(key.id),
        owner: Some(key.owner).filter(|owner| !owner.is_empty()),
        namespace: Some(key.namespace),
        aggregate_type: key.aggregate_type,
        aggregate_id: key.aggregate_id,
        schema_type: prepared.schema_type,
        data: RawValue::from_string(prepared.data)?,
        erasure: prepared.erasure_expires_at.map(ErasureConfig::at),
    })
}

/// A request body as JSON.
fn encode<T: serde::Serialize>(request: &T) -> Result<Bytes, EncodeError> {
    Ok(Bytes::from(serde_json::to_vec(request)?))
}
