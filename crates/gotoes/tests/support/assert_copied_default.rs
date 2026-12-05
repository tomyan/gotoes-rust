//! Compiles only when `T` is `Copy` and has a `Default`: shared by the
//! integration tests of this crate through `#[path]`.

/// Compiles only when `T` is `Copy` and `Default`.
pub(crate) fn assert_copied_default<T: Copy + Default>() {}
