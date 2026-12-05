//! What a store supplies for every event of one batch it prepares.

use time::OffsetDateTime;

use crate::{DrawMarkerError, SeqRefMarkers};

/// The store's part of preparing one batch: the owner of an event that
/// names none, the time an event without an ID is given its ULID from,
/// and the markers that stand in for the batch's references. A store makes
/// one for each batch and passes it to
/// [`PreparedEvent::prepare`](crate::PreparedEvent::prepare) for each event
/// in turn, so that no marker is handed out twice in the batch. Go: the
/// `defaultOwner` and the `SeqRefMarkers` a store passes to
/// `store.PrepareBatchEvent` for each event of a batch, and the time
/// `ulid.Make()` reads.
///
/// # Examples
///
/// Preparing a carrier's quote for a batch of one:
///
/// ```
/// use gotoes::{BatchContext, EventParams, Payload, PreparedEvent, random_seq_ref_marker};
/// use time::OffsetDateTime;
///
/// #[derive(serde::Serialize)]
/// struct QuoteReceived {
///     carrier: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// let mut batch = BatchContext::new("shipper-1", OffsetDateTime::now_utc(), random_seq_ref_marker);
/// let quote = QuoteReceived { carrier: "acme".to_owned() };
/// let params = EventParams::new("delivery", "delivery-1", quote);
/// let prepared = PreparedEvent::prepare(0, params, &mut batch)?;
/// assert_eq!(prepared.key.owner, "shipper-1");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct BatchContext<'a, S> {
    default_owner: &'a str,
    now: OffsetDateTime,
    markers: SeqRefMarkers<S>,
}

impl<'a, S: FnMut() -> Result<i64, E>, E: From<DrawMarkerError>> BatchContext<'a, S> {
    /// The context of a batch whose events without an owner belong to
    /// `default_owner`, whose events without an ID are given a ULID made
    /// from `now`, and whose references are given markers drawn from
    /// `marker_source` (in a store, [`random_seq_ref_marker`](crate::random_seq_ref_marker)).
    #[must_use]
    pub fn new(default_owner: &'a str, now: OffsetDateTime, marker_source: S) -> Self {
        let markers = SeqRefMarkers::new(marker_source);
        Self {
            default_owner,
            now,
            markers,
        }
    }
}

impl<S> BatchContext<'_, S> {
    /// The owner of an event that names none.
    pub(super) fn default_owner(&self) -> &str {
        self.default_owner
    }

    /// The time an event without an ID is given its ULID from.
    pub(super) fn now(&self) -> OffsetDateTime {
        self.now
    }

    /// The markers of the batch.
    pub(super) fn markers(&mut self) -> &mut SeqRefMarkers<S> {
        &mut self.markers
    }
}
