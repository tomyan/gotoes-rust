//! What an authorised append may write: the routing fields it asks for
//! ([`WriteIntent`]), the scope and namespace the application grants
//! ([`WriteGrant`]), and the parameters the boundary stores. Go:
//! `authorise/write_scope.go`, and the stamping of `Client.AddEvent`
//! (`authorise/client.go:96-126`).

mod refusal;

#[cfg(test)]
mod tests;

use gotoes::{EventParams, Origin};

pub(crate) use refusal::EmptyOriginActor;
pub use refusal::EmptyScope;

/// The routing fields of an append, as the caller gave them. They carry no
/// authority: a [`WriteScopeResolver`](crate::WriteScopeResolver) reads
/// them to decide the [`WriteGrant`].
///
/// An empty string given to a setter is `None`, as Go's empty string is
/// no value.
///
/// # Examples
///
/// A carrier asks to record a quote for a delivery:
///
/// ```
/// use gotoes_authorise::WriteIntent;
///
/// let intent = WriteIntent::new("delivery", "delivery-1")
///     .with_namespace("quotes")
///     .with_schema_type("quote_received_v1");
/// assert_eq!(intent.namespace.as_deref(), Some("quotes"));
/// assert_eq!(intent.aggregate_id, "delivery-1");
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WriteIntent {
    /// The namespace the caller gave, if any.
    pub namespace: Option<String>,
    /// The aggregate type the caller gave.
    pub aggregate_type: String,
    /// The aggregate ID the caller gave.
    pub aggregate_id: String,
    /// The schema type of the event, if given.
    pub schema_type: Option<String>,
}

impl WriteIntent {
    /// An intent for the aggregate given, with no namespace and no schema
    /// type.
    #[must_use]
    pub fn new(aggregate_type: impl Into<String>, aggregate_id: impl Into<String>) -> Self {
        Self {
            namespace: None,
            aggregate_type: aggregate_type.into(),
            aggregate_id: aggregate_id.into(),
            schema_type: None,
        }
    }

    /// Sets the namespace; the empty string sets `None`.
    #[must_use]
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = non_empty(namespace.into());
        self
    }

    /// Sets the schema type; the empty string sets `None`.
    #[must_use]
    pub fn with_schema_type(mut self, schema_type: impl Into<String>) -> Self {
        self.schema_type = non_empty(schema_type.into());
        self
    }

    /// The intent Go's `AddEvent` builds from the parameters
    /// (`authorise/client.go:96-100`): their namespace, aggregate type and
    /// aggregate ID, with a namespace `Some("")` read as `None`, as Go
    /// hands the resolver `""` for both. Go's client never sets the schema
    /// type, so neither does this (`TIDY.md`, slice C2, item 1).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the authorised client, a later slice of area C, calls it; until then only its tests do"
        )
    )]
    pub(crate) fn from_params<P>(params: &EventParams<P>) -> Self {
        Self {
            namespace: params.namespace.clone().and_then(non_empty),
            aggregate_type: params.aggregate_type.clone(),
            aggregate_id: params.aggregate_id.clone(),
            schema_type: None,
        }
    }
}

/// The scope an append is stored under, and the namespace it is stored in
/// when the application sets one. The scope is never empty.
///
/// # Examples
///
/// A quote service grants a carrier's append the carrier's own scope, in
/// the namespace `quotes`:
///
/// ```
/// use gotoes_authorise::{EmptyScope, WriteGrant};
///
/// let grant = WriteGrant::new("carrier:north")?.with_namespace("quotes");
/// assert_eq!(grant.scope(), "carrier:north");
/// assert_eq!(grant.namespace(), Some("quotes"));
/// assert!(matches!(WriteGrant::new(""), Err(EmptyScope { .. })));
/// # Ok::<(), EmptyScope>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WriteGrant {
    scope: String,
    namespace: Option<String>,
}

impl WriteGrant {
    /// A grant of the scope given, with no namespace.
    ///
    /// # Errors
    ///
    /// [`EmptyScope`] when the scope is the empty string.
    pub fn new(scope: impl Into<String>) -> Result<Self, EmptyScope> {
        let scope = scope.into();
        if scope.is_empty() {
            return Err(EmptyScope);
        }
        Ok(Self {
            scope,
            namespace: None,
        })
    }

    /// Sets the namespace the append is stored in; the empty string sets
    /// `None`, which keeps the namespace the caller gave.
    #[must_use]
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = non_empty(namespace.into());
        self
    }

    /// The scope: the owner of the event stored.
    #[must_use]
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// The namespace the event is stored in, or `None` to keep the
    /// caller's.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The parameters an authorised append stores (Go:
    /// `authorise/client.go:115-125`): the owner is the scope, the origin
    /// is the one resolved, and the namespace is the grant's when it has
    /// one. Every other field is kept as given.
    ///
    /// # Errors
    ///
    /// [`EmptyOriginActor`] when the origin's actor is the empty string.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the authorised client, a later slice of area C, calls it; until then only its tests do. `EmptyOriginActor` is used only here, so rustc does not report it either"
        )
    )]
    pub(crate) fn authorise<P>(
        &self,
        mut params: EventParams<P>,
        origin: Origin,
    ) -> Result<EventParams<P>, EmptyOriginActor> {
        if origin.actor.is_empty() {
            return Err(EmptyOriginActor);
        }
        params.owner = Some(self.scope.clone());
        params.origin = origin;
        if let Some(namespace) = &self.namespace {
            params.namespace = Some(namespace.clone());
        }
        Ok(params)
    }
}

fn non_empty(value: String) -> Option<String> {
    Some(value).filter(|value| !value.is_empty())
}
