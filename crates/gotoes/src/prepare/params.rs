//! The parameters of an append. Go: `store.EventParams`.

use crate::{ErasureConfig, Origin};

/// What an application appends: the event's key, its payload and its
/// optional settings. `P` is the payload's type; preparing the event
/// needs it to implement [`Payload`](crate::Payload).
///
/// `None` or an empty string for `owner`, `namespace` or `id` takes the
/// default: the store's default owner, the namespace `default`, and a new
/// ULID.
///
/// # Examples
///
/// ```
/// use gotoes::{EventParams, Origin};
///
/// let params = EventParams::new("delivery", "delivery-1", "a payload")
///     .with_namespace("quotes")
///     .with_origin(Origin { actor: "carrier:acme".to_owned(), agent: String::new() });
/// assert_eq!(params.namespace.as_deref(), Some("quotes"));
/// assert_eq!(params.owner, None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventParams<P> {
    /// The owner: the scope the event belongs to.
    pub owner: Option<String>,
    /// The namespace.
    pub namespace: Option<String>,
    /// The aggregate type; required.
    pub aggregate_type: String,
    /// The aggregate instance; required.
    pub aggregate_id: String,
    /// The payload.
    pub payload: P,
    /// The event ID; a ULID is made for an event without one.
    pub id: Option<String>,
    /// When the event may be erased.
    pub erasure: Option<ErasureConfig>,
    /// The provenance of the event.
    pub origin: Origin,
}

impl<P> EventParams<P> {
    /// Parameters with the three values every event needs, and every
    /// optional one absent.
    #[must_use]
    pub fn new(
        aggregate_type: impl Into<String>,
        aggregate_id: impl Into<String>,
        payload: P,
    ) -> Self {
        Self {
            owner: None,
            namespace: None,
            aggregate_type: aggregate_type.into(),
            aggregate_id: aggregate_id.into(),
            payload,
            id: None,
            erasure: None,
            origin: Origin::default(),
        }
    }

    /// These parameters with `owner`.
    #[must_use]
    pub fn with_owner(mut self, owner: impl Into<String>) -> Self {
        self.owner = Some(owner.into());
        self
    }

    /// These parameters with `namespace`.
    #[must_use]
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// These parameters with the event ID `id`.
    #[must_use]
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// These parameters with `erasure`.
    #[must_use]
    pub fn with_erasure(mut self, erasure: ErasureConfig) -> Self {
        self.erasure = Some(erasure);
        self
    }

    /// These parameters with `origin`.
    #[must_use]
    pub fn with_origin(mut self, origin: Origin) -> Self {
        self.origin = origin;
        self
    }
}
