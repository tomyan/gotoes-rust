//! Compiles only when `T` is `Copy`: shared by the integration tests of
//! this crate through `#[path]`.

/// Compiles only when `T` is `Copy`.
pub(crate) fn assert_copy_type<T: Copy>() {}
