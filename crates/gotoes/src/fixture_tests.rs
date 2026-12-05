//! Fixtures more than one test module uses: an event's metadata, a
//! payload type, and a sequence named by number.

use serde::{Deserialize, Serialize};

use time::macros::datetime;

use crate::{EventMetadata, EventSeqRef, Origin, Payload, Seq};

#[path = "../tests/support/seq.rs"]
mod seq;

pub(crate) use seq::seq;

/// Go's `TransitionCompleted` of `internal/event/event_seq_ref_test.go`
/// and `internal/registry/seq_ref_test.go`: a workflow transition naming
/// the domain event it completed by its batch position.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
pub(crate) struct TransitionCompleted {
    pub(crate) TransitionID: String,
    pub(crate) DomainEventSeq: EventSeqRef,
}

impl Payload for TransitionCompleted {
    const SCHEMA_TYPE: &'static str = "transition_completed_v1";
}

/// The metadata of a delivery quote received.
pub(crate) fn quote_event() -> EventMetadata {
    EventMetadata {
        seq: seq(1),
        id: "test-1".to_owned(),
        owner: "team:demo".to_owned(),
        created: datetime!(2026-10-11 0:00 UTC),
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-123".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin::default(),
    }
}
