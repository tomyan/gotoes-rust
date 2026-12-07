//! The refusals of the write path.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

/// The refusal of a write grant whose scope is the empty string.
///
/// `Display` gives Go's text after the prefix `write authorisation
/// failed: `, which the client writes before every failure of the
/// write-scope step (`authorise/client.go:103-107`).
///
/// # Examples
///
/// ```
/// use gotoes_authorise::WriteGrant;
///
/// // A quote service that resolved no scope for a carrier.
/// let refusal = WriteGrant::new("").unwrap_err();
/// assert_eq!(refusal.to_string(), "scope is required");
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyScope;

impl fmt::Display for EmptyScope {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("scope is required")
    }
}

impl std::error::Error for EmptyScope {}

/// Kind `Other`: no Go sentinel stands for it.
impl StoreError for EmptyScope {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// The refusal of a resolved origin whose actor is the empty string, by
/// [`WriteGrant::stamp`](crate::WriteGrant::stamp).
///
/// `Display` gives Go's text after the prefix `origin resolution failed: `,
/// which the caller writes (`authorise/client.go:115-117`).
///
/// # Examples
///
/// ```
/// use gotoes::{EncodedPayload, EventParams, Origin};
/// use gotoes_authorise::WriteGrant;
/// use serde_json::value::RawValue;
///
/// // A carrier's quote, from an origin that names no actor.
/// let data = RawValue::from_string(r#"{"carrier":"north"}"#.to_owned())?;
/// let quote = EncodedPayload::new("quote_received_v1", data, Vec::new());
/// let params = EventParams::new("delivery", "delivery-1", quote);
/// let refusal = WriteGrant::new("carrier:north")?.stamp(params, Origin::new("")).unwrap_err();
/// assert_eq!(refusal.to_string(), "origin actor is required");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyOriginActor;

impl fmt::Display for EmptyOriginActor {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("origin actor is required")
    }
}

impl std::error::Error for EmptyOriginActor {}

/// Kind `Other`: no Go sentinel stands for it.
impl StoreError for EmptyOriginActor {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
