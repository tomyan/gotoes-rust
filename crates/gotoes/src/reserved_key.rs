//! The keys a store keeps for rows it writes itself. The rule is Go's
//! `internal/store/reserved_key.go`, and what follows describes Go's stores.
//! Go's PostgreSQL store writes two kinds of rows itself, under keys no
//! application may use: gap markers under namespace `system`, aggregate type
//! `system`, and watermark checkpoints under namespace `system`, aggregate
//! type `watermark`. A row an application put there could set the persisted
//! watermark or break every read, so every public append path of Go's
//! stores refuses them; Go's memory store refuses them too, so an
//! application behaves the same on both. This crate holds the rule only. No
//! Rust store exists yet; each is to call the rule on every public append
//! path when it is ported.

use std::fmt;

use crate::error::{StoreError, StoreErrorKind};

#[cfg(test)]
mod tests;

/// The namespace of the reserved keys.
const RESERVED_NAMESPACE: &str = "system";

/// The aggregate types that are reserved under [`RESERVED_NAMESPACE`]: gap
/// markers, then watermark checkpoints.
const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];

/// An event key that is reserved for the store's own rows. It holds one of
/// the reserved keys and no other value.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReservedKeyError {
    namespace: &'static str,
    aggregate_type: &'static str,
}

impl ReservedKeyError {
    /// The namespace of the key that was refused.
    #[must_use]
    pub const fn namespace(&self) -> &str {
        self.namespace
    }

    /// The aggregate type of the key that was refused.
    #[must_use]
    pub const fn aggregate_type(&self) -> &str {
        self.aggregate_type
    }
}

impl fmt::Display for ReservedKeyError {
    /// Go's text. Go writes the two values with `%q`, which for the
    /// reserved values, plain ASCII letters, is the value between double
    /// quotes.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "event key namespace \"{}\", aggregate type \"{}\" is reserved for the store's gap markers and watermark checkpoints",
            self.namespace, self.aggregate_type
        )
    }
}

impl std::error::Error for ReservedKeyError {}

impl StoreError for ReservedKeyError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::ReservedKey
    }
}

/// Checks that an event would not be written under one of the reserved
/// keys, whatever its owner. The comparison is exact: no other spelling of
/// a reserved value is refused. Go: `store.RefuseReservedKey`.
///
/// # Examples
///
/// ```
/// use gotoes::check_reserved_key;
///
/// assert!(check_reserved_key("quotes", "delivery").is_ok());
/// let refused = check_reserved_key("system", "watermark").unwrap_err();
/// assert_eq!(refused.aggregate_type(), "watermark");
/// ```
///
/// # Errors
///
/// Returns an error naming the key when `namespace` is `system` and
/// `aggregate_type` is `system` or `watermark`.
pub fn check_reserved_key(namespace: &str, aggregate_type: &str) -> Result<(), ReservedKeyError> {
    if namespace != RESERVED_NAMESPACE {
        return Ok(());
    }
    let reserved = RESERVED_AGGREGATE_TYPES
        .into_iter()
        .find(|reserved| *reserved == aggregate_type);
    match reserved {
        Some(aggregate_type) => Err(ReservedKeyError {
            namespace: RESERVED_NAMESPACE,
            aggregate_type,
        }),
        None => Ok(()),
    }
}
