//! What the tests of several modules of this crate build.

use gotoes::Seq;

/// The sequence `value`, which a test gives as 1 or more.
pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}
