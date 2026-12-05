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

    let metadata =
        EventMetadata::new(seq, key(), created, "quote_received_v1").with_origin(origin.clone());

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
    let plain =
        EventMetadata::new(seq, key(), created, "quote_received_v1").with_origin(Origin::new("a"));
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

// Decision 50: the origin is set by `with_origin`, and is the default
// origin (no actor, no agent, Go's zero `Origin`) when it is not set.
#[test]
fn given_no_origin_then_it_is_the_default_and_with_origin_sets_it_and_nothing_else() {
    let seq = Seq::try_from(7).expect("a sequence");
    let created = datetime!(2026-12-03 9:30 UTC);
    let plain = EventMetadata::new(seq, key(), created, "quote_received_v1");
    assert_eq!(plain.origin, Origin::default());
    assert_eq!(plain.origin.actor, "");
    assert_eq!(plain.erasure, None);

    let origin = Origin::new("carrier:acme").with_agent("quote-gateway");
    let set = plain.clone().with_origin(origin.clone());

    assert_eq!(set.origin, origin);
    assert_eq!(
        EventMetadata {
            origin: Origin::default(),
            ..set.clone()
        },
        plain
    );
    let replaced = set.with_origin(Origin::new("carrier:other"));
    assert_eq!(replaced.origin, Origin::new("carrier:other"));
}

// Slice I7 (decision 19): `ErasureConfig` is `#[non_exhaustive]`, so a
// caller outside the crate builds it with `at` or `default`.
#[test]
fn given_a_time_then_at_makes_an_erasure_at_that_time_and_default_has_none() {
    const AT_COMPILE_TIME: ErasureConfig = ErasureConfig::at(time::OffsetDateTime::UNIX_EPOCH);
    let at = datetime!(2027-03-03 0:00 +02:00);
    assert_eq!(
        ErasureConfig::at(at),
        ErasureConfig {
            expires_at: Some(at)
        }
    );
    assert_eq!(
        ErasureConfig::at(at)
            .expires_at
            .map(time::OffsetDateTime::offset),
        Some(time::macros::offset!(+2))
    );
    assert_eq!(ErasureConfig::default(), ErasureConfig { expires_at: None });
    assert_eq!(
        AT_COMPILE_TIME.expires_at,
        Some(time::OffsetDateTime::UNIX_EPOCH)
    );
}
