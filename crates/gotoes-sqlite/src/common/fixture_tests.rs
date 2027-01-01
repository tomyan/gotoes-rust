//! The events the tests of the shared SQL code build, in both crates that
//! compile it (`gotoes-sqlite`, and `gotoes-durableobject` by `#[path]`):
//! one copy in place of one in each crate (`TIDY.md`, "2027-01-01, slice
//! T25", item 2).

use gotoes::{Event, EventKey, EventMetadata};
use gotoes_testkit::seq;
use serde_json::value::RawValue;
use time::macros::datetime;

/// A quote of delivery 1 at sequence `at`, whose ID names `at`.
pub(crate) fn quote(at: i64) -> Event {
    let key = EventKey {
        owner: "carrier:acme".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: format!("quote-{at}"),
    };
    Event {
        metadata: EventMetadata::new(
            seq(at),
            key,
            datetime!(2027-03-03 12:00 UTC),
            "quote_received_v1",
        ),
        data: RawValue::from_string("{\"price\":\"12.50\"}".to_owned()).expect("JSON"),
    }
}
