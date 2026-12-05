//! Payload types more than one test module uses.

use serde::{Deserialize, Serialize};

use crate::{EventSeqRef, Payload};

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
