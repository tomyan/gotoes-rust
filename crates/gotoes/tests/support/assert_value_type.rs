//! Compiles only when `T` has the traits a value type of the crate has:
//! shared by the integration tests of this crate through `#[path]`.

/// Compiles only when `T` is `Clone`, `Debug`, `PartialEq`, `Eq`, `Send`
/// and `Sync`.
pub(crate) fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}
