//! Small helpers the tests of several crates write (factoring finding 84).

use std::fmt::Debug;

use gotoes::Seq;

/// The sequence `value`, which a test names by number.
///
/// # Panics
///
/// When `value` is below 1, which no sequence is.
///
/// # Examples
///
/// ```
/// assert_eq!(gotoes_testkit::seq(7).get(), 7);
/// ```
#[must_use]
pub fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// Does nothing; compiles only when `T` has the traits a value type has:
/// `Clone`, `Debug`, `PartialEq`, `Eq`, `Send`, `Sync` and `'static`.
///
/// # Examples
///
/// ```
/// gotoes_testkit::assert_value_type::<gotoes::Seq>();
/// ```
pub fn assert_value_type<T: Clone + Debug + PartialEq + Eq + Send + Sync + 'static>() {}
