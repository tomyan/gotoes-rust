//! Values the cases build: a case's name and a count.

use std::num::NonZeroU32;

use gotoes::Delivery;

/// The name of the case `name` of the suite `suite` on `delivery`, such as
/// `Window/Live/ExactlyN`.
pub(crate) fn case(suite: &str, name: &str, delivery: Delivery) -> String {
    let delivery = if delivery == Delivery::Live {
        "Live"
    } else {
        "Historical"
    };
    format!("{suite}/{delivery}/{name}")
}

/// A count the case knows is 1 or more, such as a `LatestN` or a limit.
pub(crate) fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}
