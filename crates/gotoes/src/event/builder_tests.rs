//! Building metadata with `EventMetadata::new` (decision 27). Go builds
//! `EventMetadata` with a struct literal, so these tests have no Go
//! counterpart.

use time::macros::datetime;

use super::{ErasureConfig, EventMetadata, Origin};
use crate::{EventKey, Seq};

fn key() -> EventKey {
    EventKey {
        owner: "team:demo".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: "quote-event-7".to_owned(),
    }
}

#[test]
fn given_the_required_parts_when_built_then_each_field_holds_its_part_and_there_is_no_erasure() {
    let seq = Seq::try_from(7).expect("a sequence");
    let created = datetime!(2026-12-03 9:30 UTC);
    let origin = Origin::new("carrier:acme").with_agent("quote-gateway");

    let metadata = EventMetadata::new(seq, key(), created, "quote_received_v1", origin.clone());

    assert_eq!(
        metadata,
        EventMetadata {
            seq,
            id: "quote-event-7".to_owned(),
            owner: "team:demo".to_owned(),
            created,
            schema_type: "quote_received_v1".to_owned(),
            aggregate_type: "delivery".to_owned(),
            aggregate_id: "delivery-1".to_owned(),
            namespace: "quotes".to_owned(),
            erasure: None,
            origin,
        }
    );
}

#[test]
fn given_an_erasure_when_set_then_it_is_held_and_nothing_else_changes() {
    let seq = Seq::try_from(7).expect("a sequence");
    let created = datetime!(2026-12-03 9:30 UTC);
    let plain = EventMetadata::new(seq, key(), created, "quote_received_v1", Origin::new("a"));
    let expiry = ErasureConfig {
        expires_at: Some(datetime!(2027-03-03 0:00 UTC)),
    };

    let erased = plain.clone().with_erasure(expiry.clone());

    assert_eq!(erased.erasure, Some(expiry));
    assert_eq!(
        EventMetadata {
            erasure: None,
            ..erased.clone()
        },
        plain
    );
    let no_time = plain.with_erasure(ErasureConfig::default());
    assert_eq!(no_time.erasure, Some(ErasureConfig { expires_at: None }));
}
