//! The sequence a test names by number: shared by the tests of this
//! crate through `#[path]`. The unit tests include it once, in
//! `src/fixture_tests.rs`. The including module brings `Seq` into scope,
//! as `crate::Seq` in a unit test and `gotoes::Seq` in an integration test.

use super::Seq;

/// The sequence `value`, which the test knows is 1 or more.
pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}
