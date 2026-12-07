//! The steps of the authorised path that the routes share: the caller,
//! what a read may see, an append's stamping, and the read of one event
//! by its sequence through the read scope (`MAPPING.md`, area S,
//! "Authorisation, the observer and the write timeout (slice C3)").
//! Without authorisation each step lets the request through as it is.

use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{
    Delivery, EncodedPayload, Event, EventParams, EventStore, Filter, HistoricalRead, QueryOptions,
    Seq, Start,
};
use gotoes_protocol::{ErrorBody, ErrorKind};
use http::request::Parts;

use super::error_body::{Request, store_error_body};
use super::visible::Visible;
use crate::gate::{BATCH_REFUSED, Identified, ReadAccess};
use crate::routes::Shared;

/// The caller of an authorised server's request, `None` when the server
/// has no authorisation; or the 401 that answers the request.
pub(super) async fn identify<S>(
    shared: &Shared<S>,
    request: &Parts,
) -> Result<Option<Arc<dyn Identified>>, ErrorBody> {
    match &shared.authorisation {
        Some(gate) => Arc::clone(gate).identify(request).await.map(Some),
        None => Ok(None),
    }
}

/// What a read of `filters` may see: for a caller, its scope narrowed by
/// them (or the 403 that refuses the read); with no authorisation, the
/// filters as they are.
pub(super) async fn read_access(
    caller: Option<&Arc<dyn Identified>>,
    filters: Vec<Filter>,
) -> Result<ReadAccess, ErrorBody> {
    match caller {
        Some(caller) => caller.read(filters).await,
        None => Ok(ReadAccess::open(filters)),
    }
}

/// `params` as the caller may append them (or the 403 that refuses the
/// append); with no authorisation, as they are.
pub(super) async fn stamped(
    caller: Option<&Arc<dyn Identified>>,
    params: EventParams<EncodedPayload>,
) -> Result<EventParams<EncodedPayload>, ErrorBody> {
    match caller {
        Some(caller) => caller.write(params).await,
        None => Ok(params),
    }
}

/// The 403 that refuses a batch on an authorised server, Go's text; `Ok`
/// with no authorisation.
pub(super) fn batch_allowed(caller: Option<&Arc<dyn Identified>>) -> Result<(), ErrorBody> {
    match caller {
        Some(_) => Err(ErrorBody::new(ErrorKind::Forbidden, BATCH_REFUSED)),
        None => Ok(()),
    }
}

/// The event at `seq` if the read `access` allows delivers it, as Go's
/// `authorise.Client.GetEventBySeq` reads it (`authorise/client.go:137-160`):
/// a historical read from the primary, from one below `seq` to `seq`,
/// through the filter/map. `None` when the read delivers no event at
/// `seq`, which is answered as a sequence with no event.
///
/// # Errors
///
/// The error body of the store's error or the filter/map's.
pub(super) async fn visible_event<S: EventStore>(
    store: &S,
    access: ReadAccess,
    seq: Seq,
) -> Result<Option<Event>, ErrorBody> {
    let start = Seq::try_from(seq.get() - 1).map_or(Start::Beginning, Start::AfterSeq);
    let read = HistoricalRead::default().with_from_primary(true);
    let mut options = QueryOptions::default()
        .with_start(start)
        .with_delivery(Delivery::Historical(read));
    options.to_seq = Some(seq);
    let events = store.query_events(access.filters, options).await;
    let mut events = pin!(Visible::new(events, access.filter_map));
    match poll_fn(|context| events.as_mut().poll_next(context)).await {
        Some(Ok(item)) if item.event.metadata.seq == seq => Ok(Some(item.event)),
        Some(Ok(_)) | None => Ok(None),
        Some(Err(error)) => Err(store_error_body(&error, Request::Single)),
    }
}
